//! Terminal colours to real ones.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use std::sync::RwLock;
use std::sync::atomic::{AtomicU8, Ordering};

pub type Rgb8 = [u8; 3];

/// The colours programs get when they ask for no particular ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub foreground: Rgb8,
    pub background: Rgb8,
    pub selection: Rgb8,
    /// Black, red, green, yellow, blue, magenta, cyan and white, then their bright forms.
    pub base: [Rgb8; 16],
}

pub const PLAIN: Palette = Palette {
    foreground: [214, 218, 234],
    background: [8, 9, 15],
    selection: [44, 58, 104],
    base: [
        [28, 31, 46],
        [255, 100, 115],
        [95, 220, 148],
        [255, 191, 77],
        [90, 155, 255],
        [174, 125, 255],
        [92, 214, 232],
        [196, 201, 220],
        [98, 105, 135],
        [255, 138, 150],
        [135, 236, 176],
        [255, 210, 125],
        [133, 183, 255],
        [200, 165, 255],
        [140, 230, 243],
        [238, 240, 250],
    ],
};

static NOW: RwLock<Palette> = RwLock::new(PLAIN);

/// How much of coloured cells and of letters shows, to 255.
static CLEAR: [AtomicU8; 2] = [const { AtomicU8::new(255) }; 2];

/// From 0 to 1.
pub fn set_clear(shapes: f32, text: f32) {
    for (now, new) in CLEAR.iter().zip([shapes, text]) {
        now.store((new.clamp(0.0, 1.0) * 255.0).round() as u8, Ordering::Relaxed);
    }
}

pub fn clear() -> [u8; 2] {
    CLEAR.each_ref().map(|c| c.load(Ordering::Relaxed))
}

pub fn now() -> Palette {
    *NOW.read().unwrap_or_else(|e| e.into_inner())
}

/// For every terminal, from its next frame on.
pub fn set(palette: Palette) {
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = palette;
}

impl Palette {
    /// The colour for a palette number. 256 and up are the named extras.
    pub fn numbered(&self, i: usize) -> Rgb8 {
        const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        match i {
            0..16 => self.base[i],
            16..232 => {
                let n = i - 16;
                [STEPS[n / 36], STEPS[n / 6 % 6], STEPS[n % 6]]
            }
            232..256 => [(8 + 10 * (i - 232)) as u8; 3],
            _ if i == NamedColor::Background as usize => self.background,
            _ if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&i) => {
                self.dim(self.base[i - NamedColor::DimBlack as usize])
            }
            _ if i == NamedColor::DimForeground as usize => self.dim(self.foreground),
            _ => self.foreground,
        }
    }

    /// Programs may replace palette entries; `changed` holds those.
    pub fn resolve(&self, color: Color, changed: &Colors) -> Rgb8 {
        let i = match color {
            Color::Spec(Rgb { r, g, b }) => return [r, g, b],
            Color::Named(name) => name as usize,
            Color::Indexed(i) => i as usize,
        };
        changed[i].map_or_else(|| self.numbered(i), |c| [c.r, c.g, c.b])
    }

    pub fn dim(&self, c: Rgb8) -> Rgb8 {
        std::array::from_fn(|i| ((c[i] as u16 * 6 + self.background[i] as u16 * 4) / 10) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_cube_and_greys() {
        assert_eq!(PLAIN.numbered(16), [0, 0, 0]);
        assert_eq!(PLAIN.numbered(196), [255, 0, 0]);
        assert_eq!(PLAIN.numbered(231), [255, 255, 255]);
        assert_eq!(PLAIN.numbered(232), [8, 8, 8]);
        assert_eq!(PLAIN.numbered(255), [238, 238, 238]);
    }
}
