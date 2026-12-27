//! Гирлянды и таймер до Нового года поверх рабочего стола Windows.
#![windows_subsystem = "windows"]

mod fireworks;
mod garland;
mod gfx;
mod settings;
mod timer;

use fireworks::Fireworks;
use garland::Strip;
use gfx::Fonts;
use settings::{Settings, BLINKS, DESIGNS, PALETTES, SIZES, STYLES};
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;
use tiny_skia::Pixmap;
use timer::{Now, Phase};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
/// Этим сообщением проводник сообщает, что панель задач перезапустилась.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Windows иногда вызывает оконную процедуру повторно, изнутри наших же вызовов:
/// тогда App уже занят, и сообщение просто пропускаем.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut app = cell.try_borrow_mut().ok()?;
        app.as_mut().map(f)
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Прозрачное окно поверх всех: картинку с альфа-каналом задаём целиком.
struct Layer {
    hwnd: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    size: (i32, i32),
    shown: bool,
}

impl Layer {
    unsafe fn new(class: &[u16], extra: WINDOW_EX_STYLE) -> Layer {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | extra,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        let dc = CreateCompatibleDC(null_mut());
        Layer { hwnd, dc, bitmap: null_mut(), bits: null_mut(), size: (0, 0), shown: false }
    }

    unsafe fn present(&mut self, pm: &Pixmap, x: i32, y: i32) {
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        if self.size != (w, h) {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h; // строки сверху вниз
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                return;
            }
            SelectObject(self.dc, bitmap);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            (self.bitmap, self.bits, self.size) = (bitmap, bits as *mut u8, (w, h));
        }
        // tiny-skia отдаёт RGBA, а GDI ждёт BGRA
        let dst = std::slice::from_raw_parts_mut(self.bits, (w * h * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
            d.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
        let position = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(self.hwnd, null_mut(), &position, &size, self.dc, &origin, 0, &blend, ULW_ALPHA);
    }

    unsafe fn show(&mut self, on: bool) {
        if on == self.shown {
            return;
        }
        ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        if on {
            SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.shown = on;
    }
}

struct App {
    ctrl: HWND,
    top: Layer,
    left: Layer,
    right: Layer,
    clock: Layer,
    party: Layer,
    fonts: Fonts,
    cfg: Settings,
    dpi: f32,
    work: RECT,
    /// Верхняя и боковая полосы гирлянды.
    strips: Option<(Strip, Strip)>,
    /// Салют, время запуска и длительность в секундах.
    show: Option<(Fireworks, Instant, f32)>,
    icon: HICON,
    start: Instant,
    last_t: f32,
    ticks: u32,
    busy: bool,
    was_party: bool,
    /// Где схватили таймер относительно его угла.
    drag: Option<(i32, i32)>,
}

impl App {
    fn scale(&self) -> f32 {
        self.dpi * SIZES[self.cfg.size]
    }

    fn thickness(&self) -> i32 {
        (garland::THICKNESS * self.dpi).ceil() as i32
    }

    fn clock_size(&self) -> (i32, i32) {
        let (w, h) = self.cfg.design.size();
        ((w * self.scale()).ceil() as i32, (h * self.scale()).ceil() as i32)
    }

    /// Готовые места: 0 и 1 сверху слева и справа, 2 по центру, 3 и 4 снизу.
    fn preset(&self, which: usize) -> (i32, i32) {
        let (w, h) = self.clock_size();
        let wa = self.work;
        let gap = (24.0 * self.dpi) as i32;
        let side = if self.cfg.garland && self.cfg.sides { self.thickness() } else { gap };
        let top = wa.top + if self.cfg.garland { self.thickness() } else { gap };
        let (left, right, bottom) = (wa.left + side, wa.right - w - side, wa.bottom - h - gap);
        match which {
            0 => (left, top),
            1 => (right, top),
            2 => ((wa.left + wa.right - w) / 2, (wa.top + wa.bottom - h) / 2),
            3 => (left, bottom),
            _ => (right, bottom),
        }
    }

    unsafe fn clock_pos(&self) -> (i32, i32) {
        let (x, y) = self.cfg.pos.unwrap_or_else(|| self.preset(1));
        let (w, h) = self.clock_size();
        // не даём таймеру потеряться за краем, например после смены разрешения
        let (vx, vy) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let max_x = (vx + vw - w / 2).max(vx - w / 2);
        let max_y = (vy + vh - h / 2).max(vy);
        (x.clamp(vx - w / 2, max_x), y.clamp(vy, max_y))
    }

    unsafe fn rebuild(&mut self) {
        self.work = work_area();
        let width = (self.work.right - self.work.left).max(1) as u32;
        // боковые идут от самого верха, чтобы в углах получалась сплошная рамка
        let height = (self.work.bottom - self.work.top).max(1) as u32;
        let top = Strip::new(width, self.dpi, self.cfg.style);
        let side = Strip::new(height, self.dpi, self.cfg.style);
        self.strips = top.zip(side);
    }

    unsafe fn launch(&mut self, seconds: f32) {
        let w = GetSystemMetrics(SM_CXSCREEN).max(1) as u32;
        // на пиксель меньше экрана, чтобы Windows не приняла салют за полноэкранную игру
        let h = (GetSystemMetrics(SM_CYSCREEN) - 1).max(1) as u32;
        let (Phase::Party { year } | Phase::Left { year, .. }) = timer::phase(&local_now());
        let fireworks = Fireworks::new(w, h, self.dpi, year, &self.fonts);
        self.show = fireworks.map(|f| (f, Instant::now(), seconds));
    }

    /// Один кадр анимации.
    unsafe fn tick(&mut self) {
        let t = self.start.elapsed().as_secs_f32();
        let dt = (t - self.last_t).min(0.1);
        self.last_t = t;
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 30 == 0 {
            let (a, b) = (work_area(), self.work);
            if (a.left, a.top, a.right, a.bottom) != (b.left, b.top, b.right, b.bottom) {
                self.rebuild();
            }
            self.busy = self.cfg.hide_fullscreen && self.show.is_none() && fullscreen_busy();
        }
        let now = local_now();
        let party = matches!(timer::phase(&now), Phase::Party { .. });
        if party && !self.was_party {
            self.launch(60.0);
        }
        self.was_party = party;

        // окно не в фокусе может не получить мышь, если курсор убежал за его край,
        // поэтому пока таймер тащат, следим за курсором и кнопкой сами
        if self.drag.is_some() {
            if primary_button_down() {
                self.drag_move();
            } else {
                self.drag_end();
            }
        }

        let garland = self.cfg.garland && !self.busy;
        let sides = garland && self.cfg.sides;
        let (wa, thickness) = (self.work, self.thickness());
        if let Some((top, side)) = &self.strips {
            if garland {
                let frame = top.frame(t, self.cfg.palette, self.cfg.blink);
                self.top.present(&frame, wa.left, wa.top);
            }
            if sides {
                let frame = side.frame(t + 2.3, self.cfg.palette, self.cfg.blink);
                if let (Some(l), Some(r)) = (garland::to_side(&frame, false), garland::to_side(&frame, true)) {
                    self.left.present(&l, wa.left, wa.top);
                    self.right.present(&r, wa.right - thickness, wa.top);
                }
            }
        }
        self.top.show(garland);
        self.left.show(sides);
        self.right.show(sides);

        let clock = self.cfg.timer && !self.busy;
        if clock {
            if let Some(pm) = timer::render(self.cfg.design, self.scale(), t, &now, &self.fonts) {
                let (x, y) = self.clock_pos();
                self.clock.present(&pm, x, y);
            }
        }
        self.clock.show(clock);

        if let Some((fireworks, started, seconds)) = &mut self.show {
            let age = started.elapsed().as_secs_f32();
            if age > *seconds + 3.0 {
                self.show = None;
            } else if let Some(pm) = fireworks.frame(dt, age < *seconds) {
                self.party.present(&pm, 0, 0);
            }
        }
        self.party.show(self.show.is_some());
    }

    unsafe fn drag_start(&mut self) {
        let mut cursor = POINT { x: 0, y: 0 };
        let mut rect: RECT = zeroed();
        GetCursorPos(&mut cursor);
        GetWindowRect(self.clock.hwnd, &mut rect);
        self.drag = Some((cursor.x - rect.left, cursor.y - rect.top));
    }

    unsafe fn drag_move(&mut self) {
        let Some((dx, dy)) = self.drag else { return };
        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        self.cfg.pos = Some((cursor.x - dx, cursor.y - dy));
        let (x, y) = self.clock_pos();
        SetWindowPos(self.clock.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }

    fn drag_end(&mut self) {
        if self.drag.take().is_some() {
            self.cfg.save();
        }
    }

    unsafe fn command(&mut self, id: usize) {
        match id {
            100..=102 => self.cfg.design = DESIGNS[id - 100],
            110..=112 => self.cfg.size = id - 110,
            120..=124 => {
                self.cfg.pos = Some(self.preset(id - 120));
                self.cfg.timer = true;
            }
            130 | 131 => {
                self.cfg.style = STYLES[id - 130];
                self.rebuild();
            }
            140..=142 => self.cfg.palette = PALETTES[id - 140],
            150..=152 => self.cfg.blink = BLINKS[id - 150],
            160 => self.cfg.sides = !self.cfg.sides,
            161 => self.cfg.garland = !self.cfg.garland,
            162 => self.cfg.timer = !self.cfg.timer,
            163 => {
                self.cfg.hide_fullscreen = !self.cfg.hide_fullscreen;
                self.busy = false;
            }
            170 => self.launch(12.0),
            199 => PostQuitMessage(0),
            _ => return,
        }
        self.cfg.save();
    }

    /// Значок возле часов: NIM_ADD — добавить, NIM_DELETE — убрать.
    unsafe fn tray(&self, message: NOTIFY_ICON_MESSAGE) {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.ctrl;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = self.icon;
        let tip = wide("Новогодние гирлянды");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(message, &data);
    }
}

/// Физическая кнопка, которая сейчас работает как левая.
unsafe fn primary_button_down() -> bool {
    let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
    GetAsyncKeyState(if swapped { VK_RBUTTON } else { VK_LBUTTON } as i32) < 0
}

unsafe fn local_now() -> Now {
    let mut t: SYSTEMTIME = zeroed();
    GetLocalTime(&mut t);
    Now {
        year: t.wYear as u32,
        month: t.wMonth as u32,
        day: t.wDay as u32,
        hour: t.wHour as u32,
        min: t.wMinute as u32,
        sec: t.wSecond as u32,
        ms: t.wMilliseconds as u32,
    }
}

/// Экран без панели задач.
unsafe fn work_area() -> RECT {
    let mut r: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0);
    r
}

/// Запущена игра, видео на весь экран или презентация.
unsafe fn fullscreen_busy() -> bool {
    let mut state = 0;
    SHQueryUserNotificationState(&mut state) >= 0
        && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
}

unsafe fn item(menu: HMENU, id: usize, label: &str, checked: bool) {
    let flags = if checked { MF_STRING | MF_CHECKED } else { MF_STRING };
    AppendMenuW(menu, flags, id, wide(label).as_ptr());
}

unsafe fn submenu(menu: HMENU, label: &str, first: usize, items: &[&str], checked: Option<usize>) {
    let sub = CreatePopupMenu();
    for (i, text) in items.iter().enumerate() {
        item(sub, first + i, text, checked == Some(i));
    }
    AppendMenuW(menu, MF_POPUP, sub as usize, wide(label).as_ptr());
}

unsafe fn separator(menu: HMENU) {
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
}

unsafe fn show_menu() {
    // пока меню открыто, таймер продолжает тикать, поэтому App здесь не держим
    let Some((cfg, owner)) = with_app(|a| (a.cfg, a.ctrl)) else { return };
    let menu = CreatePopupMenu();
    let designs = ["Ёлочные шары", "Куранты", "Иней"];
    submenu(menu, "Дизайн таймера", 100, &designs, Some(cfg.design as usize));
    submenu(menu, "Размер таймера", 110, &["Маленький", "Средний", "Большой"], Some(cfg.size));
    let places = ["Слева сверху", "Справа сверху", "По центру", "Слева снизу", "Справа снизу"];
    submenu(menu, "Поставить таймер", 120, &places, None);
    separator(menu);
    submenu(menu, "Гирлянда", 130, &["Лампочки", "Еловая"], Some(cfg.style as usize));
    let palettes = ["Разноцветная", "Тёплая", "Ледяная"];
    submenu(menu, "Цвета", 140, &palettes, Some(cfg.palette as usize));
    let blinks = ["Мерцание", "Бегущие огни", "Волна"];
    submenu(menu, "Мигание", 150, &blinks, Some(cfg.blink as usize));
    item(menu, 160, "Гирлянды по бокам экрана", cfg.sides);
    separator(menu);
    item(menu, 161, "Показывать гирлянду", cfg.garland);
    item(menu, 162, "Показывать таймер", cfg.timer);
    item(menu, 163, "Прятать в играх и на весь экран", cfg.hide_fullscreen);
    item(menu, 170, "Проверить салют", false);
    separator(menu);
    item(menu, 199, "Выход", false);

    let mut cursor = POINT { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    SetForegroundWindow(owner); // иначе меню не закроется щелчком мимо
    let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
    let id = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, owner, null());
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(menu);
    if id > 0 {
        with_app(|a| a.command(id as usize));
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            with_app(|a| a.tick());
        }
        // мышь получает только таймер: остальные окна пропускают щелчки насквозь
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with_app(|a| a.drag_start());
        }
        WM_MOUSEMOVE => {
            with_app(|a| a.drag_move());
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with_app(|a| a.drag_end());
        }
        WM_RBUTTONUP => show_menu(),
        WM_TRAY => {
            if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                show_menu();
            }
        }
        _ => {
            if msg == TASKBAR_CREATED.load(Ordering::Relaxed) {
                with_app(|a| a.tray(NIM_ADD));
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
    }
    0
}

fn load_fonts() -> Option<Fonts> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    // жирный, самый жирный, праздничный и с засечками
    Fonts::load(
        &format!("{windows}\\Fonts\\"),
        [
            &["segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf"],
            &["seguibl.ttf", "segoeuib.ttf", "arialbd.ttf", "tahomabd.ttf"],
            &["segoescb.ttf", "segoeuib.ttf", "tahomabd.ttf"],
            &["palab.ttf", "timesbd.ttf", "georgiab.ttf", "tahomabd.ttf"],
        ],
    )
}

