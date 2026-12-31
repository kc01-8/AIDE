//! Draws each row of the screen as one picture and reuses it while the row looks the same.
//! Rows are found by what they contain, not where they are, so scrolling reuses them too.

use crate::boxes;
use crate::colors::{self, Rgb8};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape;
use iced::advanced::graphics::text::{cosmic_text, font_system};
use iced::advanced::image::Handle;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// One cell, reduced to what changes how it looks.
#[derive(Clone, Hash, PartialEq, Debug)]
pub struct Look {
    pub c: char,
    pub fg: Rgb8,
    pub bg: Option<Rgb8>,
    /// Colour of the underline, if any, and whether it is struck through.
    pub under: Option<Rgb8>,
    pub flags: Flags,
    pub cursor: Option<CursorShape>,
    pub marks: Vec<char>,
}

#[derive(Clone)]
pub struct Piece {
    pub handle: Handle,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// A drawn character: coverage, or full colour for emoji.
struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    colored: bool,
    data: Vec<u8>,
}

/// Fonts with signs in one colour, for those that are emoji too.
const SIGNS: [&str; 6] = ["DejaVu Sans Mono", "DejaVu Sans", "Noto Sans Symbols 2", "Noto Sans Symbols", "FreeMono", "Symbola"];

pub struct Painter {
    font: Option<String>,
    size: f32,
    pub cell: (usize, usize),
    glyphs: HashMap<(char, bool, bool, bool), Vec<Glyph>>,
    rows: HashMap<u64, (Piece, u64)>,
    swash: cosmic_text::SwashCache,
    blank: Handle,
    scratch: Vec<[u8; 4]>,
    clock: u64,
    /// Rows drawn from scratch, for the measurements.
    pub drawn: usize,
}

impl Painter {
    /// `size` is in real pixels.
    pub fn new(font: Option<String>, size: f32) -> Self {
        let h = (size * 1.3).round() as usize;
        let mut painter = Self {
            font,
            size,
            cell: (1, h),
            glyphs: HashMap::new(),
            rows: HashMap::new(),
            swash: cosmic_text::SwashCache::new(),
            blank: Handle::from_rgba(1, 1, vec![0; 4]),
            scratch: Vec::new(),
            clock: 0,
            drawn: 0,
        };
        let width = painter.shape("MMMMMMMMMM", None, false, false, |buffer, _, _| {
            buffer.layout_runs().next().map_or(size * 6.0, |run| run.line_w)
        });
        painter.cell.0 = (width / 10.0).round().max(1.0) as usize;
        painter
    }

