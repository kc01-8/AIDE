//! Paints the page of graphs in the look of Claude Customizer's: a picture of all shapes, and the words
//! that go on it. Slow for the wilder styles, so it happens off the drawing thread.

use crate::code_rain::{self, CELL};
use crate::facts::{Form, Graph, short};
use crate::scene::{self, Scene};
use crate::style::{Fill, Hue, Look, Rgb8, mix};
use iced::advanced::image::Handle;
use iced::{Rectangle, Size};
use tiny_skia::*;

pub const GAP: f32 = 6.0;
const TEXT: f32 = 12.0;
const SMALL: f32 = 11.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone)]
pub struct Words {
    pub words: String,
    pub x: f32,
    pub y: f32,
    pub color: Rgb8,
    pub size: f32,
    pub side: Side,
    pub bold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub title: String,
    pub form: Form,
    pub hue: Hue,
    pub graph: Option<Graph>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub size: Size,
    pub dpi: f32,
    pub look: Look,
    /// How much of the shapes shows.
    pub clear: f32,
    /// How far what moves in them is.
    pub step: u32,
    pub cards: Vec<Option<Card>>,
}

#[derive(Debug, Clone)]
pub struct Page {
    pub wanted: Wanted,
    pub picture: Handle,
    pub words: Vec<Words>,
}

/// Where the graph in place `n`, from 0, is on a page of this size.
pub fn place(size: Size, n: usize) -> Rectangle {
    let (w, h) = ((size.width - 2.0 * GAP) / 3.0, (size.height - 2.0 * GAP) / 3.0);
    Rectangle { x: (n % 3) as f32 * (w + GAP), y: (n / 3) as f32 * (h + GAP), width: w, height: h }
}

pub fn paint(wanted: Wanted) -> Page {
    let real = |v: f32| (v * wanted.dpi).round().max(1.0) as u32;
    let (w, h) = (real(wanted.size.width), real(wanted.size.height));
    let map = Pixmap::new(w, h).unwrap_or_else(|| Pixmap::new(1, 1).expect("one pixel fits"));
    let look = &wanted.look;
    let [red, green, yellow, blue, magenta, cyan] = look.hues;
    let mut p = Painter {
        map,
        size: wanted.size,
        scale: Transform::from_scale(wanted.dpi, wanted.dpi),
        fill: look.fill,
        outlines: look.outlines,
        ground: look.background,
        ink: look.text,
        // Small words need more light when something passes behind them.
        faint: mix(look.background, look.text, if look.scene.is_some() { 0.78 } else { 0.62 }),
        grid: mix(look.background, look.text, 0.13),
        rainbow: [red, yellow, green, cyan, blue, magenta],
        look,
        waves: None,
        dots: None,
        step: (wanted.step % 100_000) as i32,
        number: 0,
        words: Vec::new(),
    };
    for (n, card) in wanted.cards.iter().enumerate() {
        if let Some(card) = card {
            p.card(place(wanted.size, n), n + 1, card);
        }
    }
    let mut bytes = Vec::with_capacity(p.map.data().len());
    for pixel in p.map.pixels() {
        let c = pixel.demultiply();
        bytes.extend([c.red(), c.green(), c.blue(), (f32::from(c.alpha()) * wanted.clear).round() as u8]);
    }
    let picture = Handle::from_rgba(p.map.width(), p.map.height(), bytes);
    let words = p.words;
    Page { picture, words, wanted }
}

struct Painter<'a> {
    map: Pixmap,
    size: Size,
    scale: Transform,
    fill: Fill,
    outlines: bool,
    ground: Rgb8,
    ink: Rgb8,
    faint: Rgb8,
    grid: Rgb8,
    rainbow: [Rgb8; 6],
    look: &'a Look,
    /// One pattern of flowing colours that covers the whole page.
    waves: Option<Pixmap>,
    /// White spots that repeat, in real pixels.
    dots: Option<Pixmap>,
    /// How far what moves is.
    step: i32,
    /// Which graph on the page is being painted.
    number: usize,
    words: Vec<Words>,
}

fn solid([r, g, b]: Rgb8, alpha: f32) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(at(([r, g, b], alpha)));
    paint
}

fn at(([r, g, b], alpha): (Rgb8, f32)) -> Color {
    Color::from_rgba8(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn run(from: (f32, f32), to: (f32, f32), stops: Vec<(f32, Rgb8, f32)>) -> Paint<'static> {
    let first = stops[0];
    let stops = stops.into_iter().map(|(p, c, a)| GradientStop::new(p, at((c, a)))).collect();
    let shader = LinearGradient::new(from.into(), to.into(), stops, SpreadMode::Pad, Transform::identity());
    match shader {
        Some(shader) => Paint { shader, anti_alias: true, ..Paint::default() },
        None => solid(first.1, first.2),
    }
}

fn path(build: impl FnOnce(&mut PathBuilder)) -> Option<Path> {
    let mut p = PathBuilder::new();
    build(&mut p);
    p.finish()
}

/// Lays a colour over whole pixels. For thousands of tiny pieces, many times faster than a path.
fn lay(map: &mut Pixmap, (x, y): (i32, i32), (w, h): (i32, i32), color: PremultipliedColorU8) {
    let (wide, tall) = (map.width() as i32, map.height() as i32);
    let (from, to) = (x.clamp(0, wide) as usize, (x + w).clamp(0, wide) as usize);
    let left = 255 - u32::from(color.alpha());
    let over = |new: u8, old: u8| (u32::from(new) + (u32::from(old) * left + 127) / 255).min(255) as u8;
    for row in y.clamp(0, tall)..(y + h).clamp(0, tall) {
        for pixel in &mut map.pixels_mut()[row as usize * wide as usize..][from..to] {
            let a = over(color.alpha(), pixel.alpha());
            let [r, g, b] = [(color.red(), pixel.red()), (color.green(), pixel.green()), (color.blue(), pixel.blue())].map(|(new, old)| over(new, old).min(a));
            *pixel = PremultipliedColorU8::from_rgba(r, g, b, a).unwrap_or(*pixel);
        }
    }
}

/// How high a line through these points is at `x`.
fn height(points: &[(f32, f32)], x: f32) -> f32 {
    let next = points.iter().position(|p| p.0 >= x).unwrap_or(points.len() - 1).max(1);
    let (a, b) = (points[next - 1], points[next]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0)
}

/// Corners in the order top left, top right, bottom right, bottom left.
fn rounded(r: Rectangle, by: [f32; 4]) -> Option<Path> {
    const K: f32 = 0.552_285;
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.width, r.y + r.height);
    let [a, b, c, d] = by;
    path(|p| {
        p.move_to(x0 + a, y0);
        p.line_to(x1 - b, y0);
        p.cubic_to(x1 - b + b * K, y0, x1, y0 + b - b * K, x1, y0 + b);
        p.line_to(x1, y1 - c);
        p.cubic_to(x1, y1 - c + c * K, x1 - c + c * K, y1, x1 - c, y1);
        p.line_to(x0 + d, y1);
        p.cubic_to(x0 + d - d * K, y1, x0, y1 - d + d * K, x0, y1 - d);
        p.line_to(x0, y0 + a);
        p.cubic_to(x0, y0 + a - a * K, x0 + a - a * K, y0, x0 + a, y0);
        p.close();
    })
}

