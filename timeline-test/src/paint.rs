//! The two ways of drawing the timeline that this test compares.

use crate::history::History;
use crate::scene::{Area, Cmd, Rgb, Shape, shapes};
use iced::advanced::graphics::text::{cosmic_text, font_system};
use iced::advanced::image::Handle;
use iced::widget::canvas;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tiny_skia as sk;

pub const PANEL: Rgb = [13, 15, 24];

/// Tile size in real pixels.
pub const TILE: i64 = 256;
/// Finished tiles are cut into cells this size, and each cell is trimmed to what it contains.
/// Placing a pixel costs the same whether or not it is blank, and most of a timeline is blank.
const CELL: usize = 64;

type Key = (u64, i64, i64);

/// Finished pieces of the timeline, reused while panning.
#[derive(Default)]
pub struct Tiles {
    ready: HashMap<Key, (Vec<Piece>, u64)>,
    clock: u64,
    /// Time spent waiting for helper threads, which the drawing thread's CPU clock does not see.
    pub waited: Duration,
}

/// An image and where its corner goes.
#[derive(Clone)]
pub struct Piece {
    pub handle: Handle,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Tiles {
    const KEEP: usize = 160;

    /// Everything needed to show `view`, plus at most one tile ahead of the movement.
    pub fn show(&mut self, h: &History, view: Area, ahead: i64, workers: usize) -> Vec<Piece> {
        self.clock += 1;
        let (ox, oy) = (view.x.round() as i64, view.y.round() as i64);
        let columns = ox.div_euclid(TILE)..=(ox + view.w as i64 - 1).div_euclid(TILE);
        let rows = oy.div_euclid(TILE)..=(oy + view.h as i64 - 1).div_euclid(TILE);
        let key = |x, y| (view.scale.to_bits(), x, y);

        let mut missing = Vec::new();
        for x in columns.clone() {
            for y in rows.clone() {
                if !self.ready.contains_key(&key(x, y)) {
                    missing.push((x, y));
                }
            }
        }
        if missing.is_empty() && ahead != 0 {
            let x = if ahead > 0 { columns.end() + 1 } else { columns.start() - 1 };
            let next = rows.clone().find(|&y| !self.ready.contains_key(&key(x, y)));
            missing.extend(next.map(|y| (x, y)));
        }

        let draw = |part: &[(i64, i64)]| {
            let mut stamps = Stamps::default();
            let one = |&(x, y): &(i64, i64)| (key(x, y), (tile(h, view, x, y, &mut stamps), 0));
            part.iter().map(one).collect::<Vec<_>>()
        };
        if missing.len() < 4 || workers < 2 {
            self.ready.extend(draw(&missing));
        } else {
            // This thread takes a share too, so one fewer has to be started.
            let (mine, others) = missing.split_at(missing.len().div_ceil(workers));
            std::thread::scope(|s| {
                let jobs: Vec<_> =
                    others.chunks(mine.len()).map(|part| s.spawn(move || draw(part))).collect();
                self.ready.extend(draw(mine));
                let start = Instant::now();
                for job in jobs {
                    self.ready.extend(job.join().expect("tile worker"));
                }
                self.waited += start.elapsed();
            });
        }

        let mut placed = Vec::new();
        for x in columns {
            for y in rows.clone() {
                let (pieces, used) = self.ready.get_mut(&key(x, y)).expect("drawn above");
                *used = self.clock;
                placed.extend(pieces.iter().map(|p| Piece {
                    x: p.x + x * TILE - ox,
                    y: p.y + y * TILE - oy,
                    ..p.clone()
                }));
            }
        }
        if self.ready.len() > Self::KEEP {
            let oldest = self.clock.saturating_sub(30);
            self.ready.retain(|_, (_, used)| *used >= oldest);
        }
        placed
    }
}

/// Commit dots, drawn once per size, colour and quarter-pixel offset.
#[derive(Default)]
struct Stamps(HashMap<(u32, Rgb, u8), sk::Pixmap>);

impl Stamps {
    fn dot(&mut self, r: f32, color: Rgb, quarter: u8, line: f32) -> &sk::Pixmap {
        self.0.entry((r.to_bits(), color, quarter)).or_insert_with(|| {
            let half = (r + line).ceil() + 1.0;
            let side = half as u32 * 2;
            let mut map = sk::Pixmap::new(side, side).expect("dots have a size");
            let x = half + quarter as f32 / 4.0;
            let path = sk::PathBuilder::from_circle(x, half, r).expect("dots have a size");
            let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
            let at = sk::Transform::identity();
            let [fr, fg, fb] = inside(color);
            paint.set_color_rgba8(fr, fg, fb, 255);
            map.fill_path(&path, &paint, sk::FillRule::Winding, at, None);
            let [r, g, b] = color;
            paint.set_color_rgba8(r, g, b, 255);
            let stroke = sk::Stroke { width: line, ..Default::default() };
            map.stroke_path(&path, &paint, &stroke, at, None);
            map
        })
    }
}

fn tile(h: &History, view: Area, x: i64, y: i64, stamps: &mut Stamps) -> Vec<Piece> {
    let size = TILE as f64;
    let area = Area { x: x as f64 * size, y: y as f64 * size, w: size, h: size, ..view };
    let shapes = shapes(h, area);
    if shapes.is_empty() {
        return Vec::new();
    }
    let mut map = sk::Pixmap::new(TILE as u32, TILE as u32).expect("tiles have a size");
    let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
    let at = sk::Transform::identity();
    for shape in &shapes {
        match shape {
            Shape::Level { x0, x1, y, width, color: [r, g, b], alpha } => {
                let (x0, x1) = (x0.max(0.0), x1.min(TILE as f32));
                if let Some(line) = sk::Rect::from_ltrb(x0, y - width / 2.0, x1, y + width / 2.0) {
                    paint.set_color_rgba8(*r, *g, *b, (alpha * 255.0) as u8);
                    map.fill_rect(line, &paint, at, None);
                }
            }
            Shape::Path { cmds, width, color: [r, g, b], alpha } => {
                let mut p = sk::PathBuilder::new();
                for cmd in cmds {
                    match *cmd {
                        Cmd::Move(x, y) => p.move_to(x, y),
                        Cmd::Curve([a, b, c, d, e, f]) => p.cubic_to(a, b, c, d, e, f),
                    }
                }
                let Some(path) = p.finish() else { continue };
                paint.set_color_rgba8(*r, *g, *b, (alpha * 255.0) as u8);
                let stroke = sk::Stroke { width: *width, ..Default::default() };
                map.stroke_path(&path, &paint, &stroke, at, None);
            }
            Shape::Dot { x, y, r, color, alpha } => {
                let quarters = (x * 4.0).round() as i32;
                let quarter = quarters.rem_euclid(4) as u8;
                let dot = stamps.dot(*r, *color, quarter, 1.5 * view.dpi as f32);
                let half = dot.width() as i32 / 2;
                let paint = sk::PixmapPaint { opacity: *alpha, ..Default::default() };
                let (x, y) = (quarters.div_euclid(4) - half, y.round() as i32 - half);
                map.draw_pixmap(x, y, dot.as_ref(), &paint, at, None);
            }
        }
    }
    let side = TILE as usize;
    let mut pieces = Vec::new();
    for top in (0..side).step_by(CELL) {
        for left in (0..side).step_by(CELL) {
            pieces.extend(trimmed(map.as_ref(), left, top, CELL, CELL));
        }
    }
    pieces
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
    ready: HashMap<(String, u8), (Option<Piece>, u64)>,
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
        let key = (words.to_owned(), (alpha * 100.0) as u8);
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
        buffer.set_size(fonts, None, None);
        buffer.set_text(fonts, words, &attrs, Shaping::Advanced, None);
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
    std::array::from_fn(|i| ((c[i] as u32 * 22 + PANEL[i] as u32 * 78) / 100) as u8)
}

/// Every shape again on every frame, the ordinary Iced way. The faster of the two.
pub fn on_canvas(frame: &mut canvas::Frame, h: &History, view: Area) {
    let dpi = view.dpi as f32;
    frame.scale(1.0 / dpi);
    let color = |[r, g, b]: Rgb, a: f32| iced::Color::from_rgba8(r, g, b, a);
    for shape in shapes(h, view) {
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
            Shape::Dot { x, y, r, color: c, alpha } => {
                let path = canvas::Path::circle([x, y].into(), r);
                frame.fill(&path, color(inside(c), alpha));
                let stroke = canvas::Stroke::default().with_width(1.5 * dpi);
                frame.stroke(&path, stroke.with_color(color(c, alpha)));
            }
        }
    }
}
