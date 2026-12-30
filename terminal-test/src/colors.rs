//! Terminal colours to real ones.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

pub type Rgb8 = [u8; 3];

pub const FOREGROUND: Rgb8 = [214, 218, 234];
pub const BACKGROUND: Rgb8 = [8, 9, 15];
pub const SELECTION: Rgb8 = [44, 58, 104];

const BASE: [Rgb8; 16] = [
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
];

/// The colour for a palette number. 256 and up are the named extras.
pub fn numbered(i: usize) -> Rgb8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match i {
        0..16 => BASE[i],
        16..232 => {
            let n = i - 16;
            [STEPS[n / 36], STEPS[n / 6 % 6], STEPS[n % 6]]
        }
        232..256 => [(8 + 10 * (i - 232)) as u8; 3],
        _ if i == NamedColor::Background as usize => BACKGROUND,
        _ if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&i) => {
            dim(BASE[i - NamedColor::DimBlack as usize])
        }
        _ if i == NamedColor::DimForeground as usize => dim(FOREGROUND),
        _ => FOREGROUND,
    }
}

/// Programs may replace palette entries; `changed` holds those.
pub fn resolve(color: Color, changed: &Colors) -> Rgb8 {
    let i = match color {
        Color::Spec(Rgb { r, g, b }) => return [r, g, b],
        Color::Named(name) => name as usize,
        Color::Indexed(i) => i as usize,
    };
    changed[i].map_or_else(|| numbered(i), |c| [c.r, c.g, c.b])
}

pub fn dim(c: Rgb8) -> Rgb8 {
    std::array::from_fn(|i| ((c[i] as u16 * 6 + BACKGROUND[i] as u16 * 4) / 10) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_cube_and_greys() {
        assert_eq!(numbered(16), [0, 0, 0]);
        assert_eq!(numbered(196), [255, 0, 0]);
        assert_eq!(numbered(231), [255, 255, 255]);
        assert_eq!(numbered(232), [8, 8, 8]);
        assert_eq!(numbered(255), [238, 238, 238]);
    }
}
