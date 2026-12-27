//! Мелкие помощники для рисования: фигуры (tiny-skia) и текст (fontdue).
use fontdue::{Font, FontSettings};
use std::rc::Rc;
use tiny_skia::*;

#[derive(Clone, Copy)]
pub struct C(pub u8, pub u8, pub u8, pub u8);

pub const WHITE: C = C(255, 255, 255, 255);
pub const BLACK: C = C(0, 0, 0, 255);
pub const GOLD: C = C(242, 207, 122, 255);

impl C {
    pub fn a(self, a: f32) -> C {
        C(self.0, self.1, self.2, (a.clamp(0.0, 1.0) * 255.0) as u8)
    }
    pub fn mix(self, o: C, t: f32) -> C {
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
        C(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2), m(self.3, o.3))
    }
    fn color(self) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, self.3)
    }
}

/// Дешёвое псевдослучайное число 0..1, одинаковое от кадра к кадру.
pub fn rnd(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / 16_777_216.0
}

fn paint(shader: Shader<'static>) -> Paint<'static> {
    Paint { shader, anti_alias: true, ..Paint::default() }
}

fn draw(pm: &mut Pixmap, path: &Path, shader: Shader<'static>) {
    pm.fill_path(path, &paint(shader), FillRule::Winding, Transform::identity(), None);
}

pub fn fill(pm: &mut Pixmap, path: Option<Path>, c: C) {
    if let Some(p) = path {
        draw(pm, &p, Shader::SolidColor(c.color()));
    }
}

pub fn stroke(pm: &mut Pixmap, path: Option<Path>, width: f32, c: C) {
    if let Some(p) = path {
        let s = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        pm.stroke_path(&p, &paint(Shader::SolidColor(c.color())), &s, Transform::identity(), None);
    }
}

pub fn poly(points: &[(f32, f32)], close: bool) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first.0, first.1);
    for p in rest {
        pb.line_to(p.0, p.1);
    }
    if close {
        pb.close();
    }
    pb.finish()
}

pub fn line(pm: &mut Pixmap, a: (f32, f32), b: (f32, f32), width: f32, c: C) {
    stroke(pm, poly(&[a, b], false), width, c);
}

pub fn circle(x: f32, y: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(x, y, r)
}

pub fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.push_oval(Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0)?);
    pb.finish()
}

pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.4477;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + k, x + k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn stops(list: &[(f32, C)]) -> Vec<GradientStop> {
    list.iter().map(|&(p, c)| GradientStop::new(p, c.color())).collect()
}

pub fn radial(pm: &mut Pixmap, path: Option<Path>, center: (f32, f32), radius: f32, colors: &[(f32, C)]) {
    let p = Point::from_xy(center.0, center.1);
    let shader = RadialGradient::new(p, p, radius, stops(colors), SpreadMode::Pad, Transform::identity());
    if let (Some(path), Some(shader)) = (path, shader) {
        draw(pm, &path, shader);
    }
}

pub fn vertical(pm: &mut Pixmap, path: Option<Path>, y0: f32, y1: f32, colors: &[(f32, C)]) {
    let (a, b) = (Point::from_xy(0.0, y0), Point::from_xy(0.0, y1));
    let shader = LinearGradient::new(a, b, stops(colors), SpreadMode::Pad, Transform::identity());
    if let (Some(path), Some(shader)) = (path, shader) {
        draw(pm, &path, shader);
    }
}

/// Мягкое свечение: цвет в центре, прозрачно по краю.
pub fn glow(pm: &mut Pixmap, x: f32, y: f32, r: f32, c: C) {
    radial(pm, circle(x, y, r), (x, y), r, &[(0.0, c), (1.0, c.a(0.0))]);
}

#[derive(Clone, Copy)]
pub enum Face {
    Bold,
    Heavy,
    Script,
    Serif,
}

pub struct Fonts(Vec<Rc<Font>>);

impl Fonts {
    /// Для каждого начертания пробует файлы по порядку. None, если не нашлось ни одного жирного.
    pub fn load(dir: &str, candidates: [&[&str]; 4]) -> Option<Fonts> {
        let settings = FontSettings { scale: 96.0, ..FontSettings::default() };
        let mut faces: Vec<Rc<Font>> = Vec::new();
        for list in candidates {
            let found = list.iter().find_map(|name| {
                let bytes = std::fs::read(format!("{dir}{name}")).ok()?;
                Font::from_bytes(bytes, settings).ok().map(Rc::new)
            });
            let face = found.or_else(|| faces.first().cloned())?;
            faces.push(face);
        }
        Some(Fonts(faces))
    }

    fn pick(&self, face: Face, c: char) -> &Font {
        let f = &self.0[face as usize];
        if c != ' ' && f.lookup_glyph_index(c) == 0 {
            &self.0[0]
        } else {
            f
        }
    }