    fn shape<T>(
        &mut self,
        text: &str,
        family: Option<&str>,
        bold: bool,
        italic: bool,
        read: impl FnOnce(
            &cosmic_text::Buffer,
            &mut cosmic_text::FontSystem,
            &mut cosmic_text::SwashCache,
        ) -> T,
    ) -> T {
        use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping, Style, Weight};
        let mut fonts = font_system().write().expect("font system");
        let fonts = fonts.raw();
        let mut attrs =
            Attrs::new().family(family.or(self.font.as_deref()).map_or(Family::Monospace, Family::Name));
        if bold {
            attrs = attrs.weight(Weight::BOLD);
        }
        if italic {
            attrs = attrs.style(Style::Italic);
        }
        let mut buffer = Buffer::new(fonts, Metrics::new(self.size, self.cell.1 as f32));
        buffer.set_size(None, None);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(fonts, false);
        read(&buffer, fonts, &mut self.swash)
    }

    /// `wide` is whether it has two cells.
    fn glyph(&mut self, c: char, bold: bool, italic: bool, wide: bool) -> &[Glyph] {
        let key = (c, bold, italic, wide);
        if !self.glyphs.contains_key(&key) {
            let (w, h) = self.cell;
            let drawn = if let Some(data) = boxes::draw(c, w, h) {
                vec![Glyph { x: 0, y: 0, w, colored: false, data }]
            } else {
                let mut drawn = self.letter(c, None, bold, italic);
                // Emoji have two cells. In one, this is a sign that only the emoji font was asked for, such as
                // the star that Claude Code turns while it works.
                if !wide && drawn.iter().any(|g| g.colored) {
                    let plain = SIGNS.iter().map(|font| self.letter(c, Some(font), bold, italic));
                    drawn = plain.into_iter().find(|d| !d.is_empty() && d.iter().all(|g| !g.colored)).unwrap_or(drawn);
                }
                drawn
            };
            self.glyphs.insert(key, drawn);
        }
        &self.glyphs[&key]
    }

    fn letter(&mut self, c: char, family: Option<&str>, bold: bool, italic: bool) -> Vec<Glyph> {
        self.shape(&c.to_string(), family, bold, italic, |buffer, fonts, swash| {
            let mut out = Vec::new();
            for run in buffer.layout_runs() {
                for g in run.glyphs {
                    let at = g.physical((0.0, 0.0), 1.0);
                    let Some(image) = swash.get_image_uncached(fonts, at.cache_key) else {
                        continue;
                    };
                    out.push(Glyph {
                        x: at.x + image.placement.left,
                        y: run.line_y.round() as i32 + at.y - image.placement.top,
                        w: image.placement.width as usize,
                        colored: image.content == cosmic_text::SwashContent::Color,
                        data: image.data,
                    });
                }
            }
            out
        })
    }

    pub fn next_frame(&mut self) {
        self.clock += 1;
        if self.rows.len() > 1000 {
            let oldest = self.clock.saturating_sub(20);
            self.rows.retain(|_, (_, used)| *used >= oldest);
        }
    }

    pub fn row(&mut self, looks: &[Look]) -> Piece {
        let mut hasher = DefaultHasher::new();
        looks.hash(&mut hasher);
        // Some cursors are drawn in it.
        colors::now().foreground.hash(&mut hasher);
        colors::clear().hash(&mut hasher);
        let key = hasher.finish();
        if let Some((piece, used)) = self.rows.get_mut(&key) {
            *used = self.clock;
            return piece.clone();
        }
        self.drawn += 1;
        let piece = self.draw(looks);
        self.rows.insert(key, (piece.clone(), self.clock));
        piece
    }

    fn draw(&mut self, looks: &[Look]) -> Piece {
        let (w, h) = self.cell;
        let width = w * looks.len();
        let mut pixels = std::mem::take(&mut self.scratch);
        pixels.clear();
        pixels.resize(width * h, [0; 4]);
        let clear = colors::clear();
        let mut row = Row { pixels, width, h, alpha: clear[0], text: clear[1] };
        // All backgrounds first: a letter may lean over into the next cell.
        let mut start = 0;
        for same in looks.chunk_by(|a, b| a.bg == b.bg) {
            if let Some(bg) = same[0].bg {
                row.fill(start * w, 0, same.len() * w, h, bg);
            }
            start += same.len();
        }
        // Lines and cursors go with the letters.
        row.alpha = clear[1];
        for (i, look) in looks.iter().enumerate() {
            let left = i * w;
            let (bold, italic) =
                (look.flags.contains(Flags::BOLD), look.flags.contains(Flags::ITALIC));
            for &c in std::iter::once(&look.c).chain(&look.marks) {
                if c != ' ' && !look.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    for glyph in self.glyph(c, bold, italic, look.flags.contains(Flags::WIDE_CHAR)) {
                        row.stamp(glyph, left as i32, look.fg);
                    }
                }
            }
            let thin = boxes::thickness(w);
            if let Some(color) = look.under {
                let y = h - thin * 2;
                row.fill(left, y, w, thin, color);
                if look.flags.contains(Flags::DOUBLE_UNDERLINE) {
                    row.fill(left, y - thin * 2, w, thin, color);
                }
            }
            if look.flags.contains(Flags::STRIKEOUT) {
                row.fill(left, h / 2, w, thin, look.fg);
            }
            match look.cursor {
                Some(CursorShape::Beam) => row.fill(left, 0, thin * 2, h, colors::now().foreground),
                Some(CursorShape::Underline) => {
                    row.fill(left, h - thin * 2, w, thin * 2, colors::now().foreground)
                }
                Some(CursorShape::HollowBlock) => {
                    let c = colors::now().foreground;
                    row.fill(left, 0, w, thin, c);
                    row.fill(left, h - thin, w, thin, c);
                    row.fill(left, 0, thin, h, c);
                    row.fill(left + w - thin, 0, thin, h, c);
                }
                // A solid block is drawn by swapping the cell's colours.
                _ => {}
            }
        }
        let piece = row.trimmed();
        self.scratch = row.pixels;
        piece.unwrap_or_else(|| Piece {
            handle: self.blank.clone(),
            x: 0,
            y: 0,
            w: 1,
            h: 1,
        })
    }
}

