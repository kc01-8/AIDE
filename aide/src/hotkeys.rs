//! The overlay that writes each key over the part of the window it belongs to, in block letters
//! that grow and shrink with the window.

use crate::agent;
use crate::keys::{self, Act};
use crate::style;
use crate::places::{self, Extras, Page, Places};
use iced::advanced::image::Handle;
use iced::{Color, Rectangle, Size};

const DARK: Color = Color::from_rgba8(5, 6, 11, 0.8);

/// Words over one part of the window: the key large, what it does below it.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub over: Rectangle,
    pub key: String,
    pub does: String,
    pub color: Color,
}

pub struct Now {
    pub open: [bool; 4],
    pub extras: Extras,
}

pub fn labels(size: Size, places: &Places, now: &Now) -> Vec<Label> {
    let (ink, accent) = (style::ink(), style::accent());
    let of = |act| {
        let words = keys::now().of(act).words().to_uppercase();
        let arrows = [("UP", "↑"), ("DOWN", "↓"), ("LEFT", "←"), ("RIGHT", "→")];
        let (mods, key) = words.rsplit_once('+').unwrap_or(("", &words));
        let key = arrows.iter().find(|a| a.0 == key).map_or(key, |a| a.1);
        format!("{mods}+{key}")
    };
    let label = |over, key: &str, does: &str, color| Label { over, key: key.into(), does: does.into(), color };
    // With a full-screen timeline, the keys are where its parts are otherwise.
    let usual = places::arrange(size, now.open, None, Extras { timeline: false, ..now.extras });
    let places = if places.tall { &usual } else { places };
    // Each open agent has the first corner of its place, and the closed ones those left over.
    let within = |open| places::arrange(size, open, None, Extras { page: None, timeline: false, ..now.extras }).corners;
    let (quarters, own) = (within([true; 4]), within(now.open));
    let mut free = vec![0, 1, 2, 3];
    let mut corners = [Rectangle::default(); 4];
    let (open, closed): (Vec<_>, Vec<_>) = (0..4).partition(|&i| now.open[i]);
    for i in open.into_iter().chain(closed) {
        let at = free.iter().position(|&q: &usize| !now.open[i] || own[i].contains(quarters[q].center()));
        corners[i] = quarters[free.remove(at.unwrap_or(0))];
    }
    let mut all: Vec<_> = (0..4)
        .map(|i| {
            let name = agent::name(i).to_uppercase();
            // Not every letter there is has blocks.
            let name = if name.chars().all(|c| letter(c) != [0; 7]) { name } else { format!("AGENT {}", i + 1) };
            let does = if now.open[i] { name } else { format!("OPEN {name}") };
            label(corners[i], &of(Act::Agent(i)), &does, agent::color(i))
        })
        .collect();
    all.push(label(places.prompt, &of(Act::Prompt), "MASTER PROMPT", accent));
    all.push(label(places.timeline, &of(Act::Timeline), "TIMELINE", accent));
    let bar = Rectangle { width: places.bar.width * 0.5, ..places.bar };
    let both = |a, b| {
        let (a, b): (String, String) = (of(a), of(b));
        // "ALT+← →" rather than Alt twice.
        match (a.rsplit_once('+'), b.rsplit_once('+')) {
            (Some((m, _)), Some((n, key))) if m == n => format!("{a} {key}"),
            _ => format!("{a} {b}"),
        }
    };
    all.push(label(bar, &both(Act::Workspace(0), Act::Workspace(1)), "WORKSPACE", ink));
    all.push(label(Rectangle { x: bar.x + bar.width, ..bar }, &of(Act::StopAll), "STOP ALL", ink));
    let (key, does) = match now.extras.page {
        Some(Page::Graphs) => ("1-9".into(), "CHOOSE A GRAPH   0 RESET   ← BACK"),
        _ => (of(Act::Graphs), "GRAPHS   SAME KEY AGAIN: FULL SCREEN"),
    };
    all.push(label(places.usage, &key, does, ink));
    let work = places.workspace;
    // Between the upper and the lower agents.
    let band = Rectangle { y: work.center_y() - work.height * 0.035, height: work.height * 0.07, ..work };
    all.push(label(Rectangle { x: work.center_x() - work.width * 0.18, width: work.width * 0.36, ..band }, &of(Act::Keys), "CLOSE", ink));
    let count = format!("{} {}", of(Act::More), of(Act::Fewer));
    all.push(label(Rectangle { width: work.width * 0.3, ..band }, &count, "AGENTS", ink));
    let low = Rectangle { x: work.x + work.width * 0.25, y: work.y + work.height * 0.92, width: work.width * 0.5, height: work.height * 0.07 };
    all.push(label(low, &both(Act::File, Act::Folder), "ACTIVE FILE   ITS FOLDER", ink));
    all.push(label(Rectangle { y: work.y + work.height * 0.85, ..low }, &of(Act::Images), "REFERENCE IMAGES", ink));
    if places.panel.width > 0.0 {
        all.push(label(places.panel, &of(Act::Roadmap), "HIDE CHANGELOG", ink));
    } else {
        let side = Rectangle { x: work.x + work.width * 0.7, width: work.width * 0.3, ..band };
        all.push(label(side, &of(Act::Roadmap), "SHOW CHANGELOG", ink));
    }
    all.retain(|l| l.over.width > 0.0 && l.over.height > 0.0);
    all
}

