//! Отсчёт до Нового года и три дизайна таймера.
use crate::garland::{ball, needles};
use crate::gfx::*;
use std::f32::consts::{PI, TAU};
use tiny_skia::{Color, Pixmap};

#[derive(Clone, Copy, PartialEq)]
pub enum Design {
    Baubles,
    Chimes,
    Frost,
}

impl Design {
    /// Размер в логических пикселях.
    pub fn size(self) -> (f32, f32) {
        match self {
            Design::Baubles => (460.0, 256.0),
            Design::Chimes => (280.0, 368.0),
            Design::Frost => (440.0, 172.0),
        }
    }
}

/// Местное время.
#[derive(Clone, Copy)]
pub struct Now {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub min: u32,
    pub sec: u32,
    pub ms: u32,
}

#[derive(Clone, Copy)]
pub enum Phase {
    Left { d: u32, h: u32, m: u32, s: u32, year: u32 },
    /// Весь день 1 января.
    Party { year: u32 },
}

pub fn phase(n: &Now) -> Phase {
    if n.month == 1 && n.day == 1 {
        return Phase::Party { year: n.year };
    }
    let leap = n.year % 4 == 0 && (n.year % 100 != 0 || n.year % 400 == 0);
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let day_of_year: u32 = months[..(n.month - 1) as usize].iter().sum::<u32>() + n.day;
    let days_in_year: u32 = months.iter().sum();
    let left = (days_in_year - day_of_year) * 86400 + 86400 - (n.hour * 3600 + n.min * 60 + n.sec);
    Phase::Left { d: left / 86400, h: left / 3600 % 24, m: left / 60 % 60, s: left % 60, year: n.year + 1 }
}

const UNITS: [[&str; 3]; 4] = [
    ["день", "дня", "дней"],
    ["час", "часа", "часов"],
    ["минута", "минуты", "минут"],
    ["секунда", "секунды", "секунд"],
];