struct Row {
    pixels: Vec<[u8; 4]>,
    width: usize,
    h: usize,
    /// Of what `fill` makes, and of letters.
    alpha: u8,
    text: u8,
}

impl Row {
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, [r, g, b]: Rgb8) {
        for y in y..(y + h).min(self.h) {
            self.pixels[y * self.width + x..][..w].fill([r, g, b, self.alpha]);
        }
    }

    fn stamp(&mut self, glyph: &Glyph, left: i32, fg: Rgb8) {
        let depth = if glyph.colored { 4 } else { 1 };
        // The part of the letter that falls inside the row.
        let x = left + glyph.x;
        let from = (-x).max(0) as usize;
        let to = (self.width as i32 - x).clamp(0, glyph.w as i32) as usize;
        if from >= to {
            return;
        }
        let first = (x + from as i32) as usize;
        let text = u16::from(self.text);
        let faint = |a: u8| (u16::from(a) * text / 255) as u8;
        for (y, line) in glyph.data.chunks_exact(glyph.w * depth).enumerate() {
            let y = glyph.y + y as i32;
            if y < 0 || y >= self.h as i32 {
                continue;
            }
            let target = &mut self.pixels[y as usize * self.width + first..][..to - from];
            if glyph.colored {
                let source = &line.as_chunks::<4>().0[from..to];
                for (at, &[r, g, b, a]) in target.iter_mut().zip(source) {
                    mix(at, [r, g, b], faint(a));
                }
            } else {
                for (at, &a) in target.iter_mut().zip(&line[from..to]) {
                    mix(at, fg, faint(a));
                }
            }
        }
    }

    /// Without its empty edges, since blank pixels cost as much to place as others.
    fn trimmed(&self) -> Option<Piece> {
        let lines = self.pixels.chunks_exact(self.width);
        let used = |p: &[u8; 4]| p[3] > 0;
        let (mut x0, mut x1, mut y0, mut y1) = (self.width, 0, self.h, 0);
        for (y, line) in lines.clone().enumerate() {
            if let Some(first) = line.iter().position(used) {
                let last = line.iter().rposition(used).unwrap_or(first);
                (x0, x1) = (x0.min(first), x1.max(last + 1));
                (y0, y1) = (y0.min(y), y + 1);
            }
        }
        if x0 >= x1 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut bytes = Vec::with_capacity(w * h * 4);
        for line in lines.skip(y0).take(h) {
            bytes.extend_from_slice(line[x0..x1].as_flattened());
        }
        Some(Piece { handle: Handle::from_rgba(w as u32, h as u32, bytes), x: x0, y: y0, w, h })
    }
}

fn mix(at: &mut [u8; 4], color: Rgb8, a: u8) {
    match (a, at[3]) {
        (0, _) => {}
        (255, _) | (_, 0) => *at = [color[0], color[1], color[2], a],
        // Over a solid background this is ordinary mixing; over another letter's soft edge it is
        // close enough.
        _ => {
            for i in 0..3 {
                let v = color[i] as u32 * a as u32 + at[i] as u32 * (255 - a as u32) + 128;
                at[i] = ((v + (v >> 8)) >> 8) as u8;
            }
            at[3] = at[3].max(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(c: char) -> Look {
        Look {
            c,
            fg: [255; 3],
            bg: None,
            under: None,
            flags: Flags::empty(),
            cursor: None,
            marks: Vec::new(),
        }
    }

    #[test]
    fn rows_are_reused_wherever_they_are() {
        let mut p = Painter::new(None, 13.0);
        let (a, b) = ([look('█'), look(' ')], [look(' '), look('█')]);
        let first = p.row(&a);
        p.row(&b);
        assert_eq!(p.row(&a).handle, first.handle);
        assert_eq!(p.drawn, 2);
    }

    #[test]
    fn rows_are_trimmed_to_what_they_show() {
        let mut p = Painter::new(None, 13.0);
        let (w, h) = p.cell;
        let row = p.row(&[look(' '), look('█'), look(' ')]);
        assert_eq!((row.x, row.y, row.w, row.h), (w, 0, w, h));
        assert_eq!(p.row(&[look(' ')]).w, 1);
    }

    #[test]
    fn mixing() {
        let mut p = [10, 10, 10, 255];
        mix(&mut p, [250, 250, 250], 0);
        assert_eq!(p, [10, 10, 10, 255]);
        mix(&mut p, [250, 250, 250], 128);
        assert!((129..=131).contains(&p[0]) && p[3] == 255);
    }
}
