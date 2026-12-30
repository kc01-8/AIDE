//! Lines and blocks drawn by us rather than by a font, so they join up between cells.

/// Coverage for each pixel of a cell, or `None` if a font should draw this character.
pub fn draw(c: char, w: usize, h: usize) -> Option<Vec<u8>> {
    let mut mask = vec![0u8; w * h];
    let mut fill = |x0: usize, y0: usize, x1: usize, y1: usize, a: u8| {
        for y in y0..y1.min(h) {
            mask[y * w + x0.min(w)..y * w + x1.min(w)].fill(a);
        }
    };
    let part = |n: usize, of: usize, whole: usize| (whole * n + of / 2) / of;
    match c {
        '▀' => fill(0, 0, w, part(1, 2, h), 255),
        '▁'..='█' => fill(0, h - part(c as usize - 0x2580, 8, h), w, h, 255),
        '▉'..='▏' => fill(0, 0, part(0x2590 - c as usize, 8, w).max(1), h, 255),
        '▐' => fill(part(1, 2, w), 0, w, h, 255),
        '░' => fill(0, 0, w, h, 64),
        '▒' => fill(0, 0, w, h, 128),
        '▓' => fill(0, 0, w, h, 192),
        '▔' => fill(0, 0, w, part(1, 8, h).max(1), 255),
        '▕' => fill(w - part(1, 8, w).max(1), 0, w, h, 255),
        '▖'..='▟' => {
            // Top left, top right, bottom left, bottom right.
            const PARTS: [u8; 10] = [
                0b0010, 0b0001, 0b1000, 0b1011, 0b1001, 0b1110, 0b1101, 0b0100, 0b0110, 0b0111,
            ];
            let parts = PARTS[c as usize - 0x2596];
            let (mx, my) = (part(1, 2, w), part(1, 2, h));
            for (bit, x0, y0, x1, y1) in
                [(8, 0, 0, mx, my), (4, mx, 0, w, my), (2, 0, my, mx, h), (1, mx, my, w, h)]
            {
                if parts & bit != 0 {
                    fill(x0, y0, x1, y1, 255);
                }
            }
        }
        '\u{2800}'..='\u{28FF}' => {
            // Two columns of four dots. Fonts often draw the missing dots too, as faint rings.
            let dots = c as usize - 0x2800;
            let side = (w / 4).max(1);
            for (bit, (column, line)) in
                [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)].iter().enumerate()
            {
                if dots >> bit & 1 == 1 {
                    let x = (w * (2 * column + 1) / 4).saturating_sub(side / 2);
                    let y = (h * (2 * line + 1) / 8).saturating_sub(side / 2);
                    fill(x, y, x + side, y + side, 255);
                }
            }
        }
        '╭' | '╮' | '╰' | '╯' => {
            round(&mut mask, c, w, h);
        }
        _ => {
            let (arms, weight) = lines(c)?;
            let thin = thickness(w);
            let (cx, cy) = ((w - thin) / 2, (h - thin) / 2);
            // Offsets of each parallel line from the centre, and how thick it is.
            let (offsets, thick): (&[isize], usize) = match weight {
                1 => (&[0], thin),
                2 => (&[0], thin * 2),
                _ => (&[-1, 1], thin),
            };
            let reach = if weight == 3 { thin * 2 } else { 0 };
            for &o in offsets {
                let shift = |v: usize| v.saturating_add_signed(o * thin as isize);
                let (x, y) = (shift(cx), shift(cy));
                if arms & 8 != 0 {
                    fill(x, 0, x + thick, cy + reach.max(thick), 255);
                }
                if arms & 2 != 0 {
                    fill(x, cy.saturating_sub(reach / 2), x + thick, h, 255);
                }
                if arms & 1 != 0 {
                    fill(0, y, cx + reach.max(thick), y + thick, 255);
                }
                if arms & 4 != 0 {
                    fill(cx.saturating_sub(reach / 2), y, w, y + thick, 255);
                }
            }
        }
    }
    Some(mask)
}

pub fn thickness(w: usize) -> usize {
    (w / 8).max(1)
}

/// Which arms a character has, as bits for up, right, down and left, and 1 light, 2 heavy, 3 double.
fn lines(c: char) -> Option<(u8, u8)> {
    const ARMS: [u8; 11] = [
        0b0101, 0b1010, 0b0110, 0b0011, 0b1100, 0b1001, 0b1110, 0b1011, 0b0111, 0b1101, 0b1111,
    ];
    let find = |set: &str| set.chars().position(|x| x == c);
    for (set, weight) in [("─│┌┐└┘├┤┬┴┼", 1), ("━┃┏┓┗┛┣┫┳┻╋", 2), ("═║╔╗╚╝╠╣╦╩╬", 3)] {
        if let Some(i) = find(set) {
            return Some((ARMS[i], weight));
        }
    }
    find("╴╵╶╷").or_else(|| find("╸╹╺╻").map(|i| i + 4)).map(|i| {
        ([0b0001, 0b1000, 0b0100, 0b0010][i % 4], 1 + (i / 4) as u8)
    })
}

/// A quarter circle joining two straight ends.
fn round(mask: &mut [u8], c: char, w: usize, h: usize) {
    let thin = thickness(w);
    let half = thin as f32 / 2.0;
    let (cx, cy) = (((w - thin) / 2) as f32 + half, ((h - thin) / 2) as f32 + half);
    // Worked out for ╭, whose arms go right and down, and mirrored for the others.
    let (left, up) = (matches!(c, '╮' | '╯'), matches!(c, '╰' | '╯'));
    let (rx, ry) = (if left { cx } else { w as f32 - cx }, if up { cy } else { h as f32 - cy });
    let r = rx.min(ry);
    for y in 0..h {
        for x in 0..w {
            let dx = (x as f32 + 0.5 - cx) * if left { -1.0 } else { 1.0 };
            let dy = (y as f32 + 0.5 - cy) * if up { -1.0 } else { 1.0 };
            let from_line = if dx < r && dy < r {
                ((r - dx).hypot(r - dy) - r).abs()
            } else if dy >= r {
                dx.abs()
            } else {
                dy.abs()
            };
            mask[y * w + x] = ((half + 0.5 - from_line).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_reach_the_edges_they_join() {
        let (w, h) = (8, 17);
        let at = |m: &[u8], x: usize, y: usize| m[y * w + x] > 200;
        let edge = |m: &[u8]| {
            (
                (0..w).any(|x| at(m, x, 0)),
                (0..h).any(|y| at(m, w - 1, y)),
                (0..w).any(|x| at(m, x, h - 1)),
                (0..h).any(|y| at(m, 0, y)),
            )
        };
        assert_eq!(edge(&draw('─', w, h).unwrap()), (false, true, false, true));
        assert_eq!(edge(&draw('╭', w, h).unwrap()), (false, true, true, false));
        assert_eq!(edge(&draw('╯', w, h).unwrap()), (true, false, false, true));
        assert_eq!(edge(&draw('╬', w, h).unwrap()), (true, true, true, true));
        assert_eq!(edge(&draw('┗', w, h).unwrap()), (true, true, false, false));
    }

    #[test]
    fn halves_of_a_block_meet() {
        let (top, bottom) = (draw('▀', 8, 17).unwrap(), draw('▄', 8, 17).unwrap());
        // An odd height cannot split evenly; the halves may share a row but never leave a gap.
        assert!(top.iter().zip(&bottom).all(|(a, b)| a | b == 255));
        assert!(draw('█', 8, 17).unwrap().iter().all(|&a| a == 255));
        assert!(draw('A', 8, 17).is_none());
    }
}