/// A regular shape's corners, or a star's when it has an inner reach.
fn shard(p: &mut PathBuilder, (x, y): (f32, f32), reach: f32, count: usize, turn: f32, inner: Option<f32>) {
    let reaches = [reach, inner.unwrap_or(reach)];
    let count = if inner.is_some() { count * 2 } else { count };
    for i in 0..count {
        let (a, r) = (turn + i as f32 * std::f32::consts::TAU / count as f32, reaches[i % 2]);
        let (px, py) = (x + r * a.cos(), y + r * a.sin());
        if i == 0 { p.move_to(px, py) } else { p.line_to(px, py) }
    }
    p.close();
}

/// Circles on a triangular grid, each through the centres of its neighbours.
fn flowers(area: Rectangle, (x, y): (f32, f32), reach: f32) -> Option<Path> {
    let (rows, columns) = ((area.height / reach / 0.866) as i32 + 3, (area.width / reach) as i32 + 3);
    path(|p| {
        for row in -rows..=rows {
            for column in -columns..=columns {
                let cx = x + (column as f32 + row.rem_euclid(2) as f32 / 2.0) * reach;
                let cy = y + row as f32 * reach * 0.866;
                let near = cx > area.x - reach && cx < area.x + area.width + reach;
                if near && cy > area.y - reach && cy < area.y + area.height + reach {
                    p.push_circle(cx, cy, reach);
                }
            }
        }
    })
}

/// Round numbers from 0 to at least the largest value, in equal steps: the step and the last one.
fn axis(most: f64, parts: usize) -> (f64, f64) {
    let raw = most / parts as f64;
    let ten = 10f64.powf(raw.max(1e-9).log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * ten).find(|s| *s >= raw * 0.999_999);
    let step = step.unwrap_or(10.0 * ten).ceil().max(1.0);
    (step, step * parts as f64)
}

fn letter(c: char) -> f32 {
    match c {
        'i' | 'j' | 'l' | 't' | 'f' | 'r' | '.' | ',' | ':' | ' ' | '/' | '|' | '(' | ')' => 0.38,
        'm' | 'w' | 'M' | 'W' | '%' | '@' => 0.92,
        c if c.is_uppercase() => 0.7,
        _ => 0.61,
    }
}

/// About how wide words are. Close enough to decide what fits.
fn width(words: &str, size: f32) -> f32 {
    words.chars().map(letter).sum::<f32>() * size
}

/// As much as fits. Paths keep their end, which tells files apart.
fn fit(words: &str, room: f32, size: f32) -> String {
    if width(words, size) <= room + 0.5 {
        return words.to_owned();
    }
    let mut left = room - 0.9 * size;
    let mut fits = |c: &char| {
        left -= letter(*c) * size;
        left >= 0.0
    };
    if words.contains('/') {
        let end: Vec<char> = words.chars().rev().take_while(&mut fits).collect();
        return format!("…{}", end.into_iter().rev().collect::<String>());
    }
    format!("{}…", words.chars().take_while(&mut fits).collect::<String>().trim_end())
}