/// Значок программы: маленький ёлочный шар.
unsafe fn make_icon() -> HICON {
    if let Some(mut pm) = Pixmap::new(32, 32) {
        garland::ball(&mut pm, 16.0, 19.0, 11.5, 0);
        if let Ok(png) = pm.encode_png() {
            let icon = CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x0003_0000, 32, 32, 0);
            if !icon.is_null() {
                return icon;
            }
        }
    }
    LoadIconW(null_mut(), IDI_APPLICATION)
}

fn main() {
    unsafe {
        CreateMutexW(null(), 0, wide("NewYearGarlands.single").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return; // уже запущено
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Some(fonts) = load_fonts() else {
            let (text, title) = (wide("Не нашлись системные шрифты."), wide("Гирлянды"));
            MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
            return;
        };

        let instance = GetModuleHandleW(null());
        let class = wide("NewYearGarlandsWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_SIZEALL);
        RegisterClassW(&wc);
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        TASKBAR_CREATED.store(taskbar, Ordering::Relaxed);

        // невидимое окно: получает тики, нажатия на значок и держит меню
        let ctrl = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        let mut app = App {
            ctrl,
            top: Layer::new(&class, WS_EX_TRANSPARENT),
            left: Layer::new(&class, WS_EX_TRANSPARENT),
            right: Layer::new(&class, WS_EX_TRANSPARENT),
            clock: Layer::new(&class, 0),
            party: Layer::new(&class, WS_EX_TRANSPARENT),
            fonts,
            cfg: Settings::load(),
            dpi: GetDpiForSystem() as f32 / 96.0,
            work: zeroed(),
            strips: None,
            show: None,
            icon: make_icon(),
            start: Instant::now(),
            last_t: 0.0,
            ticks: 0,
            busy: false,
            was_party: false,
            drag: None,
        };
        app.rebuild();
        app.tray(NIM_ADD);
        app.tick();
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        SetTimer(ctrl, 1, 33, None);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with_app(|a| a.tray(NIM_DELETE));
    }
}
