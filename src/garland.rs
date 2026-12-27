//! Гирлянды: лампочки на проводе или еловая ветка с огоньками.
use crate::gfx::*;
use std::f32::consts::TAU;
use tiny_skia::{Path, PathBuilder, Pixmap};

/// Толщина полосы гирлянды в логических пикселях.
pub const THICKNESS: f32 = 80.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Lamps,
    Pine,
}

#[derive(Clone, Copy)]
pub enum Palette {
    Colorful,
    Warm,
    Ice,
}

#[derive(Clone, Copy)]
pub enum Blink {
    Twinkle,
    Chase,
    Wave,
}

impl Palette {
    fn color(self, i: usize) -> C {
        let list: &[C] = match self {
            Palette::Colorful => &[
                C(255, 66, 78, 255),
                C(255, 192, 36, 255),
                C(44, 214, 108, 255),
                C(54, 156, 255, 255),
                C(214, 100, 255, 255),
            ],
            Palette::Warm => &[C(255, 208, 122, 255), C(255, 172, 66, 255), C(255, 232, 176, 255)],
            Palette::Ice => &[C(150, 222, 255, 255), C(72, 160, 255, 255), C(232, 244, 255, 255)],
        };
        list[i % list.len()]
    }
}

/// Яркость огонька номер `i` в момент `t`.
fn brightness(blink: Blink, i: usize, t: f32) -> f32 {
    let k = i as f32;
    match blink {
        Blink::Twinkle => {
            let speed = 1.5 + 2.5 * rnd(i as u32);
            let phase = TAU * rnd(i as u32 + 977);
            0.3 + 0.7 * (0.5 + 0.5 * (t * speed + phase).sin())
        }
        Blink::Chase => 1.0 - (t * 6.0 - k).rem_euclid(4.0) / 4.0 * 0.8,
        Blink::Wave => 0.3 + 0.7 * (0.5 + 0.5 * (t * 2.6 - k * 0.55).sin()),
    }
}

/// Еловые иголки вдоль провисающей ветки. `y` задаёт высоту ветки (логические пиксели).
pub fn needles(pm: &mut Pixmap, s: f32, x0: f32, x1: f32, y: &dyn Fn(f32) -> f32) {
    const GREEN: [C; 3] = [C(22, 72, 46, 255), C(38, 110, 68, 255), C(70, 148, 92, 255)];
    let twig: Vec<_> = (0..=((x1 - x0) / 4.0) as u32)
        .map(|i| x0 + i as f32 * 4.0)
        .map(|x| (x * s, y(x) * s))
        .collect();
    stroke(pm, poly(&twig, false), 3.0 * s, C(96, 62, 36, 255));
    for i in 0..((x1 - x0) / 1.3) as u32 {
        let x = x0 + i as f32 * 1.3;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let angle = side * (0.45 + 0.9 * rnd(i * 3));
        let len = 8.0 + 10.0 * rnd(i * 3 + 1);
        let end = ((x + angle.cos() * len) * s, (y(x) + angle.sin() * len) * s);
        let color = GREEN[(rnd(i * 3 + 2) * 3.0) as usize % 3];
        line(pm, (x * s, y(x) * s), end, 1.4 * s, color);
    }
}

/// Стеклянный ёлочный шар с металлической «шапочкой».
pub fn ball(pm: &mut Pixmap, x: f32, y: f32, r: f32, kind: usize) {
    const BALLS: [[C; 3]; 4] = [
        [C(255, 150, 150, 255), C(212, 34, 58, 255), C(104, 6, 24, 255)],
        [C(140, 205, 255, 255), C(30, 104, 206, 255), C(8, 34, 92, 255)],
        [C(140, 240, 180, 255), C(22, 148, 82, 255), C(4, 62, 36, 255)],
        [C(255, 236, 170, 255), C(214, 150, 28, 255), C(108, 66, 4, 255)],
    ];
    let [hi, base, lo] = BALLS[kind % 4];
    let center = (x - r * 0.35, y - r * 0.4);
    radial(pm, circle(x, y, r), center, r * 1.6, &[(0.0, hi), (0.45, base), (1.0, lo)]);
    stroke(pm, circle(x, y, r - 0.8), 1.2, WHITE.a(0.2));
    fill(pm, oval(x - r * 0.42, y - r * 0.5, r * 0.2, r * 0.12), WHITE.a(0.65));
    stroke(pm, circle(x, y - r * 1.25, r * 0.11), r * 0.05 + 0.6, C(232, 190, 90, 255));
    let cap = round_rect(x - r * 0.22, y - r * 1.16, r * 0.44, r * 0.25, r * 0.06);
    let gold = [(0.0, C(255, 232, 160, 255)), (1.0, C(168, 118, 32, 255))];
    vertical(pm, cap, y - r * 1.16, y - r * 0.91, &gold);
}

fn bow(pm: &mut Pixmap, x: f32, y: f32, s: f32) {
    let red = C(206, 30, 52, 255);
    for side in [-1.0, 1.0] {
        let wing = [(x, y), (x + side * 13.0 * s, y - 7.0 * s), (x + side * 13.0 * s, y + 7.0 * s)];
        fill(pm, poly(&wing, true), red);
        line(pm, (x, y), (x + side * 7.0 * s, y + 18.0 * s), 3.0 * s, red);
    }
    fill(pm, circle(x, y, 3.8 * s), C(255, 92, 104, 255));
}

