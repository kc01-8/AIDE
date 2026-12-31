//! Drawing the timeline: its shapes on a canvas, and its texts as small finished pictures.

use super::history::History;
use super::scene::{Area, Cmd, Rgb, Shape, shapes};
use crate::agent::State;
use crate::style;
use iced::advanced::graphics::text::{cosmic_text, font_system};
use iced::advanced::image::Handle;
use iced::widget::canvas;
use std::collections::HashMap;
use tiny_skia as sk;

#[derive(Clone)]
pub struct Piece {
    pub handle: Handle,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

/// The used part of one area of a picture, or nothing if it is blank.
fn trimmed(map: sk::PixmapRef<'_>, left: usize, top: usize, w: usize, h: usize) -> Option<Piece> {
    let (stride, pixels) = (map.width() as usize, map.pixels());
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    for y in 0..h {
        let row = &pixels[(top + y) * stride + left..][..w];
        if let Some(first) = row.iter().position(|p| p.alpha() > 0) {
            let last = row.iter().rposition(|p| p.alpha() > 0).unwrap_or(first);
            (x0, x1) = (x0.min(first), x1.max(last + 1));
            (y0, y1) = (y0.min(y), y + 1);
        }
    }
    if x0 >= x1 {
        return None;
    }
    let mut bytes = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for y in y0..y1 {
        for p in &pixels[(top + y) * stride + left + x0..][..x1 - x0] {
            let c = p.demultiply();
            bytes.extend([c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    let (w, h) = (x1 - x0, y1 - y0);
    Some(Piece {
        handle: Handle::from_rgba(w as u32, h as u32, bytes),
        x: (left + x0) as i64,
        y: (top + y0) as i64,
        w: w as i64,
        h: h as i64,
    })
}

/// Short texts, each drawn once as a whole picture. Iced keeps finished letters but still places
/// them one by one, which costs about ten times as much for a line of text.
#[derive(Default)]
pub struct Words {
    ready: HashMap<(String, u8, Rgb), (Option<Piece>, u64)>,
    swash: Option<cosmic_text::SwashCache>,
    clock: u64,
    /// How many new texts this frame may still draw.
    budget: usize,
    /// Some text was left out for now, so another frame is needed.
    pub pending: bool,
}

impl Words {
    const KEEP: usize = 2000;

    /// Call once a frame, before any `get`. While moving, new texts are spread over a few frames.
    pub fn next_frame(&mut self, moving: bool) {
        self.clock += 1;
        self.budget = if moving { 2 } else { usize::MAX };
        self.pending = false;
        if self.ready.len() > Self::KEEP {
            let oldest = self.clock.saturating_sub(30);
            self.ready.retain(|_, (_, used)| *used >= oldest);
        }
    }

    /// `size` is in real pixels. The piece's position is relative to the text's top left.
    pub fn get(&mut self, words: &str, size: f32, color: Rgb, alpha: f32) -> Option<Piece> {
        let alpha = alpha * style::clear()[1];
        let key = (words.to_owned(), (alpha * 100.0) as u8, color);
        if !self.ready.contains_key(&key) {
            if self.budget == 0 {
                self.pending = true;
                return None;
            }
            self.budget -= 1;
            let piece = self.draw(words, size, color, alpha);
            self.ready.insert(key.clone(), (piece, 0));
        }
        let (piece, used) = self.ready.get_mut(&key)?;
        *used = self.clock;
        piece.clone()
    }

    fn draw(&mut self, words: &str, size: f32, [r, g, b]: Rgb, alpha: f32) -> Option<Piece> {
        use cosmic_text::{Attrs, Buffer, Color, Family, Metrics, Shaping};
        let mut fonts = font_system().write().ok()?;
        let fonts = fonts.raw();
        let mut buffer = Buffer::new(fonts, Metrics::new(size, size * 1.4));
        let attrs = Attrs::new().family(Family::SansSerif);
        buffer.set_size(None, None);
        buffer.set_text(words, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(fonts, false);
        let w = buffer.layout_runs().map(|run| run.line_w).fold(0.0, f32::max).ceil() as u32 + 4;
        let h = (size * 1.4).ceil() as u32 + 2;
        let mut map = sk::Pixmap::new(w, h)?;
        let swash = self.swash.get_or_insert_with(cosmic_text::SwashCache::new);
        let ink = Color::rgba(r, g, b, 255);
        let pixels = map.pixels_mut();
        buffer.draw(fonts, swash, ink, |x, y, pw, ph, c| {
            let a = (c.a() as f32 * alpha) as u8;
            if a == 0 || pw != 1 || ph != 1 || x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                return;
            }
            let at = &mut pixels[(y as u32 * w + x as u32) as usize];
            if a > at.alpha() {
                *at = sk::ColorU8::from_rgba(c.r(), c.g(), c.b(), a).premultiply();
            }
        });
        trimmed(map.as_ref(), 0, 0, w as usize, h as usize)
    }
}

/// A faint tint of the outline colour, over the panel colour.
fn inside(c: Rgb) -> Rgb {
    let now = style::now();
    style::mix(style::mix(now.ground, now.ink, 0.03), c, 0.22)
}

pub fn on_canvas(frame: &mut canvas::Frame, h: &History, states: [State; 4], view: Area, new: &[(usize, f32)]) {
    let clear = style::clear()[0];
    let dpi = view.dpi as f32;
    frame.scale(1.0 / dpi);
    let color = |[r, g, b]: Rgb, a: f32| iced::Color::from_rgba8(r, g, b, a * clear);
    for shape in shapes(h, states, view, new) {
        match shape {
            Shape::Level { x0, x1, y, width, color: c, alpha } => {
                let size = iced::Size::new((x1 - x0).max(0.0), width);
                frame.fill_rectangle([x0, y - width / 2.0].into(), size, color(c, alpha));
            }
            Shape::Path { cmds, width, color: c, alpha } => {
                let path = canvas::Path::new(|p| {
                    for cmd in &cmds {
                        match *cmd {
                            Cmd::Move(x, y) => p.move_to([x, y].into()),
                            Cmd::Curve([a, b, c, d, e, f]) => {
                                p.bezier_curve_to([a, b].into(), [c, d].into(), [e, f].into())
                            }
                        }
                    }
                });
                let stroke = canvas::Stroke::default().with_width(width);
                frame.stroke(&path, stroke.with_color(color(c, alpha)));
            }
            Shape::Halo { x, y, r, color: c, alpha } => {
                frame.fill(&canvas::Path::circle([x, y].into(), r), color(c, alpha));
            }
            Shape::Dot { x, y, r, color: c, alpha, solid } => {
                let path = canvas::Path::circle([x, y].into(), r);
                frame.fill(&path, color(if solid { c } else { inside(c) }, alpha));
                let stroke = canvas::Stroke::default().with_width(1.5 * dpi);
                frame.stroke(&path, stroke.with_color(color(c, alpha)));
            }
        }
    }
}