/// Width of a word in blocks. A letter is 5 wide and 7 high, with one block between letters.
fn blocks(words: &str) -> usize {
    (words.chars().count() * 6).saturating_sub(1)
}

/// Words, left, top and the size of a block, all in real pixels.
type Line<'a> = (&'a str, f32, f32, f32);

/// Fits a label in its place: on one line where that is low, else with the key above.
fn fit(l: &Label, dpi: f32) -> [Line<'_>; 2] {
    let (w, h) = (l.over.width * dpi, l.over.height * dpi);
    let (cx, cy) = (l.over.center_x() * dpi, l.over.center_y() * dpi);
    // A third of what would fit, but never too small to read.
    let block = |wide: usize, w: f32, h: f32| {
        let most = (w / wide as f32).min(h / 7.0).floor().max(1.0);
        (most / 3.0).round().max((2.0 * dpi).round()).min(most)
    };
    let (key, does) = (blocks(&l.key) as f32, blocks(&l.does) as f32);
    if h < w / 6.0 && h < 100.0 * dpi {
        let b = block(blocks(&l.key) + 12 + blocks(&l.does), w * 0.94, h * 0.6);
        let left = (cx - (key + 12.0 + does) * b / 2.0).floor();
        let top = (cy - 3.5 * b).floor();
        return [(&l.key, left, top, b), (&l.does, left + (key + 12.0) * b, top, b)];
    }
    let large = block(blocks(&l.key), w * 0.6, h * 0.3);
    let small = block(blocks(&l.does), w * 0.8, h * 0.12).min(large);
    let top = (cy - (7.0 * large + 5.0 * small + 7.0 * small) / 2.0).floor();
    [
        (&l.key, (cx - key * large / 2.0).floor(), top, large),
        (&l.does, (cx - does * small / 2.0).floor(), top + 7.0 * large + 5.0 * small, small),
    ]
}

/// The whole overlay as one picture, because hundreds of small shapes that change together take the
/// renderer seconds: see the first quirk in ARCHITECTURE section 7.
pub fn paint(size: Size, work: Rectangle, labels: &[Label], dpi: f32) -> Handle {
    let (w, h) = ((size.width * dpi).round().max(1.0) as usize, (size.height * dpi).round().max(1.0) as usize);
    let mut picture = Picture { pixels: DARK.into_rgba8().repeat(w * h), w, h };
    for l in labels {
        let [key, does] = fit(l, dpi);
        // On one line it is over a row of text, which would show between the letters.
        if key.2 == does.2 {
            let around = 3.0 * key.3;
            let right = does.1 + blocks(does.0) as f32 * does.3 + around;
            let back = Color { a: 0.95, ..DARK };
            picture.fill(key.1 - around, key.2 - around / 2.0, right, key.2 + 7.0 * key.3 + around / 2.0, back);
        }
        picture.write(key, l.color);
        picture.write(does, style::ink().scale_alpha(l.color.a * 0.85));
    }
    let (left, top, side) = logo_place(work, dpi);
    if side >= 24 && let Some(logo) = crate::icon::picture(side) {
        picture.place(&logo, left, top);
    }
    Handle::from_rgba(w as u32, h as u32, picture.pixels)
}

/// The app's logo, as it is, in the free space between the two upper agents. Returns its left and
/// top and its size in real pixels.
fn logo_place(work: Rectangle, dpi: f32) -> (usize, usize, u32) {
    let side = (work.height * 0.22).min(work.width * 0.14) * dpi;
    let left = work.center_x() * dpi - side / 2.0;
    ((left.max(0.0)) as usize, ((work.y + work.height * 0.03) * dpi) as usize, side as u32)
}

struct Picture {
    pixels: Vec<u8>,
    w: usize,
    h: usize,
}

impl Picture {
    fn fill(&mut self, left: f32, top: f32, right: f32, bottom: f32, color: Color) {
        let within = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let (x0, x1) = (within(left, self.w), within(right, self.w));
        for y in within(top, self.h)..within(bottom, self.h) {
            let row = &mut self.pixels[(y * self.w + x0) * 4..(y * self.w + x1.max(x0)) * 4];
            row.as_chunks_mut().0.iter_mut().for_each(|pixel| *pixel = color.into_rgba8());
        }
    }