    /// Цифры все одной ширины, чтобы секунды не дёргали строку.
    fn advance(&self, face: Face, c: char, px: f32) -> f32 {
        let f = self.pick(face, c);
        if c.is_ascii_digit() {
            ('0'..='9').map(|d| f.metrics(d, px).advance_width).fold(0.0, f32::max)
        } else {
            f.metrics(c, px).advance_width
        }
    }

    fn glyphs(&self, face: Face, s: &str, x: f32, base: f32, px: f32, mut put: impl FnMut(i32, i32, u8)) {
        let mut pen = x;
        for c in s.chars() {
            let adv = self.advance(face, c, px);
            let (m, bitmap) = self.pick(face, c).rasterize(c, px);
            let gx = (pen + (adv - m.advance_width) * 0.5).round() as i32 + m.xmin;
            let gy = base.round() as i32 - m.ymin - m.height as i32;
            for (i, &v) in bitmap.iter().enumerate() {
                if v > 0 {
                    put(gx + (i % m.width) as i32, gy + (i / m.width) as i32, v);
                }
            }
            pen += adv;
        }
    }

    pub fn width(&self, face: Face, s: &str, px: f32) -> f32 {
        s.chars().map(|c| self.advance(face, c, px)).sum()
    }

    /// Текст по центру `cx` с базовой линией `base`.
    pub fn text(&self, pm: &mut Pixmap, face: Face, s: &str, cx: f32, base: f32, px: f32, c: C) {
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let x = cx - self.width(face, s, px) / 2.0;
        let data = pm.data_mut();
        self.glyphs(face, s, x, base, px, |gx, gy, cov| {
            if gx >= 0 && gy >= 0 && gx < w && gy < h {
                blend(&mut data[((gy * w + gx) * 4) as usize..][..4], c, cov);
            }
        });
    }

    /// То же, но с мягким ореолом цвета `halo` вокруг букв.
    pub fn text_glow(&self, pm: &mut Pixmap, face: Face, s: &str, cx: f32, base: f32, px: f32, c: C, halo: C, blur: usize) {
        let blur = blur.max(1);
        let tw = self.width(face, s, px);
        let pad = blur as i32 * 3 + (px * 0.6) as i32;
        let mw = tw.ceil() as i32 + pad * 2;
        let mh = (px * 1.6).ceil() as i32 + pad * 2;
        let ox = (cx - tw / 2.0).floor() as i32 - pad;
        let oy = (base - px * 1.1).floor() as i32 - pad;
        let mut mask = vec![0u8; (mw * mh) as usize];
        self.glyphs(face, s, cx - tw / 2.0 - ox as f32, base - oy as f32, px, |gx, gy, cov| {
            if gx >= 0 && gy >= 0 && gx < mw && gy < mh {
                let m = &mut mask[(gy * mw + gx) as usize];
                *m = (*m).max(cov);
            }
        });
        for _ in 0..3 {
            box_blur(&mut mask, mw as usize, mh as usize, blur);
        }
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let data = pm.data_mut();
        for (i, &v) in mask.iter().enumerate() {
            let (x, y) = (ox + i as i32 % mw, oy + i as i32 / mw);
            if v > 0 && x >= 0 && y >= 0 && x < w && y < h {
                let boosted = (v as u32 * 5 / 2).min(255) as u8;
                blend(&mut data[((y * w + x) * 4) as usize..][..4], halo, boosted);
            }
        }
        self.text(pm, face, s, cx, base, px, c);
    }
}

/// Наложение цвета на пиксель в формате premultiplied RGBA.
fn blend(d: &mut [u8], c: C, coverage: u8) {
    let a = c.3 as u32 * coverage as u32 / 255;
    let inv = 255 - a;
    for (dst, src) in d.iter_mut().zip([c.0, c.1, c.2]) {
        *dst = ((src as u32 * a + *dst as u32 * inv) / 255) as u8;
    }
    d[3] = (a + d[3] as u32 * inv / 255) as u8;
}

fn box_blur(m: &mut [u8], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; m.len()];
    blur_pass(m, &mut tmp, w, h, 1, w, r);
    blur_pass(&tmp, m, h, w, w, 1, r);
}

fn blur_pass(src: &[u8], dst: &mut [u8], len: usize, lines: usize, step: usize, stride: usize, r: usize) {
    let window = (2 * r + 1) as u32;
    for line in 0..lines {
        let at = |i: usize| line * stride + i * step;
        let mut sum: u32 = (0..=r.min(len - 1)).map(|i| src[at(i)] as u32).sum();
        for i in 0..len {
            dst[at(i)] = (sum / window) as u8;
            if i + r + 1 < len {
                sum += src[at(i + r + 1)] as u32;
            }
            if i >= r {
                sum -= src[at(i - r)] as u32;
            }
        }
    }
}