impl Painter<'_> {
    fn write(&mut self, words: impl Into<String>, x: f32, y: f32, color: Rgb8, size: f32, side: Side, bold: bool) {
        self.words.push(Words { words: words.into(), x, y, color, size, side, bold });
    }

    fn fill_path(&mut self, path: &Path, paint: &Paint, mask: Option<&Mask>) {
        self.map.fill_path(path, paint, FillRule::Winding, self.scale, mask);
    }

    fn stroke(&mut self, path: &Path, paint: &Paint, width: f32) {
        let stroke = Stroke { width, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Stroke::default() };
        self.map.stroke_path(path, paint, &stroke, self.scale, None);
    }

    /// A line of one real pixel that is never blurred.
    fn rule(&mut self, x: f32, y: f32, width: f32, height: f32, color: Rgb8) {
        let dpi = self.scale.sx;
        let edge = |v: f32| (v * dpi).round();
        let (w, h) = ((width * dpi).round().max(1.0), (height * dpi).round().max(1.0));
        if let Some(r) = Rect::from_xywh(edge(x), edge(y), w, h) {
            self.map.fill_rect(r, &solid(color, 1.0), Transform::identity(), None);
        }
    }

    fn mask(&self, path: &Path) -> Option<Mask> {
        let mut mask = Mask::new(self.map.width(), self.map.height())?;
        mask.fill_path(path, FillRule::Winding, true, self.scale);
        Some(mask)
    }

    /// Shapes laid over one another, coloured where an odd number of them meet.
    fn crossed(&mut self, shapes: Option<Path>, paint: &Paint, mask: Option<&Mask>) {
        if let Some(shapes) = shapes {
            self.map.fill_path(&shapes, paint, FillRule::EvenOdd, self.scale, mask);
        }
    }

    /// Fills a shape with a pattern that lies still on the page.
    fn patterned(&mut self, path: &Path, pattern: &Pixmap, scale: f32) {
        let shader = Pattern::new(
            pattern.as_ref(),
            SpreadMode::Repeat,
            FilterQuality::Bilinear,
            1.0,
            Transform::from_scale(scale / self.scale.sx, scale / self.scale.sx),
        );
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        self.map.fill_path(path, &paint, FillRule::Winding, self.scale, None);
    }

    fn spots(&mut self, path: &Path, base: Option<Rgb8>) {
        if let Some(base) = base {
            self.fill_path(path, &solid(base, 1.0), None);
        }
        let tile = self.dots.take().or_else(|| {
            let step = (13.0 * self.scale.sx).round();
            let mut tile = Pixmap::new(step as u32 * 3, step as u32 * 6)?;
            let white = solid(mix(self.ink, [255; 3], 0.6), 1.0);
            for row in -1..7i32 {
                for column in -1..4i32 {
                    let (x, y) = ((column as f32 + row.rem_euclid(2) as f32 / 2.0) * step, (row as f32 + 0.5) * step);
                    let reach = step * if (row + column).rem_euclid(3) == 0 { 0.17 } else { 0.26 };
                    let dot = PathBuilder::from_circle(x, y, reach)?;
                    tile.fill_path(&dot, &white, FillRule::Winding, Transform::identity(), None);
                }
            }
            Some(tile)
        });
        if let Some(tile) = &tile {
            self.patterned(path, tile, 1.0);
        }
        self.dots = tile;
    }

    fn swirl(&mut self, path: &Path) {
        const COARSE: f32 = 7.0;
        let (w, h) = ((self.size.width / COARSE) as u32 + 2, (self.size.height / COARSE) as u32 + 2);
        let t = self.step as f32 * 0.16;
        let waves = self.waves.take().or_else(|| {
            let mut map = Pixmap::new(w, h)?;
            for (i, pixel) in map.pixels_mut().iter_mut().enumerate() {
                let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
                let far = (x - w as f32 / 2.0).hypot(y - h as f32 / 2.0);
                let bend = (x / 9.0 + 2.0 * (y / 11.0 + t * 0.6).sin()).sin()
                    + (y / 7.0 + 2.0 * (x / 13.0 - t * 0.5).sin()).sin()
                    + (far / 6.0 - t).sin();
                let at = (bend + 3.0) * 2.2 + t * 0.5;
                let (this, next) = (at as usize % 6, (at as usize + 1) % 6);
                let [r, g, b] = mix(self.rainbow[this], self.rainbow[next], at.fract());
                *pixel = PremultipliedColorU8::from_rgba(r, g, b, 255)?;
            }
            Some(map)
        });
        if let Some(waves) = &waves {
            self.patterned(path, waves, COARSE * self.scale.sx);
        }
        self.waves = waves;
    }

    /// Falling code in the cells of an area that are inside, by their corners. `shift` moves the cells.
    fn code(&mut self, area: Rectangle, shift: (f32, f32), hue: Rgb8, bright: f32, inside: impl Fn(Rectangle) -> bool) {
        let dpi = self.scale.sx;
        // Dots are whole pixels, or the letters blur.
        let dot = dpi.round().max(1.0) as i32;
        let head = mix(hue, [255; 3], 0.72);
        let (w, h) = CELL;
        // Cells are counted from the page's corner, so that streams run on from one shape to the next.
        for column in (area.x / w).floor() as i32 - 1..=((area.x + area.width) / w) as i32 {
            if bright < 0.5 && !code_rain::sparse(column) {
                continue;
            }
            for row in (area.y / h).floor() as i32 - 1..=((area.y + area.height) / h) as i32 {
                let cell = Rectangle { x: column as f32 * w + shift.0, y: row as f32 * h + shift.1, width: w, height: h };
                if !inside(cell) {
                    continue;
                }
                let light = code_rain::light(column, row, self.step);
                let color = at((if light == 1.0 { head } else { hue }, (0.16 + 0.84 * light) * bright)).premultiply().to_color_u8();
                let (x, y) = (((cell.x + 1.0) * dpi).round() as i32, ((cell.y + 1.0) * dpi).round() as i32);
                for (dx, dy, long) in code_rain::dots(column, row, self.step) {
                    lay(&mut self.map, (x + i32::from(dx) * dot, y + i32::from(dy) * dot), (i32::from(long) * dot, dot), color);
                }
            }
        }
    }

    /// A line that shines.
    fn neon(&mut self, line: &Path, hue: Rgb8, width: f32) {
        for (more, alpha) in [(7.0, 0.09), (4.0, 0.16), (1.6, 0.3)] {
            self.stroke(line, &solid(hue, alpha), width + more);
        }
        self.stroke(line, &solid(mix(hue, [255; 3], 0.25), 1.0), width);
    }

    /// A bar of falling code, brightest at its value.
    fn code_bar(&mut self, area: Rectangle, hue: Rgb8, across: bool) {
        let (x1, y1) = (area.x + area.width, area.y + area.height);
        let (value, foot) = if across { ((x1, 0.0), (area.x, 0.0)) } else { ((0.0, area.y), (0.0, y1)) };
        let Some(shape) = rounded(area, [0.0; 4]) else { return };
        let narrow = area.width.min(area.height) < CELL.0 + 1.0;
        // Too thin for letters: light alone.
        let (from, to) = if narrow { (0.95, 0.25) } else { (0.42, 0.1) };
        self.fill_path(&shape, &run(value, foot, vec![(0.0, hue, from), (1.0, hue, to)]), None);
        if !narrow {
            let fits = |c: Rectangle| c.x + 1.0 >= area.x && c.x + 6.0 <= x1 && c.y + 1.0 >= area.y && c.y + 8.0 <= y1;
            // As many whole cells as there is room for, in the middle.
            let middle = |from: f32, long: f32, cell: f32| (from + (long % cell) / 2.0).rem_euclid(cell);
            let shift = if across { (0.0, middle(area.y, area.height, CELL.1)) } else { (middle(area.x, area.width, CELL.0), 0.0) };
            self.code(area, shift, hue, 1.0, fits);
        }
        let tip = path(|p| {
            let (from, to) = if across { ((x1, area.y), (x1, y1)) } else { ((area.x, area.y), (x1, area.y)) };
            p.move_to(from.0, from.1);
            p.line_to(to.0, to.1);
        });
        if let Some(tip) = tip {
            self.neon(&tip, hue, 1.6);
        }
    }

    /// Six bands beside each other, in short pieces that go up and down in turn, as if they flew. `edge` is
    /// where they begin.
    fn bands(&mut self, area: Rectangle, across: bool, edge: impl Fn(f32) -> f32, thick: f32) {
        const PIECE: f32 = 7.0;
        let dpi = self.scale.sx;
        let real = |v: f32| (v * dpi).round() as i32;
        let (from, long) = if across { (area.x, area.width) } else { (area.y, area.height) };
        // Nyan Cat's keep their order, and others run through.
        let shift = if self.look.scene == Some(Scene::Nyan) { 0 } else { self.step as usize / 2 };
        for piece in 0..(long / PIECE).ceil() as i32 {
            let start = from + piece as f32 * PIECE;
            let end = (start + PIECE).min(from + long);
            let sway = if (piece + self.step).rem_euclid(4) < 2 { 0.0 } else { (thick * 0.4).min(1.5) };
            let first = edge((start + end) / 2.0) + sway;
            for i in 0..6 {
                let (top, foot) = (first + i as f32 * thick, first + (i + 1) as f32 * thick);
                let (top, foot) = if across { (top.min(area.y + area.height + 1.5), foot.min(area.y + area.height + 1.5)) } else { (top, foot) };
                let color = at((self.rainbow[(i + shift) % 6], 1.0)).premultiply().to_color_u8();
                let ((x0, y0), (x1, y1)) = if across { ((start, top), (end, foot)) } else { ((top, start), (foot, end)) };
                lay(&mut self.map, (real(x0), real(y0)), (real(x1) - real(x0), real(y1) - real(y0)), color);
            }
        }
    }

    /// A creature, its right edge and its middle here. So many points high, in whole pixels.
    fn guest(&mut self, (right, middle): (f32, f32), high: Option<f32>) {
        let Some(guest) = self.look.scene.and_then(|s| scene::guest(s, self.step as u32, self.number)) else { return };
        if high.is_some() && !guest.on_bars {
            return;
        }
        let ((w, h), dpi) = (guest.size(), self.scale.sx);
        let cell = high.map_or(guest.cell, |high| high / h);
        let side = (cell * dpi).round().max(1.0) as i32;
        let (x, y) = ((right * dpi) as i32 - w as i32 * side, (middle * dpi) as i32 - h as i32 * side / 2);
        for (column, row, long, color) in guest.pieces() {
            let color = at((color, 1.0)).premultiply().to_color_u8();
            lay(&mut self.map, (x + column as i32 * side, y + row as i32 * side), (long as i32 * side, side), color);
        }
    }

    fn partner(&self, hue: Rgb8) -> Rgb8 {
        let [red, green, yellow, blue, magenta, cyan] = self.look.hues;
        let pairs = [(green, cyan), (blue, magenta), (cyan, blue), (magenta, cyan), (yellow, red), (red, yellow)];
        pairs.iter().find(|p| p.0 == hue).map_or(hue, |p| p.1)
    }

    fn coat(&mut self, shape: &Path, area: Rectangle, hue: Rgb8, across: bool) {
        let (x1, y1) = (area.x + area.width, area.y + area.height);
        // From the value to the foot of the bar.
        let (value, foot) = if across { ((x1, 0.0), (area.x, 0.0)) } else { ((0.0, area.y), (0.0, y1)) };
        match self.fill {
            Fill::Flat | Fill::Code => self.fill_path(shape, &solid(hue, 1.0), None),
            Fill::Spots => self.spots(shape, Some(hue)),
            Fill::Swirl => self.swirl(shape),
            Fill::Shaded | Fill::Mushrooms => {
                let deep = mix(hue, self.ground, 0.38);
                self.fill_path(shape, &run(value, foot, vec![(0.0, hue, 1.0), (1.0, deep, 1.0)]), None);
            }
            Fill::Fade => {
                let other = self.partner(hue);
                self.fill_path(shape, &run(value, foot, vec![(0.0, hue, 1.0), (1.0, other, 1.0)]), None);
            }
            // Only bars come here: a line has bands of its own.
            Fill::Rainbow => self.bands(area, across, |_| if across { area.y } else { area.x }, if across { area.height } else { area.width } / 6.0),
        }
    }

    fn bar(&mut self, area: Rectangle, hue: Rgb8, across: bool) {
        if self.fill == Fill::Mushrooms && area.width > 3.0 && area.height > 3.0 {
            return self.mushroom(area, hue, across);
        }
        if self.fill == Fill::Code {
            return self.code_bar(area, hue, across);
        }
        let by = 5f32.min((area.width.min(area.height) - 1.0) / 2.0).max(0.0);
        let by = if across { [0.0, by, by, 0.0] } else { [by, by, 0.0, 0.0] };
        if let Some(shape) = rounded(area, by) {
            self.coat(&shape, area, hue, across);
        }
    }

    /// A toadstool as tall as its bar: the top of the cap is the value.
    fn mushroom(&mut self, area: Rectangle, hue: Rgb8, lying: bool) {
        let (wide, tall) = if lying { (area.height, area.width) } else { (area.width, area.height) };
        // Drawn upright from the corner, then put, or laid down, in its place.
        let there = match lying {
            true => Transform::from_row(0.0, 1.0, -1.0, 0.0, area.x + area.width, area.y),
            false => Transform::from_translate(area.x, area.y),
        };
        let there = there.post_concat(self.scale);
        let cap = tall.min(wide * if lying { 0.95 } else { 0.68 });
        // A lying one is mostly stem, so that carries the colour.
        let flesh = mix(mix(self.ink, [255, 240, 215], 0.7), hue, if lying { 0.62 } else { 0.3 });
        let stem = wide * if lying { 0.25 } else { 0.21 };
        let middle = wide / 2.0;
        let rule = FillRule::Winding;
        if tall > cap {
            let part = |a: f32, b: f32, c: f32, d: f32| {
                path(|p| {
                    p.move_to(middle + a * stem, cap * 0.7);
                    p.line_to(middle + b * stem, cap * 0.7);
                    p.line_to(middle + c * stem, tall);
                    p.line_to(middle + d * stem, tall);
                    p.close();
                })
            };
            let dark = mix(flesh, mix(hue, self.ground, 0.35), 0.6);
            for (part, color) in [(part(-0.8, 0.8, 1.15, -1.15), flesh), (part(0.25, 0.8, 1.15, 0.45), dark)] {
                if let Some(part) = part {
                    self.map.fill_path(&part, &solid(color, 1.0), rule, there, None);
                }
            }
        }
        let lip = cap * 0.16;
        let dome = path(|p| {
            const K: f32 = 0.552_285;
            let low = cap - lip;
            p.move_to(0.0, low);
            p.cubic_to(0.0, low * (1.0 - K), middle * (1.0 - K), 0.0, middle, 0.0);
            p.cubic_to(middle * (1.0 + K), 0.0, wide, low * (1.0 - K), wide, low);
            p.cubic_to(wide, low + lip * K, middle * (1.0 + K), cap, middle, cap);
            p.cubic_to(middle * (1.0 - K), cap, 0.0, low + lip * K, 0.0, low);
            p.close();
        });
        let Some(dome) = dome else { return };
        let skin = vec![(0.0, mix(hue, [255; 3], 0.18), 1.0), (1.0, mix(hue, self.ground, 0.3), 1.0)];
        self.map.fill_path(&dome, &run((0.0, 0.0), (0.0, cap), skin), rule, there, None);
        // Small enough to stay inside the cap, so that they need no cutting off.
        const SPOTS: [(f32, f32, f32); 6] =
            [(0.5, 0.3, 0.11), (0.24, 0.58, 0.08), (0.77, 0.6, 0.085), (0.5, 0.74, 0.055), (0.33, 0.28, 0.04), (0.69, 0.28, 0.045)];
        for (i, (x, y, reach)) in SPOTS.into_iter().enumerate() {
            let reach = reach * (1.0 + 0.16 * (self.step as f32 * 0.5 + i as f32 * 2.0).sin());
            let (rx, ry) = (reach * wide, (reach * wide * 0.8).min(cap * 0.2));
            let spot = Rect::from_xywh(x * wide - rx, y * cap - ry, rx * 2.0, ry * 2.0);
            if let Some(spot) = spot.and_then(PathBuilder::from_oval) {
                self.map.fill_path(&spot, &solid([255, 250, 240], 1.0), rule, there, None);
            }
        }
        // Those with room for it have a face, and blink.
        let (eye, high) = (wide * 0.05, cap * 1.0 + wide * 0.16);
        if !lying && wide >= 22.0 && tall > high + wide * 0.3 {
            let shut = (self.step + area.x as i32).rem_euclid(17) == 0;
            let tall = if shut { eye * 0.5 } else { eye * 2.4 };
            let mouth = (middle - eye * 1.2, high + eye * 2.6, eye * 2.4, eye);
            for (x, y, w, h) in [(middle - eye * 3.0, high - tall / 2.0, eye * 1.5, tall), (middle + eye * 1.5, high - tall / 2.0, eye * 1.5, tall), mouth] {
                if let Some(part) = Rect::from_xywh(x, y, w, h).and_then(PathBuilder::from_oval) {
                    self.map.fill_path(&part, &solid([40, 24, 30], 1.0), rule, there, None);
                }
            }
        }
    }

    fn card(&mut self, area: Rectangle, number: usize, card: &Card) {
        self.number = number;
        let hue = self.look.hue(card.hue);
        let edge = Rectangle { x: area.x + 0.5, y: area.y + 0.5, width: area.width - 1.0, height: area.height - 1.0 };
        if let Some(edge) = rounded(edge, [8.0; 4]) {
            if self.look.raised {
                self.fill_path(&edge, &solid(mix(self.ground, self.ink, 0.045), 1.0), None);
            }
            if self.outlines {
                self.stroke(&edge, &solid(mix(self.ground, self.ink, 0.15), 1.0), 1.0);
            }
        }
        if self.fill == Fill::Code {
            let (x1, y1) = (area.x + area.width - 3.0, area.y + area.height - 3.0);
            self.code(area, (0.0, 0.0), hue, 0.13, |c| c.x > area.x + 2.0 && c.y > area.y + 2.0 && c.x + c.width < x1 && c.y + c.height < y1);
        }
        let y = area.y + 15.0;
        let right = area.x + area.width - 11.0;
        self.write(number.to_string(), area.x + 11.0, y, hue, TEXT, Side::Left, true);
        let room = right - area.x - 27.0;
        let title = fit(&card.title, room, TEXT * 1.08);
        let taken = width(&title, TEXT * 1.08);
        self.write(title, area.x + 27.0, y, self.ink, TEXT, Side::Left, true);
        let inside = Rectangle {
            x: area.x + 11.0,
            y: area.y + 31.0,
            width: (area.width - 22.0).max(1.0),
            height: (area.height - 38.0).max(1.0),
        };
        let note = match &card.graph {
            None | Some(Graph::None(_)) => {
                let why = match &card.graph {
                    Some(Graph::None(why)) => why.as_str(),
                    _ => "Counting…",
                };
                let why = fit(why, inside.width, TEXT);
                return self.write(why, inside.x, inside.y + TEXT, self.faint, TEXT, Side::Left, false);
            }
            Some(Graph::Columns { note, values, ticks }) => {
                match card.form {
                    Form::Line if values.len() > 1 => self.line(inside, hue, values, ticks),
                    _ => self.upright(inside, hue, values, &[], ticks),
                }
                note
            }
            Some(Graph::Items { note, items }) => {
                match card.form {
                    Form::Pie => self.pie(inside, items),
                    Form::Bars => self.lying(inside, hue, items),
                    _ => {
                        let values: Vec<f64> = items.iter().map(|i| i.1).collect();
                        let names: Vec<String> = items.iter().map(|i| i.0.clone()).collect();
                        self.upright(inside, hue, &values, &names, &Default::default());
                    }
                }
                note
            }
        };
        if taken + width(note, SMALL) + TEXT <= room {
            self.write(note, right, y, self.faint, SMALL, Side::Right, false);
        }
    }

    /// Lines and numbers up the left side. Returns left, top, foot and the value at the top.
    fn upright_axis(&mut self, area: Rectangle, most: f64, labelled: bool) -> (f32, f32, f32, f64) {
        let foot = (area.y + area.height - TEXT * 1.7).round();
        let parts = if foot - area.y > TEXT * 9.0 { 4 } else { 2 };
        let (step, last) = axis(most, parts);
        let longest = (0..=parts).map(|i| width(&short(i as f64 * step), SMALL)).fold(0.0, f32::max);
        let left = area.x + longest + 8.0;
        let top = area.y + TEXT * if labelled { 1.4 } else { 0.6 };
        for i in 0..=parts {
            let y = foot - i as f32 / parts as f32 * (foot - top);
            self.rule(left, y, area.x + area.width - left, 1.0, if i == 0 { self.faint } else { self.grid });
            self.write(short(i as f64 * step), left - 7.0, y, self.faint, SMALL, Side::Right, false);
        }
        self.rule(left, top, 1.0, foot - top, self.faint);
        (left, top, foot, last)
    }

    fn under(&mut self, left: f32, right: f32, foot: f32, names: &[String]) {
        let ends = [names.first().cloned().unwrap_or_default(), names.last().cloned().unwrap_or_default()];
        let all: f32 = names.iter().map(|n| width(n, SMALL) + 12.0).sum();
        let names = if all > right - left { &ends } else { names };
        for (i, name) in names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
            let x = left + i as f32 / (names.len().max(2) - 1) as f32 * (right - left);
            self.rule(x, foot, 1.0, 4.0, self.faint);
            let half = width(name, SMALL) / 2.0;
            let at = x.max(left + half).min(right - half);
            self.write(name, at, foot + TEXT, self.faint, SMALL, Side::Middle, false);
        }
    }

    fn line(&mut self, area: Rectangle, hue: Rgb8, values: &[f64], ticks: &[String; 3]) {
        let most = values.iter().copied().fold(0.0, f64::max);
        let (left, top, foot, last) = self.upright_axis(area, most, false);
        let right = area.x + area.width - 6.0;
        let points: Vec<(f32, f32)> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = left + i as f32 / (values.len() - 1) as f32 * (right - left);
                (x, foot - (v / last) as f32 * (foot - top))
            })
            .collect();
        let along = |p: &mut PathBuilder, down: f32| {
            points.iter().enumerate().for_each(|(i, &(x, y))| {
                let y = (y + down).min(foot);
                if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
            });
        };
        if self.fill == Fill::Rainbow {
            // Six bands under the line (nyan).
            let band = ((foot - top) / 22.0).max(3.0);
            let whole = Rectangle { x: left, y: top, width: right - left, height: foot - top };
            self.bands(whole, true, |x| height(&points, x) - band * 2.0, band);
            self.guest((right + 10.0, height(&points, right) + band), None);
            return self.under(left, right, foot, ticks);
        }
        let below = path(|p| {
            along(p, 0.0);
            p.line_to(right, foot);
            p.line_to(left, foot);
            p.close();
        });
        let Some(below) = below else { return self.under(left, right, foot, ticks) };
        let whole = Rectangle { x: left, y: top - 8.0, width: right - left, height: foot - top + 8.0 };
        let mut stroke = Some(hue);
        match self.fill {
            Fill::Shaded => {
                let stops = (0..=8).map(|i| {
                    let at = i as f32 / 8.0;
                    (at, hue, (130.0 * (1.0 - at).powf(1.2) + 14.0) / 255.0)
                });
                self.fill_path(&below, &run((0.0, whole.y), (0.0, foot), stops.collect()), None);
            }
            Fill::Mushrooms => {
                let deep = mix(hue, self.ground, 0.55);
                self.fill_path(&below, &run((0.0, whole.y), (0.0, foot), vec![(0.0, hue, 1.0), (1.0, deep, 1.0)]), None);
                let mask = self.mask(&below);
                let drift = (self.step as f32 * 0.7) % 15.0;
                let middle = (left + (right - left) / 2.0 + drift, foot);
                self.crossed(flowers(whole, middle, 15.0), &solid([255, 250, 240], 0.3), mask.as_ref());
                stroke = Some(mix(hue, [255; 3], 0.35));
            }
            Fill::Code => {
                self.fill_path(&below, &run((0.0, whole.y), (0.0, foot), vec![(0.0, hue, 0.3), (1.0, hue, 0.05)]), None);
                // Under the line where it is lowest above the cell.
                let inside = |c: Rectangle| {
                    let top = height(&points, c.x).max(height(&points, c.x + c.width));
                    c.x >= left && c.x + 6.0 <= right && c.y + 1.0 >= top && c.y + 8.0 <= foot
                };
                self.code(whole, (0.0, 0.0), hue, 0.9, inside);
                if let Some(line) = path(|p| along(p, 0.0)) {
                    self.neon(&line, hue, 1.8);
                }
                let &(x, y) = points.last().expect("there are two or more");
                for (reach, color, alpha) in [(9.0, hue, 0.16), (6.0, hue, 0.3), (3.4, mix(hue, [255; 3], 0.75), 1.0)] {
                    if let Some(dot) = PathBuilder::from_circle(x, y, reach) {
                        self.fill_path(&dot, &solid(color, alpha), None);
                    }
                }
                stroke = None;
            }
            _ => {
                self.coat(&below, whole, hue, false);
                stroke = stroke.filter(|_| self.fill == Fill::Fade);
            }
        }
        if let (Some(color), Some(line)) = (stroke, path(|p| along(p, 0.0))) {
            self.stroke(&line, &solid(color, 1.0), 2.4);
            let &(x, y) = points.last().expect("there are two or more");
            for (reach, color) in [(6.0, self.ground), (4.0, color)] {
                if let Some(dot) = PathBuilder::from_circle(x, y, reach) {
                    self.fill_path(&dot, &solid(color, 1.0), None);
                }
            }
        }
        let bob = 1.5 * (self.step as f32 * 0.8).sin();
        self.guest((right + 12.0, height(&points, right) + bob), None);
        self.under(left, right, foot, ticks);
    }

    fn upright(&mut self, area: Rectangle, hue: Rgb8, values: &[f64], names: &[String], ticks: &[String; 3]) {
        let most = values.iter().copied().fold(0.0, f64::max);
        let (left, top, foot, last) = self.upright_axis(area, most, true);
        let right = area.x + area.width;
        let slot = (right - left) / values.len().max(1) as f32;
        let thick = match (self.fill, names.is_empty()) {
            (Fill::Mushrooms, _) => (slot * 0.96).min(64.0),
            (_, true) => (slot * 0.72).clamp(2.0, 46.0),
            (_, false) => (slot * 0.62).clamp(2.0, 46.0),
        };
        let peak = values.iter().position(|v| *v == most);
        for (i, &value) in values.iter().enumerate() {
            let x = left + (i as f32 + 0.5) * slot;
            let y = foot - (value / last) as f32 * (foot - top);
            if value > 0.0 {
                let y = y.min(foot - 2.0);
                self.bar(Rectangle { x: x - thick / 2.0, y, width: thick, height: foot - y }, hue, false);
                if !names.is_empty() || Some(i) == peak {
                    self.write(short(value), x, y - TEXT * 0.7, self.ink, SMALL, Side::Middle, false);
                }
            }
            if let Some(name) = names.get(i) {
                self.write(fit(name, slot - 2.0, SMALL), x, foot + TEXT, self.faint, SMALL, Side::Middle, false);
            }
        }
        if names.is_empty() {
            self.under(left, right, foot, ticks);
        }
    }

    fn lying(&mut self, area: Rectangle, hue: Rgb8, items: &[(String, f64)]) {
        let foot = (area.y + area.height - TEXT * 1.7).round();
        let items = &items[..items.len().min(((foot - area.y) / (TEXT * 1.25)).max(2.0) as usize)];
        let longest = items.iter().map(|i| width(&i.0, TEXT)).fold(0.0, f32::max);
        let room = longest.min(area.width * 0.42);
        let left = (area.x + room + 9.0).round();
        let values = items.iter().map(|i| width(&short(i.1), TEXT)).fold(0.0, f32::max);
        let right = area.x + area.width - values - 8.0;
        let (step, last) = axis(items.iter().map(|i| i.1).fold(0.0, f64::max), 2);
        for i in 1..=2 {
            self.rule(left + i as f32 / 2.0 * (right - left), area.y, 1.0, foot - area.y, self.grid);
        }
        let slot = (foot - area.y - 3.0) / items.len().max(1) as f32;
        let thick = if self.fill == Fill::Mushrooms { (slot * 0.96).min(30.0) } else { (slot * 0.66).min(24.0) };
        for (i, (name, value)) in items.iter().enumerate() {
            let y = area.y + (i as f32 + 0.5) * slot;
            let long = (value / last) as f32 * (right - left);
            self.write(fit(name, room, TEXT), left - 8.0, y, self.ink, TEXT, Side::Right, false);
            if *value > 0.0 {
                let bar = Rectangle { x: left, y: y - thick / 2.0, width: long.max(2.0), height: thick };
                self.bar(bar, hue, true);
                if bar.width > thick * 1.2 && thick > 9.0 {
                    self.guest((left + bar.width + 2.0, y), Some(thick * 1.3));
                }
            }
            self.write(short(*value), left + long.max(2.0) + 7.0, y, self.ink, TEXT, Side::Left, false);
        }
        self.rule(left, area.y, 1.0, foot - area.y, self.faint);
        self.rule(left, foot, right - left, 1.0, self.faint);
        self.under(left, right, foot, &[0.0, step, last].map(short));
    }

    fn pie(&mut self, area: Rectangle, items: &[(String, f64)]) {
        let [_, _, yellow, blue, magenta, cyan] = self.look.hues;
        // No red or green: those mean failing and passing.
        let slices = [blue, magenta, yellow, cyan, mix(blue, cyan, 0.5), mix(magenta, yellow, 0.5), self.faint];
        let items: Vec<_> = items.iter().filter(|i| i.1 > 0.0).collect();
        let all: f64 = items.iter().map(|i| i.1).sum();
        if items.is_empty() {
            return self.write("Nothing to count yet", area.x, area.y + TEXT, self.faint, TEXT, Side::Left, false);
        }
        let color = |i: usize| if items[i].0 == "Other" { self.faint } else { slices[i % slices.len()] };
        let colors: Vec<Rgb8> = (0..items.len()).map(color).collect();
        let radius = (area.height - 4.0).min(area.width * 0.46) / 2.0;
        let (x, y) = (area.x + radius + 2.0, area.center_y());
        let mut turn = -std::f32::consts::FRAC_PI_2;
        let mut cuts = Vec::new();
        for item in &items {
            let next = turn + (item.1 / all) as f32 * std::f32::consts::TAU;
            cuts.push((turn, next));
            turn = next;
        }
        let slice = |(from, to): (f32, f32)| {
            path(|p| {
                p.move_to(x, y);
                let steps = ((to - from) * radius / 1.5).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let a = from + (to - from) * i as f32 / steps as f32;
                    p.line_to(x + radius * a.cos(), y + radius * a.sin());
                }
                p.close();
            })
        };
        let shapes: Vec<_> = cuts.iter().map(|&c| slice(c)).collect();
        for (shape, &color) in shapes.iter().zip(&colors) {
            if let Some(shape) = shape {
                self.fill_path(shape, &solid(color, if self.fill == Fill::Code { 0.24 } else { 1.0 }), None);
            }
        }
        let disc = PathBuilder::from_circle(x, y, radius);
        let whole = Rectangle { x: x - radius, y: y - radius, width: radius * 2.0, height: radius * 2.0 };
        match (self.fill, &disc) {
            (Fill::Spots, Some(disc)) => self.spots(disc, None),
            (Fill::Mushrooms, Some(disc)) => {
                let mask = self.mask(disc);
                // Two that turn against each other. Wide enough that no corner shows.
                let turn = |by: f32| Transform::from_rotate_at(self.step as f32 * by, x, y);
                let wide = Rectangle { x: x - radius * 1.5, y: y - radius * 1.5, width: radius * 3.0, height: radius * 3.0 };
                let [small, large] = [(3.0, 1.1), (1.0, -0.7)].map(|(part, by)| flowers(wide, (x, y), radius / part).and_then(|f| f.transform(turn(by))));
                self.crossed(small, &solid([255, 250, 240], 0.42), mask.as_ref());
                self.crossed(large, &solid(self.ground, 0.3), mask.as_ref());
            }
            (Fill::Code, Some(disc)) => {
                for (&(from, to), &color) in cuts.iter().zip(&colors) {
                    let inside = |c: Rectangle| {
                        let turn = |x1: f32, y1: f32| {
                            let turn = (y1 - y).atan2(x1 - x);
                            if turn < -std::f32::consts::FRAC_PI_2 { turn + std::f32::consts::TAU } else { turn }
                        };
                        let far = [(c.x, c.y), (c.x + c.width, c.y), (c.x, c.y + c.height), (c.x + c.width, c.y + c.height)];
                        let here = turn(c.center_x(), c.center_y());
                        here >= from && here < to && far.iter().all(|f| (f.0 - x).hypot(f.1 - y) < radius)
                    };
                    self.code(whole, (0.0, 0.0), color, 1.0, inside);
                }
                self.neon(disc, self.look.hues[1], 1.4);
            }
            (Fill::Swirl, _) => {
                // The same shards in each twelfth of the circle.
                let twelfth = std::f32::consts::PI / 6.0;
                let (slow, back) = (self.step as f32 * 0.035, self.step as f32 * -0.05);
                for (shape, &color) in shapes.iter().zip(&colors) {
                    let Some(mask) = shape.as_ref().and_then(|s| self.mask(s)) else { continue };
                    let stars = path(|p| {
                        for (share, shift) in [(1.1, 0.0), (1.1, 1.0), (0.72, 0.5), (0.72, 1.5), (0.36, 0.0), (0.36, 1.0)] {
                            shard(p, (x, y), radius * share, 6, shift * twelfth + slow, Some(radius * share * 0.45));
                        }
                    });
                    let beside = mix(color, self.partner(color), 0.62);
                    self.crossed(stars, &solid(beside, 1.0), Some(&mask));
                    let light = path(|p| {
                        for (share, shift) in [(1.25, 0.0), (0.8, 0.5), (0.42, 0.0)] {
                            (0..4).for_each(|i| shard(p, (x, y), radius * share, 3, twelfth * (i as f32 + shift) + back, None));
                        }
                    });
                    self.crossed(light, &solid([255; 3], 0.38), Some(&mask));
                }
            }
            _ => {}
        }
        if self.outlines && items.len() > 1 {
            for (from, _) in &cuts {
                let line = path(|p| {
                    p.move_to(x, y);
                    p.line_to(x + (radius + 1.0) * from.cos(), y + (radius + 1.0) * from.sin());
                });
                if let Some(line) = line {
                    self.stroke(&line, &solid(self.ground, 1.0), 2.0);
                }
            }
        }
        let left = x + radius + TEXT * 1.4;
        let right = area.x + area.width;
        let step = (TEXT * 1.9).min(area.height / items.len() as f32);
        let first = y - step * (items.len() as f32 - 1.0) / 2.0;
        for (i, item) in items.iter().enumerate() {
            let row = first + i as f32 * step;
            let half = TEXT * 0.36;
            let square = Rectangle { x: left, y: row - half, width: half * 2.0, height: half * 2.0 };
            if let Some(square) = rounded(square, [2.5; 4]) {
                self.fill_path(&square, &solid(colors[i], 1.0), None);
            }
            let share = item.1 / all * 100.0;
            let share = if share < 1.0 { "<1%".into() } else { format!("{share:.0}%") };
            let room = right - left - TEXT * 1.7 - width(&share, TEXT * 1.08);
            self.write(fit(&item.0, room, TEXT), left + TEXT * 1.15, row, self.ink, TEXT, Side::Left, false);
            self.write(share, right, row, self.ink, TEXT, Side::Right, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_end_on_round_numbers() {
        assert_eq!((axis(8120.0, 4), axis(12.0, 4), axis(0.0, 4)), ((2500.0, 10000.0), (5.0, 20.0), (1.0, 4.0)));
        assert_eq!(axis(41.0, 2), (25.0, 50.0));
    }

    #[test]
    fn every_style_and_form_can_be_painted() {
        let items = |n: usize| (0..n).map(|i| (format!("src/part {i}"), (n - i) as f64)).collect::<Vec<_>>();
        let columns = Graph::Columns { note: "x".into(), values: vec![0.0, 3.0, 9.0], ticks: Default::default() };
        let graphs = [
            (Form::Line, Some(columns.clone())),
            (Form::Line, Some(Graph::Columns { note: "x".into(), values: vec![5.0], ticks: Default::default() })),
            (Form::Upright, Some(columns)),
            (Form::Upright, Some(Graph::Items { note: "x".into(), items: items(7) })),
            (Form::Bars, Some(Graph::Items { note: "x".into(), items: items(3) })),
            (Form::Pie, Some(Graph::Items { note: "x".into(), items: items(7) })),
            (Form::Pie, Some(Graph::Items { note: "x".into(), items: vec![("One".into(), 1.0)] })),
            (Form::Bars, Some(Graph::None("Nothing".into()))),
            (Form::Bars, None),
        ];
        let cards: Vec<_> = graphs
            .into_iter()
            .map(|(form, graph)| Some(Card { title: "A title".into(), form, hue: Hue::Magenta, graph }))
            .collect();
        let (looks, _) = crate::style::load(std::path::Path::new("/nowhere"));
        for key in ["midnight", "slate", "vaporwave", "nyan", "doge", "lsd", "shroomz", "matrix", "disco", "derp", "arcade", "sea", "space"] {
            let look = looks.iter().find(|l| l.key == key).unwrap().clone();
            for size in [Size::new(900.0, 600.0), Size::new(60.0, 40.0)] {
                let page = paint(Wanted { size, dpi: 1.25, look: look.clone(), clear: 1.0, step: 5, cards: cards.clone() });
                assert!(page.words.iter().all(|w| w.x.is_finite() && w.y.is_finite()), "{key}");
            }
        }
    }

    /// How long a page takes in each style: `cargo test --release paint_time -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn paint_time() {
        let items: Vec<_> = (0..6).map(|i| (format!("part {i}"), (9 - i) as f64)).collect();
        let values = (0..30).map(|i| 5.0 + (i * 7 % 11) as f64).collect();
        let columns = Graph::Columns { note: "x".into(), values, ticks: Default::default() };
        let items = Graph::Items { note: "x".into(), items };
        let four = [(Form::Line, &columns), (Form::Upright, &columns), (Form::Bars, &items), (Form::Pie, &items)];
        let cards: Vec<_> = (0..9)
            .map(|i| Some(Card { title: "A title".into(), form: four[i % 4].0, hue: Hue::Cyan, graph: Some(four[i % 4].1.clone()) }))
            .collect();
        let (looks, _) = crate::style::load(std::path::Path::new("/nowhere"));
        for look in looks.iter().filter(|l| ["aide", "matrix", "shroomz", "lsd", "nyan", "derp", "sea"].contains(&l.key.as_str())) {
            let start = std::time::Instant::now();
            for _ in 0..10 {
                paint(Wanted { size: Size::new(1500.0, 800.0), dpi: 1.0, look: look.clone(), clear: 1.0, step: 0, cards: cards.clone() });
            }
            println!("{:8} {:.1} ms", look.key, start.elapsed().as_secs_f64() * 100.0);
        }
    }

    #[test]
    fn words_that_fit_stay_whole() {
        for words in ["tests", "DOCS/CHANGELOG.md", "src"] {
            assert_eq!(fit(words, width(words, 12.0), 12.0), words);
        }
        let short = fit("some/long/path/to/a/file.rs", 80.0, 12.0);
        assert!(short.starts_with('…') && short.ends_with("file.rs"), "{short}");
        assert_eq!(fit("abc", 0.0, 12.0), "…");
    }
}
