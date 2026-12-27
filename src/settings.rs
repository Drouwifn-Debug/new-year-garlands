//! Настройки: %APPDATA%\NewYearGarlands\settings.txt
use crate::garland::{Blink, Palette, Style};
use crate::timer::Design;
use std::path::PathBuf;

pub const DESIGNS: [Design; 3] = [Design::Baubles, Design::Chimes, Design::Frost];
pub const STYLES: [Style; 2] = [Style::Lamps, Style::Pine];
pub const PALETTES: [Palette; 3] = [Palette::Colorful, Palette::Warm, Palette::Ice];
pub const BLINKS: [Blink; 3] = [Blink::Twinkle, Blink::Chase, Blink::Wave];
pub const SIZES: [f32; 3] = [0.75, 1.0, 1.35];

#[derive(Clone, Copy)]
pub struct Settings {
    pub design: Design,
    pub size: usize,
    /// Левый верхний угол таймера; None — место по умолчанию.
    pub pos: Option<(i32, i32)>,
    pub style: Style,
    pub palette: Palette,
    pub blink: Blink,
    pub sides: bool,
    pub garland: bool,
    pub timer: bool,
    pub hide_fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            design: Design::Baubles,
            size: 1,
            pos: None,
            style: Style::Lamps,
            palette: Palette::Colorful,
            blink: Blink::Twinkle,
            sides: false,
            garland: true,
            timer: true,
            hide_fullscreen: true,
        }
    }
}

fn path() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(base.join("NewYearGarlands").join("settings.txt"))
}

impl Settings {
    pub fn load() -> Settings {
        let text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        Settings::parse(&text)
    }

    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let (mut x, mut y) = (None, None);
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let Ok(n) = value.trim().parse::<i32>() else { continue };
            let i = n.max(0) as usize;
            match key {
                "design" => s.design = DESIGNS.get(i).copied().unwrap_or(s.design),
                "size" => s.size = i.min(SIZES.len() - 1),
                "style" => s.style = STYLES.get(i).copied().unwrap_or(s.style),
                "palette" => s.palette = PALETTES.get(i).copied().unwrap_or(s.palette),
                "blink" => s.blink = BLINKS.get(i).copied().unwrap_or(s.blink),
                "sides" => s.sides = n != 0,
                "garland" => s.garland = n != 0,
                "timer" => s.timer = n != 0,
                "hide_fullscreen" => s.hide_fullscreen = n != 0,
                "x" => x = Some(n),
                "y" => y = Some(n),
                _ => {}
            }
        }
        s.pos = x.zip(y);
        s
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut text = format!(
            "design={}\nsize={}\nstyle={}\npalette={}\nblink={}\n",
            self.design as i32, self.size, self.style as i32, self.palette as i32, self.blink as i32
        );
        text += &format!(
            "sides={}\ngarland={}\ntimer={}\nhide_fullscreen={}\n",
            self.sides as i32, self.garland as i32, self.timer as i32, self.hide_fullscreen as i32
        );
        if let Some((x, y)) = self.pos {
            text += &format!("x={x}\ny={y}\n");
        }
        let _ = std::fs::write(path, text);
    }
}
