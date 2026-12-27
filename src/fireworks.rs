//! Салют на весь экран в полночь.
use crate::gfx::*;
use std::f32::consts::TAU;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const COLORS: [C; 6] = [
    C(255, 80, 90, 255),
    C(255, 200, 60, 255),
    C(70, 230, 130, 255),
    C(80, 170, 255, 255),
    C(220, 120, 255, 255),
    C(255, 240, 220, 255),
];

struct Rocket {
    x: f32,
    y: f32,
    vy: f32,
    top: f32,
    color: C,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    color: C,
}

pub struct Fireworks {
    w: u32,
    h: u32,
    s: f32,
    age: f32,
    wait: f32,
    seed: u32,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    /// Вспышки на месте взрывов: (x, y, остаток яркости, цвет).
    flashes: Vec<(f32, f32, f32, C)>,
    greeting: Pixmap,
}

impl Fireworks {
    pub fn new(w: u32, h: u32, s: f32, year: u32, fonts: &Fonts) -> Option<Fireworks> {
        let mut greeting = Pixmap::new(w, (220.0 * s) as u32)?;
        let text = format!("С Новым {year} годом!");
        let (gold, red) = (C(255, 232, 170, 255), C(216, 46, 40, 255));
        let cx = w as f32 / 2.0;
        fonts.text_glow(&mut greeting, Face::Script, &text, cx, 130.0 * s, 72.0 * s, gold, red, (12.0 * s) as usize);
        Some(Fireworks { w, h, s, age: 0.0, wait: 0.0, seed: 1, rockets: Vec::new(), sparks: Vec::new(), flashes: Vec::new(), greeting })
    }

    fn next(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(1);
        rnd(self.seed)
    }

    fn step(&mut self, dt: f32, launching: bool) {
        let (s, w, h) = (self.s, self.w as f32, self.h as f32);
        self.age += dt;
        self.wait -= dt;
        if launching && self.wait <= 0.0 {
            self.wait = 0.15 + 0.4 * self.next();
            let x = w * (0.08 + 0.84 * self.next());
            let top = h * (0.1 + 0.32 * self.next());
            let vy = -h * (0.7 + 0.3 * self.next());
            let color = COLORS[(self.next() * COLORS.len() as f32) as usize % COLORS.len()];
            self.rockets.push(Rocket { x, y: h, vy, top, color });
        }
        let mut bursts = Vec::new();
        self.rockets.retain_mut(|r| {
            r.y += r.vy * dt;
            let flying = r.y > r.top;
            if !flying {
                bursts.push((r.x, r.y, r.color));
            }
            flying
        });
        for (x, y, color) in bursts {
            self.flashes.push((x, y, 1.0, color));
            for _ in 0..130 {
                let a = self.next() * TAU;
                let v = self.next().sqrt() * 360.0 * s;
                let life = 1.3 + 1.0 * self.next();
                let (vx, vy) = (a.cos() * v, a.sin() * v);
                self.sparks.push(Spark { x, y, vx, vy, life, max: life, color });
            }
        }
        let drag = 0.25f32.powf(dt);
        for p in &mut self.sparks {
            p.vx *= drag;
            p.vy = p.vy * drag + 130.0 * s * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.sparks.retain(|p| p.life > 0.0);
        for f in &mut self.flashes {
            f.2 -= dt * 2.5;
        }
        self.flashes.retain(|f| f.2 > 0.0);
    }

    pub fn frame(&mut self, dt: f32, launching: bool) -> Option<Pixmap> {
        self.step(dt, launching);
        let s = self.s;
        let mut pm = Pixmap::new(self.w, self.h)?;
        for r in &self.rockets {
            line(&mut pm, (r.x, r.y + 20.0 * s), (r.x, r.y), 2.8 * s, r.color.mix(WHITE, 0.5));
        }
        for &(x, y, life, color) in &self.flashes {
            glow(&mut pm, x, y, 120.0 * s, color.a(0.55 * life));
        }
        for p in &self.sparks {
            // искры долго остаются яркими и гаснут только под конец
            let a = (p.life / p.max).clamp(0.0, 1.0).sqrt();
            let tail = (p.x - p.vx * 0.09, p.y - p.vy * 0.09);
            line(&mut pm, tail, (p.x, p.y), 3.4 * s, p.color.a(a));
            fill(&mut pm, circle(p.x, p.y, 2.6 * s), p.color.mix(WHITE, 0.6).a(a));
        }
        // поздравление плавно проявляется и гаснет вместе с салютом
        let fade = if launching || !self.sparks.is_empty() { 1.0 } else { 0.5 };
        let paint = PixmapPaint { opacity: (self.age / 1.5).min(fade), ..PixmapPaint::default() };
        let top = (self.h as f32 * 0.3) as i32;
        pm.draw_pixmap(0, top, self.greeting.as_ref(), &paint, Transform::identity(), None);
        Some(pm)
    }
}