/// 1 день, 2 дня, 5 дней.
fn plural(n: u32, forms: [&'static str; 3]) -> &'static str {
    match (n % 10, n % 100) {
        (1, h) if h != 11 => forms[0],
        (2..=4, h) if !(12..=14).contains(&h) => forms[1],
        _ => forms[2],
    }
}

pub fn render(design: Design, s: f32, t: f32, now: &Now, fonts: &Fonts) -> Option<Pixmap> {
    let (w, h) = design.size();
    let mut pm = Pixmap::new((w * s).ceil() as u32, (h * s).ceil() as u32)?;
    // почти невидимый фон, чтобы таймер можно было схватить мышью за любое место
    pm.fill(Color::from_rgba8(0, 0, 0, 1));
    let p = phase(now);
    match (design, p) {
        (Design::Chimes, _) => chimes(&mut pm, s, now, p, fonts),
        (_, Phase::Party { year }) => party(&mut pm, s, t, year, (w, h), fonts),
        (Design::Baubles, Phase::Left { d, h, m, s: sec, year }) => {
            baubles(&mut pm, s, t, [d, h, m, sec], year, fonts)
        }
        (Design::Frost, Phase::Left { d, h, m, s: sec, year }) => {
            frost(&mut pm, s, t, [d, h, m, sec], year, fonts)
        }
    }
    Some(pm)
}

fn baubles(pm: &mut Pixmap, s: f32, t: f32, left: [u32; 4], year: u32, fonts: &Fonts) {
    let branch = |x: f32| 16.0 + 18.0 * ((x - 8.0) / 444.0 * PI).sin();
    needles(pm, s, 8.0, 452.0, &branch);
    for i in 0..9 {
        let x = 30.0 + i as f32 * 50.0;
        let y = (branch(x) + 5.0) * s;
        let b = 0.5 + 0.5 * (t * 2.0 + i as f32 * 1.9).sin();
        glow(pm, x * s, y, 11.0 * s, C(255, 206, 110, 255).a(0.3 + 0.7 * b));
        fill(pm, circle(x * s, y, 2.4 * s), C(255, 242, 206, 255));
    }
    for (i, &v) in left.iter().enumerate() {
        let hook = 68.0 + 108.0 * i as f32;
        let y = [118.0, 136.0, 122.0, 142.0][i];
        let x = hook + (t * 1.1 + i as f32 * 1.7).sin() * 3.0;
        let r = 46.0;
        line(pm, (hook * s, branch(hook) * s), (x * s, (y - r * 1.34) * s), 1.3 * s, C(232, 200, 130, 235));
        ball(pm, x * s, y * s, r * s, i);
        let number = v.to_string();
        fonts.text(pm, Face::Heavy, &number, x * s, (y + 11.0) * s, 36.0 * s, BLACK.a(0.45));
        fonts.text(pm, Face::Heavy, &number, x * s, (y + 9.0) * s, 36.0 * s, WHITE);
        fonts.text(pm, Face::Bold, plural(v, UNITS[i]), x * s, (y + 28.0) * s, 13.0 * s, WHITE);
    }
    let title = format!("до {year} года");
    let (gold, dark) = (C(255, 224, 150, 255), C(8, 12, 30, 255));
    fonts.text_glow(pm, Face::Script, &title, 230.0 * s, 236.0 * s, 28.0 * s, gold, dark, (4.0 * s) as usize);
}

fn crystal(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: C) {
    let width = (r * 0.09).max(1.0);
    for i in 0..6 {
        let a = i as f32 * PI / 3.0;
        line(pm, (x, y), (x + a.cos() * r, y + a.sin() * r), width, c);
        let (mx, my) = (x + a.cos() * r * 0.55, y + a.sin() * r * 0.55);
        for side in [-0.8, 0.8] {
            let b: f32 = a + side;
            line(pm, (mx, my), (mx + b.cos() * r * 0.32, my + b.sin() * r * 0.32), width, c);
        }
    }
}

fn frost_card(pm: &mut Pixmap, s: f32, t: f32, (w, h): (f32, f32)) {
    let card = || round_rect(6.0 * s, 6.0 * s, (w - 12.0) * s, (h - 12.0) * s, 26.0 * s);
    let night = [(0.0, C(34, 66, 112, 230)), (1.0, C(9, 20, 46, 238))];
    vertical(pm, card(), 6.0 * s, (h - 6.0) * s, &night);
    let corners = [
        (34.0, 32.0, 17.0, 0.35),
        (58.0, 21.0, 7.0, 0.25),
        (w - 34.0, h - 33.0, 18.0, 0.3),
        (w - 60.0, h - 21.0, 8.0, 0.22),
        (w - 28.0, 30.0, 10.0, 0.25),
        (27.0, h - 28.0, 9.0, 0.2),
    ];
    for (x, y, r, a) in corners {
        crystal(pm, x * s, y * s, r * s, C(215, 235, 255, 255).a(a));
    }
    // падающий снег
    for i in 0..34u32 {
        let x = 16.0 + rnd(i * 5) * (w - 32.0) + (t * 0.9 + i as f32).sin() * 4.0;
        let fall = rnd(i * 5 + 1) * (h - 22.0) + t * (9.0 + 14.0 * rnd(i * 5 + 2));
        let y = 11.0 + fall % (h - 22.0);
        let r = 0.7 + 1.4 * rnd(i * 5 + 3);
        fill(pm, circle(x * s, y * s, r * s), WHITE.a(0.2 + 0.45 * rnd(i * 5 + 4)));
    }
    stroke(pm, card(), 1.4 * s, C(190, 222, 255, 95));
}

fn frost(pm: &mut Pixmap, s: f32, t: f32, left: [u32; 4], year: u32, fonts: &Fonts) {
    frost_card(pm, s, t, Design::Frost.size());
    let title = format!("До Нового {year} года");
    fonts.text(pm, Face::Bold, &title, 220.0 * s, 42.0 * s, 18.0 * s, C(208, 232, 255, 255));
    for (i, &v) in left.iter().enumerate() {
        let x = (74.0 + 97.4 * i as f32) * s;
        let number = if i == 0 { v.to_string() } else { format!("{v:02}") };
        let halo = C(80, 150, 255, 150);
        fonts.text_glow(pm, Face::Heavy, &number, x, 112.0 * s, 52.0 * s, WHITE, halo, (5.0 * s) as usize);
        fonts.text(pm, Face::Bold, plural(v, UNITS[i]), x, 142.0 * s, 14.0 * s, C(160, 198, 240, 255));
    }
}

fn sparkle(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: C) {
    if r < 0.5 {
        return;
    }
    let q = r * 0.2;
    let star = [
        (x, y - r),
        (x + q, y - q),
        (x + r, y),
        (x + q, y + q),
        (x, y + r),
        (x - q, y + q),
        (x - r, y),
        (x - q, y - q),
    ];
    fill(pm, poly(&star, true), c);
}

fn party(pm: &mut Pixmap, s: f32, t: f32, year: u32, (w, h): (f32, f32), fonts: &Fonts) {
    frost_card(pm, s, t, (w, h));
    let (cx, mid, blur) = (w / 2.0 * s, h / 2.0, (7.0 * s) as usize);
    let gold = C(255, 226, 150, 255);
    fonts.text_glow(pm, Face::Script, "С Новым", cx, (mid - 8.0) * s, 44.0 * s, gold, C(255, 150, 40, 190), blur);
    let second = format!("{year} годом!");
    fonts.text_glow(pm, Face::Script, &second, cx, (mid + 50.0) * s, 48.0 * s, WHITE, C(255, 80, 100, 200), blur);
    for i in 0..18u32 {
        let x = 20.0 + rnd(i * 7) * (w - 40.0);
        let y = 16.0 + rnd(i * 7 + 1) * (h - 32.0);
        let b = (t * 3.0 + rnd(i * 7 + 2) * TAU).sin().max(0.0);
        sparkle(pm, x * s, y * s, 7.0 * b * s, C(255, 236, 170, 255).a(b));
    }
}

fn hand(pm: &mut Pixmap, (cx, cy): (f32, f32), turn: f32, len: f32, width: f32, color: C) {
    let a = turn * TAU;
    let (dx, dy) = (a.sin(), -a.cos());
    let (px, py) = (-dy * width / 2.0, dx * width / 2.0);
    let tail = len * 0.18;
    let shape = [
        (cx + px, cy + py),
        (cx + dx * len, cy + dy * len),
        (cx - px, cy - py),
        (cx - dx * tail, cy - dy * tail),
    ];
    fill(pm, poly(&shape, true), color);
}

/// Сугроб на макушке часов.
fn snow_cap(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, s: f32) {
    let point = |i: u32, outer: bool| {
        let k = i as f32 / 24.0;
        let a = -0.95 + 1.9 * k;
        let bulge = (PI * k).sin();
        let radius = if outer {
            r + (1.0 + 7.0 * bulge) * s
        } else {
            r - (2.0 + 5.0 * bulge + 2.5 * (k * 17.0).sin().abs() * bulge) * s
        };
        (cx + a.sin() * radius, cy - a.cos() * radius)
    };
    let shape: Vec<_> = (0..=24)
        .map(|i| point(i, true))
        .chain((0..=24).rev().map(|i| point(i, false)))
        .collect();
    fill(pm, poly(&shape, true), C(244, 248, 255, 255));
}

/// «Куранты»: стрелки показывают настоящее время и в полночь сходятся на XII.
fn chimes(pm: &mut Pixmap, s: f32, now: &Now, p: Phase, fonts: &Fonts) {
    let (cx, cy, r) = (140.0 * s, 140.0 * s, 126.0 * s);
    let shadow = circle(cx, cy + 4.0 * s, r + 12.0 * s);
    radial(pm, shadow, (cx, cy + 4.0 * s), r + 12.0 * s, &[(0.86, BLACK.a(0.45)), (1.0, BLACK.a(0.0))]);
    let rim = [(0.0, C(255, 236, 170, 255)), (0.5, C(205, 156, 55, 255)), (1.0, C(128, 88, 20, 255))];
    vertical(pm, circle(cx, cy, r), cy - r, cy + r, &rim);
    let bevel = [(0.0, C(110, 76, 18, 255)), (1.0, C(250, 218, 130, 255))];
    vertical(pm, circle(cx, cy, r - 8.0 * s), cy - r, cy + r, &bevel);
    let dial = [(0.0, C(42, 66, 124, 255)), (1.0, C(7, 12, 34, 255))];
    radial(pm, circle(cx, cy, r - 11.0 * s), (cx, cy - 30.0 * s), r * 1.35, &dial);

    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let (dx, dy) = (a.sin(), -a.cos());
        let (inner, width) = if i % 5 == 0 { (r - 23.0 * s, 2.2 * s) } else { (r - 19.0 * s, 1.0 * s) };
        let outer = r - 15.0 * s;
        let from = (cx + dx * inner, cy + dy * inner);
        line(pm, from, (cx + dx * outer, cy + dy * outer), width, GOLD.a(0.85));
    }
    const ROMAN: [&str; 12] = ["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"];
    for (i, numeral) in ROMAN.iter().enumerate() {
        let a = i as f32 / 12.0 * TAU;
        let d = r - 39.0 * s;
        fonts.text(pm, Face::Serif, numeral, cx + a.sin() * d, cy - a.cos() * d + 7.0 * s, 20.0 * s, GOLD);
    }
    let year = match p {
        Phase::Left { year, .. } | Phase::Party { year } => year,
    };
    fonts.text(pm, Face::Serif, &year.to_string(), cx, cy + 44.0 * s, 17.0 * s, GOLD.a(0.75));

    let sec = now.sec as f32 + now.ms as f32 / 1000.0;
    let min = now.min as f32 + sec / 60.0;
    let hour = (now.hour % 12) as f32 + min / 60.0;
    let ruby = C(232, 52, 72, 255);
    hand(pm, (cx, cy), hour / 12.0, 56.0 * s, 10.0 * s, GOLD);
    hand(pm, (cx, cy), min / 60.0, 86.0 * s, 7.0 * s, GOLD);
    hand(pm, (cx, cy), sec / 60.0, 96.0 * s, 2.8 * s, ruby);
    fill(pm, circle(cx, cy, 7.0 * s), GOLD);
    fill(pm, circle(cx, cy, 3.0 * s), ruby);
    snow_cap(pm, cx, cy, r, s);

    let plate = || round_rect(22.0 * s, 280.0 * s, 236.0 * s, 82.0 * s, 16.0 * s);
    let navy = [(0.0, C(30, 46, 92, 245)), (1.0, C(10, 16, 42, 245))];
    vertical(pm, plate(), 280.0 * s, 362.0 * s, &navy);
    stroke(pm, plate(), 1.6 * s, GOLD);
    match p {
        Phase::Left { d, h, m, s: left_sec, .. } => {
            let top = if d == 0 {
                "уже сегодня!".to_string()
            } else {
                format!("ещё {d} {}", plural(d, UNITS[0]))
            };
            fonts.text(pm, Face::Serif, &top, cx, 309.0 * s, 21.0 * s, GOLD);
            let clock = format!("{h:02}:{m:02}:{left_sec:02}");
            fonts.text(pm, Face::Serif, &clock, cx, 349.0 * s, 34.0 * s, WHITE);
        }
        Phase::Party { year } => {
            fonts.text(pm, Face::Script, "С Новым", cx, 312.0 * s, 25.0 * s, GOLD);
            let second = format!("{year} годом!");
            fonts.text(pm, Face::Script, &second, cx, 348.0 * s, 28.0 * s, WHITE);
        }
    }
}