fn bulb(x: f32, y: f32, s: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(x - 3.0 * s, y);
    pb.cubic_to(x - 4.0 * s, y + 3.0 * s, x - 7.5 * s, y + 6.0 * s, x - 7.0 * s, y + 11.5 * s);
    pb.cubic_to(x - 6.5 * s, y + 17.0 * s, x - 2.0 * s, y + 20.0 * s, x, y + 22.0 * s);
    pb.cubic_to(x + 2.0 * s, y + 20.0 * s, x + 6.5 * s, y + 17.0 * s, x + 7.0 * s, y + 11.5 * s);
    pb.cubic_to(x + 7.5 * s, y + 6.0 * s, x + 4.0 * s, y + 3.0 * s, x + 3.0 * s, y);
    pb.close();
    pb.finish()
}

pub struct Strip {
    style: Style,
    s: f32,
    /// Всё, что не мигает: провод, иголки, банты.
    base: Pixmap,
    lights: Vec<(f32, f32)>,
}

impl Strip {
    /// `len` — длина полосы в физических пикселях, `s` — масштаб экрана.
    pub fn new(len: u32, s: f32, style: Style) -> Option<Strip> {
        let mut base = Pixmap::new(len.max(1), (THICKNESS * s).ceil() as u32)?;
        let total = len as f32 / s;
        let spans = (total / 260.0).round().max(1.0);
        let span = total / spans;
        let droop = if style == Style::Lamps { 28.0 } else { 20.0 };
        let y = move |x: f32| 5.0 + droop * (1.0 - (2.0 * (x / span).fract() - 1.0).powi(2));
        let mut lights = Vec::new();
        match style {
            Style::Lamps => {
                // два перевитых провода
                for (sign, color) in [(1.0, C(24, 58, 40, 255)), (-1.0, C(56, 112, 74, 255))] {
                    let points: Vec<_> = (0..=(total / 3.0) as u32)
                        .map(|i| i as f32 * 3.0)
                        .map(|x| (x * s, (y(x) + sign * 1.5 * (x / 6.0).sin()) * s))
                        .collect();
                    stroke(&mut base, poly(&points, false), 1.8 * s, color);
                }
                let mut x = 22.0;
                while x < total - 10.0 {
                    lights.push((x * s, y(x) * s));
                    x += 44.0;
                }
            }
            Style::Pine => {
                needles(&mut base, s, 0.0, total, &y);
                for k in 0..=spans as u32 {
                    bow(&mut base, k as f32 * span * s, 9.0 * s, s);
                }
                for k in 0..spans as u32 {
                    let x = (k as f32 + 0.5) * span;
                    ball(&mut base, x * s, (y(x) + 24.0) * s, 11.0 * s, k as usize);
                }
                let mut i = 0;
                while 16.0 + i as f32 * 32.0 < total - 8.0 {
                    let x = 16.0 + i as f32 * 32.0;
                    lights.push((x * s, (y(x) + rnd(i) * 10.0 - 4.0) * s));
                    i += 1;
                }
            }
        }
        Some(Strip { style, s, base, lights })
    }

    pub fn frame(&self, t: f32, palette: Palette, blink: Blink) -> Pixmap {
        let mut pm = self.base.clone();
        let s = self.s;
        for (i, &(x, y)) in self.lights.iter().enumerate() {
            let c = palette.color(i);
            let b = brightness(blink, i, t);
            match self.style {
                Style::Lamps => {
                    glow(&mut pm, x, y + 17.0 * s, 24.0 * s, c.a(0.7 * b));
                    fill(&mut pm, round_rect(x - 3.5 * s, y, 7.0 * s, 8.0 * s, 1.5 * s), C(40, 46, 42, 255));
                    let body = c.mix(C(20, 20, 30, 255), 0.55 * (1.0 - b));
                    fill(&mut pm, bulb(x, y + 7.0 * s, s), body);
                    fill(&mut pm, oval(x - 2.4 * s, y + 15.0 * s, 1.5 * s, 3.4 * s), WHITE.a(0.8 * b));
                }
                Style::Pine => {
                    glow(&mut pm, x, y, 15.0 * s, c.a(0.85 * b));
                    let core = c.mix(WHITE, 0.45 * b).mix(C(40, 40, 50, 255), 0.5 * (1.0 - b));
                    fill(&mut pm, circle(x, y, 3.4 * s), core);
                }
            }
        }
        pm
    }
}

/// Поворачивает горизонтальную полосу в боковую: «низ» гирлянды смотрит внутрь экрана.
pub fn to_side(strip: &Pixmap, right: bool) -> Option<Pixmap> {
    let (w, h) = (strip.width() as usize, strip.height() as usize);
    let mut out = Pixmap::new(h as u32, w as u32)?;
    let src = strip.data();
    let dst = out.data_mut();
    for y in 0..w {
        for x in 0..h {
            let from = ((if right { h - 1 - x } else { x }) * w + y) * 4;
            let to = (y * h + x) * 4;
            dst[to..to + 4].copy_from_slice(&src[from..from + 4]);
        }
    }
    Some(out)
}