    fn place(&mut self, logo: &image::RgbaImage, left: usize, top: usize) {
        for (x, y, from) in logo.enumerate_pixels() {
            let (x, y) = (left + x as usize, top + y as usize);
            if x >= self.w || y >= self.h {
                continue;
            }
            let to = &mut self.pixels[(y * self.w + x) * 4..][..4];
            let (a, b) = (from[3] as f32 / 255.0, to[3] as f32 / 255.0);
            let all = a + b * (1.0 - a);
            for c in 0..3 {
                to[c] = ((from[c] as f32 * a + to[c] as f32 * b * (1.0 - a)) / all.max(0.001)).round() as u8;
            }
            to[3] = (all * 255.0).round() as u8;
        }
    }

    fn write(&mut self, (words, left, top, block): Line, color: Color) {
        // Solid, because a pixel holds one colour: a faint letter is a darker one.
        let mix = |c: f32, dark: f32| c * color.a + dark * (1.0 - color.a);
        let color = Color::from_rgb(mix(color.r, DARK.r), mix(color.g, DARK.g), mix(color.b, DARK.b));
        for (n, c) in words.chars().enumerate() {
            for (y, row) in letter(c).into_iter().enumerate() {
                for x in (0..5).filter(|x| row >> (4 - x) & 1 == 1) {
                    let (x, y) = (left + (n * 6 + x) as f32 * block, top + y as f32 * block);
                    self.fill(x, y, x + block, y + block, color);
                }
            }
        }
    }
}

/// Seven rows of five blocks. A letter we do not have is empty.
fn letter(c: char) -> [u8; 7] {
    match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01111, 0b10000, 0b10000, 0b10011, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
        'J' => [0b00111, 0b00001, 0b00001, 0b00001, 0b10001, 0b10001, 0b01110],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10101, 0b10011, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
        '2' => [0b11110, 0b00001, 0b00001, 0b01110, 0b10000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b10001, 0b10001, 0b10001, 0b11111, 0b00001, 0b00001, 0b00001],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b00100, 0b00100, 0b00100],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '~' => [0b00000, 0b00000, 0b01001, 0b10101, 0b10010, 0b00000, 0b00000],
        '\'' => [0b00100, 0b00100, 0b01000, 0b00000, 0b00000, 0b00000, 0b00000],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110, 0b01100],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '↑' => [0b00100, 0b01110, 0b10101, 0b00100, 0b00100, 0b00100, 0b00100],
        '↓' => [0b00100, 0b00100, 0b00100, 0b00100, 0b10101, 0b01110, 0b00100],
        '←' => [0b00000, 0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0b00000],
        '→' => [0b00000, 0b00100, 0b00010, 0b11111, 0b00010, 0b00100, 0b00000],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(size: Size, now: &Now) -> Vec<Label> {
        let places = places::arrange(size, now.open, None, now.extras);
        labels(size, &places, now)
    }

    #[test]
    fn every_label_can_be_written_and_stays_in_its_place() {
        for (w, h) in [(2560.0, 1440.0), (1600.0, 1000.0), (1000.0, 700.0)] {
            for n in 0..16 {
                let extras = Extras { panel: n & 1 == 1, page: (n & 2 == 2).then_some(Page::Graphs), timeline: n & 8 == 8, ..Extras::default() };
                let now = Now { open: [true, n & 4 == 4, false, true], extras };
                for l in all(Size::new(w, h), &now) {
                    for (words, x, y, block) in fit(&l, 1.0) {
                        assert!(words.chars().all(|c| c == ' ' || letter(c) != [0; 7]), "{words}");
                        let right = x + blocks(words) as f32 * block;
                        let inside = x >= l.over.x && right <= l.over.x + l.over.width + 1.0;
                        assert!(inside && y >= l.over.y && y + 7.0 * block <= l.over.y + l.over.height, "{w} {l:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn keys_are_over_the_agents_they_belong_to() {
        use places::{Layout, Shape};
        for shape in [Shape::Portrait, Shape::Landscape] {
            for n in 0..16 {
                let open = std::array::from_fn(|i| n >> i & 1 == 1);
                let extras = Extras { layout: Layout { two: shape, three: shape }, ..Extras::default() };
                let size = Size::new(1600.0, 1000.0);
                let places = places::arrange(size, open, None, extras);
                let all = labels(size, &places, &Now { open, extras });
                for i in 0..4 {
                    assert!(!open[i] || places.corners[i].contains(all[i].over.center()), "{open:?} {i}");
                    assert!((0..i).all(|k| all[k].over != all[i].over), "{open:?} {i}");
                }
            }
        }
    }

    #[test]
    fn letters_grow_with_the_window() {
        let now = Now { open: [true; 4], extras: Extras::default() };
        let block = |w, h| fit(&all(Size::new(w, h), &now)[0], 1.0)[0].3;
        assert!(block(2560.0, 1440.0) > block(1600.0, 1000.0) && block(1600.0, 1000.0) > block(800.0, 600.0));
    }
}
