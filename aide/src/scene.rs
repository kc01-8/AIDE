//! What lives behind the graphs in some styles: a forest that grows with the project, weather that follows
//! its tests, and more that is only there for fun. Pixel art, drawn off the drawing thread, a few pictures
//! a second and only while the graphs are open.

mod games;
mod nature;
mod trips;
mod web;

use crate::steps::{Act, Step};
use crate::style::{Look, Rgb8, mix};
use iced::advanced::image::Handle;
use serde::Deserialize;
use std::time::Duration;

/// Between two pictures. Slow enough to cost little, and to stay in the background.
pub const FRAME: Duration = Duration::from_millis(125);
/// How much of it shows behind the graphs and their words.
const STRENGTH: f32 = 0.5;
/// Pictures a second, for speeds.
const RATE: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scene {
    World,
    Weather,
    Trip,
    Shrooms,
    Lava,
    Disco,
    Nyan,
    Derp,
    Arcade,
    Sea,
    Space,
}

impl Scene {
    /// What a style's file calls it.
    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// Fair until tests have run, and a rainbow the first time they pass after a storm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Weather {
    #[default]
    Fair,
    Clear,
    Storm,
    Rainbow,
}

/// The weather after all tests of the four agents. It storms for as long as those of any one fail.
pub fn weather(steps: &[Vec<Step>; 4]) -> Weather {
    let ran = steps.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |s| (s.time, i, s.act)));
    let mut ran: Vec<_> = ran.filter(|r| matches!(r.2, Act::Passed | Act::Failed)).collect();
    ran.sort_by_key(|r| r.0);
    let mut failing = [false; 4];
    ran.into_iter().fold(Weather::Fair, |now, (_, i, act)| {
        failing[i] = act == Act::Failed;
        match now {
            _ if failing.contains(&true) => Weather::Storm,
            Weather::Storm => Weather::Rainbow,
            _ => Weather::Clear,
        }
    })
}

/// Background, text, red, green, yellow, blue, magenta and cyan. The first is what `styles/weather.toml` says.
const LIGHTS: [[u32; 8]; 4] = [
    [0x15242f, 0xe9f0f5, 0xf58d88, 0x97d3a4, 0xecd28a, 0x8bbbe6, 0xcba9e3, 0x86cfd8],
    [0x0c2c47, 0xf3faff, 0xff918a, 0x94ec96, 0xffe873, 0x7ccaff, 0xe2aefa, 0x74ecf5],
    [0x14131f, 0xdfe0ec, 0xff6f77, 0x8fbf9c, 0xffe45c, 0x8093d6, 0xa98be0, 0x7fb0cc],
    [0x122a40, 0xf5fbff, 0xff8c8c, 0x8cf0a0, 0xffe680, 0x80c4ff, 0xe8a8ff, 0x7cf0f0],
];

const fn rgb(c: u32) -> Rgb8 {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// The style in this weather. One whose colours the user changed keeps them.
pub fn lit(look: &Look, weather: Weather) -> Look {
    let [fair, now] = [Weather::Fair, weather].map(|w| LIGHTS[w as usize].map(rgb));
    let same = [look.background, look.text].iter().chain(&look.hues).eq(&fair);
    if look.scene != Some(Scene::Weather) || !same {
        return look.clone();
    }
    let usual = |hues: &[Rgb8]| [hues[5], hues[4], hues[2], hues[3]];
    let agents = if look.agents == usual(&look.hues) { usual(&now[2..]) } else { look.agents };
    Look { background: now[0], text: now[1], hues: std::array::from_fn(|i| now[i + 2]), agents, ..look.clone() }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub scene: Scene,
    /// In real pixels.
    pub size: (u32, u32),
    pub dpi: f32,
    pub clear: f32,
    pub ground: Rgb8,
    pub ink: Rgb8,
    pub hues: [Rgb8; 6],
    /// Commits, and three for each finished item of the roadmap.
    pub growth: usize,
    pub weather: Weather,
    pub step: u32,
}

type Colors<'a> = &'a [(u8, u32)];
type Point = (f32, f32);
pub type Art = Vec<Vec<u8>>;

/// What the letters of a picture mean unless it says otherwise.
const PAINTS: Colors = &[
    (b'K', 0x15131c), (b'W', 0xffffff), (b'Y', 0xffe14d), (b'O', 0xff9a3c), (b'R', 0xff4d5e), (b'P', 0xff8fd0), (b'M', 0xd44dff),
    (b'V', 0x8a5cff), (b'B', 0x4d9dff), (b'C', 0x5ff0ff), (b'G', 0x62e05a), (b'D', 0x2f8f4f), (b'T', 0xa9744a), (b'S', 0xffd9a8),
    (b'E', 0x9aa3b5), (b'F', 0x565f75), (b'N', 0x2a3350),
];

/// Five by five, a number per row with the leftmost dot as the highest bit.
const LETTERS: [(u8, [u8; 5]); 40] = [
    (b'A', [14, 17, 31, 17, 17]), (b'B', [30, 17, 30, 17, 30]), (b'C', [15, 16, 16, 16, 15]), (b'D', [30, 17, 17, 17, 30]),
    (b'E', [31, 16, 30, 16, 31]), (b'F', [31, 16, 30, 16, 16]), (b'G', [15, 16, 19, 17, 15]), (b'H', [17, 17, 31, 17, 17]),
    (b'I', [14, 4, 4, 4, 14]), (b'J', [7, 2, 2, 18, 12]), (b'K', [17, 18, 28, 18, 17]), (b'L', [16, 16, 16, 16, 31]),
    (b'M', [17, 27, 21, 17, 17]), (b'N', [17, 25, 21, 19, 17]), (b'O', [14, 17, 17, 17, 14]), (b'P', [30, 17, 30, 16, 16]),
    (b'Q', [14, 17, 21, 18, 13]), (b'R', [30, 17, 30, 18, 17]), (b'S', [15, 16, 14, 1, 30]), (b'T', [31, 4, 4, 4, 4]),
    (b'U', [17, 17, 17, 17, 14]), (b'V', [17, 17, 17, 10, 4]), (b'W', [17, 17, 21, 27, 17]), (b'X', [17, 10, 4, 10, 17]),
    (b'Y', [17, 10, 4, 4, 4]), (b'Z', [31, 2, 4, 8, 31]), (b'0', [14, 19, 21, 25, 14]), (b'1', [4, 12, 4, 4, 14]),
    (b'2', [30, 1, 14, 16, 31]), (b'3', [30, 1, 14, 1, 30]), (b'4', [18, 18, 31, 2, 2]), (b'5', [31, 16, 30, 1, 30]),
    (b'6', [14, 16, 30, 17, 14]), (b'7', [31, 1, 2, 4, 4]), (b'8', [14, 17, 14, 17, 14]), (b'9', [14, 17, 15, 1, 14]),
    (b'!', [4, 4, 4, 0, 4]), (b'?', [14, 17, 6, 0, 4]), (b':', [0, 4, 0, 4, 0]), (b'.', [0, 0, 0, 0, 4]),
];

struct Canvas {
    pixels: Vec<u8>,
    /// In real pixels.
    size: (i32, i32),
    dpi: f32,
    /// In points, like everything that is drawn.
    wide: f32,
    tall: f32,
    clear: f32,
    alpha: u8,
    /// Whether what is already there shines through.
    blend: bool,
}

/// Even over 0 to 1, and always the same for the same number.
fn spread(n: usize, by: f32) -> f32 {
    (0.137 + n as f32 * by).fract()
}

/// Looks like chance, from 0 to 1.
fn chance(a: u32, b: u32) -> f32 {
    let mut n = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    (n ^ (n >> 13)) as f32 / u32::MAX as f32
}

const fn packed([r, g, b]: Rgb8) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

/// The other way round.
fn flipped(art: &[impl AsRef<[u8]>]) -> Art {
    art.iter().map(|row| row.as_ref().iter().rev().copied().collect()).collect()
}

/// A quarter turn to the right, `times` over.
fn turned(art: &[impl AsRef<[u8]>], times: u32) -> Art {
    let art: Art = art.iter().map(|row| row.as_ref().to_vec()).collect();
    (0..times % 4).fold(art, |art, _| (0..art[0].len()).map(|x| art.iter().rev().map(|row| row[x]).collect()).collect())
}

/// Puts one picture on another.
fn lay(on: &mut Art, art: &[impl AsRef<[u8]>], (x, y): (i32, i32)) {
    for (row, line) in art.iter().enumerate() {
        for (column, &letter) in line.as_ref().iter().enumerate() {
            let (x, y) = ((x + column as i32) as usize, (y + row as i32) as usize);
            if letter != b'.' && let Some(to) = on.get_mut(y).and_then(|line| line.get_mut(x)) {
                *to = letter;
            }
        }
    }
}

fn paint_of(letter: u8, colors: Colors) -> Option<Rgb8> {
    colors.iter().chain(PAINTS).find(|c| c.0 == letter).map(|c| rgb(c.1))
}

/// Each run of one letter in a row: where it begins, how long it is, and its colour.
fn runs<'a>(row: &'a [u8], colors: Colors<'a>) -> impl Iterator<Item = (usize, usize, Rgb8)> + 'a {
    let mut x = 0;
    row.chunk_by(|a, b| a == b).filter_map(move |run| {
        let from = x;
        x += run.len();
        paint_of(run[0], colors).map(|c| (from, run.len(), c))
    })
}

/// A creature that sits on the graphs themselves, at the end of a line or a bar.
pub struct Guest {
    art: Art,
    colors: Colors<'static>,
    /// The side of a letter's square at the end of a line.
    pub cell: f32,
    /// Whether it also goes on lying bars.
    pub on_bars: bool,
}

impl Guest {
    /// In letters.
    pub fn size(&self) -> (f32, f32) {
        (self.art[0].len() as f32, self.art.len() as f32)
    }

    /// Column, row, length and colour of all its pieces.
    pub fn pieces(&self) -> impl Iterator<Item = (usize, usize, usize, Rgb8)> + '_ {
        self.art.iter().enumerate().flat_map(|(y, row)| runs(row, self.colors).map(move |(x, long, c)| (x, y, long, c)))
    }
}

/// `n` tells the graphs on a page apart, so that they do not all do the same.
pub fn guest(scene: Scene, step: u32, n: usize) -> Option<Guest> {
    let at = step.wrapping_add(n as u32 * 3);
    let (art, colors, cell, on_bars): (Art, Colors, f32, bool) = match scene {
        Scene::Nyan => (web::nyan(at), web::TART_COLORS, 1.6, true),
        Scene::Derp => (web::derp(at, n), &[], 2.0, true),
        Scene::Arcade => (games::muncher(at), &[], 2.4, true),
        Scene::Sea => (games::fish(at), games::SHOALS[n % 4], 3.0, false),
        Scene::Space => (games::rocket(at), &[], 2.0, false),
        Scene::Trip => (trips::eye(at, n), trips::IRISES[n % 4], 2.6, false),
        _ => return None,
    };
    Some(Guest { art, colors, cell, on_bars })
}

impl Canvas {
    fn real(&self, v: f32) -> i32 {
        (v * self.dpi).round() as i32
    }

    fn fill(&mut self, (x, y): (i32, i32), (w, h): (i32, i32), [r, g, b]: Rgb8) {
        let (left, right) = (x.max(0), x.saturating_add(w).min(self.size.0));
        for y in y.max(0)..y.saturating_add(h).min(self.size.1) {
            let at = |x: i32| (y as usize * self.size.0 as usize + x as usize) * 4;
            if left >= right {
                continue;
            }
            let row = self.pixels[at(left)..at(right)].as_chunks_mut::<4>().0;
            if !self.blend {
                row.fill([r, g, b, self.alpha]);
                continue;
            }
            let new = f32::from(self.alpha) / 255.0;
            for pixel in row {
                let old = f32::from(pixel[3]) / 255.0 * (1.0 - new);
                let share = new / (new + old).max(0.001);
                let [r, g, b] = if old == 0.0 { [r, g, b] } else { mix([pixel[0], pixel[1], pixel[2]], [r, g, b], share) };
                *pixel = [r, g, b, ((new + old) * 255.0).round() as u8];
            }
        }
    }

    /// Leaves no gap to the next one.
    fn rect(&mut self, (x, y): Point, (w, h): Point, color: u32) {
        let (left, top) = (self.real(x), self.real(y));
        self.fill((left, top), (self.real(x + w) - left, self.real(y + h) - top), rgb(color));
    }

    /// Has `draw` show so much instead of `STRENGTH`, as light over what is there.
    fn faint(&mut self, share: f32, draw: impl FnOnce(&mut Self)) {
        let usual = std::mem::replace(&mut self.alpha, (255.0 * share * self.clear).round() as u8);
        self.blend = true;
        draw(self);
        (self.alpha, self.blend) = (usual, false);
    }

    /// `cell` is the side of a letter's square.
    fn sprite(&mut self, art: &[impl AsRef<[u8]>], at: Point, cell: f32, colors: Colors) {
        self.bent(art, at, cell, colors, 0.0);
    }

    /// Its foot stays where it is, and its top is moved by `bend`.
    fn bent(&mut self, art: &[impl AsRef<[u8]>], (x, y): Point, cell: f32, colors: Colors, bend: f32) {
        let side = self.real(cell).max(1);
        let (x, y) = (self.real(x), self.real(y));
        for (row, line) in art.iter().enumerate() {
            let high = 1.0 - row as f32 / art.len() as f32;
            let shift = self.real(bend * high.powf(1.4));
            for (from, long, color) in runs(line.as_ref(), colors) {
                self.fill((x + shift + from as i32 * side, y + row as i32 * side), (long as i32 * side, side), color);
            }
        }
    }

    /// Around a point.
    fn middle(&mut self, art: &[impl AsRef<[u8]>], (x, y): Point, cell: f32, colors: Colors) {
        let (w, h) = (art[0].as_ref().len() as f32 * cell, art.len() as f32 * cell);
        self.sprite(art, (x - w / 2.0, y - h / 2.0), cell, colors);
    }

    /// Standing on the lower edge, `along` from left to right and so much above it.
    fn stand(&mut self, art: &[impl AsRef<[u8]>], along: f32, up: f32, cell: f32, colors: Colors, bend: f32) {
        let (w, h) = (art[0].as_ref().len() as f32 * cell, art.len() as f32 * cell);
        self.bent(art, ((self.wide - w) * along, self.tall - h - up), cell, colors, bend);
    }

    /// Where something so wide is that goes from one side to the other in so many seconds, and in again.
    fn pass(&self, t: f32, seconds: f32, from: f32, wide: f32) -> f32 {
        (t / seconds + from).rem_euclid(1.0) * (self.wide + wide) - wide
    }

    fn disc(&mut self, (x, y): Point, reach: f32, cell: f32, color: u32) {
        self.shape((x, y), reach, cell, |far, _| (far < 1.0).then_some(color));
    }

    /// Asks for the colour of each cell around a point, by its distance as a share of `reach` and its angle.
    fn shape(&mut self, (x, y): Point, reach: f32, cell: f32, color: impl Fn(f32, f32) -> Option<u32>) {
        let count = (reach / cell).ceil() as i32;
        for row in -count..count {
            for column in -count..count {
                let (dx, dy) = ((column as f32 + 0.5) * cell, (row as f32 + 0.5) * cell);
                if let Some(c) = color(dx.hypot(dy) / reach, dy.atan2(dx)) {
                    self.rect((x + column as f32 * cell, y + row as f32 * cell), (cell, cell), c);
                }
            }
        }
    }

    /// Words in capitals. `color` is asked for each letter, and where it goes up or down to.
    fn words(&mut self, words: &str, (x, y): Point, cell: f32, each: impl Fn(usize) -> (u32, f32)) {
        for (i, letter) in words.bytes().enumerate() {
            let Some((_, rows)) = LETTERS.iter().find(|l| l.0 == letter) else { continue };
            let (color, up) = each(i);
            let (x, y) = (x + i as f32 * 6.0 * cell, y - up);
            for (row, bits) in rows.iter().enumerate() {
                for column in (0..5).filter(|c| bits & (16 >> c) != 0) {
                    self.rect((x + column as f32 * cell, y + row as f32 * cell), (cell, cell), color);
                }
            }
        }
    }

    /// Small dots that hang in the air, each on a way of its own, going up (or down) at so many points a second.
    fn motes(&mut self, count: usize, t: f32, speed: f32, sizes: Point, colors: &[u32]) {
        for n in 0..count {
            let way = self.tall + 20.0;
            let pace = speed * (0.6 + 0.8 * spread(n, 0.29));
            let y = (spread(n, 0.618_034) * way - t * pace).rem_euclid(way) - 10.0;
            let x = spread(n, 0.754_878) * self.wide + 14.0 * (t * 0.9 + n as f32 * 1.7).sin();
            let side = sizes.0 + (sizes.1 - sizes.0) * spread(n, 0.381);
            self.rect((x, y), (side, side), colors[n % colors.len()]);
        }
    }
}

fn draw(wanted: &Wanted) -> Canvas {
    let size = (wanted.size.0.max(1), wanted.size.1.max(1));
    let mut canvas = Canvas {
        pixels: vec![0; size.0 as usize * size.1 as usize * 4],
        size: (size.0 as i32, size.1 as i32),
        dpi: wanted.dpi,
        wide: size.0 as f32 / wanted.dpi,
        tall: size.1 as f32 / wanted.dpi,
        clear: wanted.clear,
        alpha: (255.0 * STRENGTH * wanted.clear).round() as u8,
        blend: false,
    };
    let (c, t) = (&mut canvas, wanted.step as f32 / RATE);
    match wanted.scene {
        Scene::World => c.world(wanted.growth, wanted.step, t),
        Scene::Weather => c.weather(wanted, t),
        Scene::Trip => c.trip(wanted, t),
        Scene::Shrooms => c.shrooms(wanted, t),
        Scene::Lava => c.lava(wanted, t),
        Scene::Disco => c.disco(wanted, t),
        Scene::Nyan => c.nyan(wanted.step, t),
        Scene::Derp => c.derp(wanted, t),
        Scene::Arcade => c.arcade(wanted, t),
        Scene::Sea => c.sea(wanted.step, t),
        Scene::Space => c.space(wanted, t),
    }
    canvas
}

pub fn paint(wanted: &Wanted) -> Handle {
    let canvas = draw(wanted);
    Handle::from_rgba(canvas.size.0 as u32, canvas.size.1 as u32, canvas.pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(time: i64, act: Act) -> Step {
        Step { time, words: String::new(), act }
    }

    #[test]
    fn the_weather_follows_the_tests_of_all_agents() {
        use Act::{Edit, Failed, Passed};
        let after = |a: &[(i64, Act)], b: &[(i64, Act)]| {
            let all = |s: &[(i64, Act)]| s.iter().map(|s| step(s.0, s.1)).collect::<Vec<_>>();
            weather(&[all(a), all(b), vec![], vec![]])
        };
        assert_eq!(after(&[(1, Edit)], &[]), Weather::Fair);
        assert_eq!(after(&[(1, Passed)], &[]), Weather::Clear);
        assert_eq!(after(&[(1, Failed), (2, Edit)], &[]), Weather::Storm);
        assert_eq!(after(&[(1, Failed), (2, Passed)], &[]), Weather::Rainbow);
        assert_eq!(after(&[(1, Failed), (2, Passed), (3, Passed)], &[]), Weather::Clear);
        assert_eq!(after(&[(1, Failed), (4, Passed)], &[(2, Passed)]), Weather::Rainbow);
        assert_eq!(after(&[(1, Failed)], &[(2, Passed)]), Weather::Storm, "one still fails");
    }

    #[test]
    fn the_style_changes_with_the_weather_unless_its_colours_are_the_users() {
        let (looks, _) = crate::style::load(std::path::Path::new("/nowhere"));
        let fair = looks.iter().find(|l| l.key == "weather").unwrap();
        assert_eq!(lit(fair, Weather::Fair), *fair, "LIGHTS and the file agree");
        let storm = lit(fair, Weather::Storm);
        assert_eq!((storm.background, storm.agents[0]), (rgb(0x14131f), rgb(0x7fb0cc)));
        let own = Look { text: [255; 3], ..fair.clone() };
        assert_eq!(lit(&own, Weather::Storm), own);
        assert_eq!(lit(&looks[0], Weather::Storm), looks[0]);
    }

    fn wanted(scene: Scene) -> Wanted {
        let (size, hues) = ((900, 600), [[255, 90, 90], [90, 230, 120], [255, 230, 110], [90, 150, 255], [230, 110, 220], [90, 230, 240]]);
        Wanted { scene, size, dpi: 1.0, clear: 1.0, ground: [0; 3], ink: [255; 3], hues, growth: 0, weather: Weather::Fair, step: 0 }
    }

    const ALL: [Scene; 11] = {
        use Scene::*;
        [World, Weather, Trip, Shrooms, Lava, Disco, Nyan, Derp, Arcade, Sea, Space]
    };

    #[test]
    fn scenes_grow_and_move_at_any_size() {
        let base = wanted(Scene::World);
        let filled = |w: &Wanted| draw(w).pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        let grown = [0, 5, 20, 60, 200].map(|growth| filled(&Wanted { growth, ..base.clone() }));
        assert!(grown.is_sorted() && grown[0] < grown[4], "{grown:?}");
        let skies = [Weather::Fair, Weather::Clear, Weather::Storm, Weather::Rainbow].map(|weather| Wanted { weather, ..wanted(Scene::Weather) });
        for scene in ALL.map(wanted).into_iter().chain(skies) {
            assert!(draw(&scene).pixels != draw(&Wanted { step: 4, ..scene.clone() }).pixels, "{scene:?}");
            for size in [(0, 0), (1, 1), (40, 900), (900, 40)] {
                for step in [0, 777, u32::MAX] {
                    paint(&Wanted { size, step, growth: 500, ..scene.clone() });
                }
            }
        }
    }

    /// Its rows are as long as each other, or it would be drawn askew.
    #[test]
    fn creatures_are_whole() {
        for scene in ALL {
            for (step, n) in (0..40).flat_map(|s| (0..4).map(move |n| (s, n))) {
                if let Some(guest) = guest(scene, step, n) {
                    assert!(guest.art.iter().all(|row| row.len() == guest.art[0].len()), "{scene:?}");
                }
            }
        }
    }

    /// Pictures of all scenes, and how long each takes: `SCENES=FOLDER cargo test --release scene_time -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn scene_time() {
        let (looks, _) = crate::style::load(std::path::Path::new("/nowhere"));
        for look in looks.iter().filter(|l| l.scene.is_some()) {
            let skies: &[Weather] = if look.scene == Some(Scene::Weather) { &[Weather::Fair, Weather::Clear, Weather::Storm, Weather::Rainbow] } else { &[Weather::Fair] };
            for &weather in skies {
                let lit = lit(look, weather);
                let base = Wanted {
                    size: (1500, 800), ground: lit.background, ink: lit.text, hues: lit.hues, growth: 220, weather, ..wanted(lit.scene.unwrap())
                };
                let start = std::time::Instant::now();
                (0..16).for_each(|i| drop(draw(&Wanted { step: 400 + i, ..base.clone() })));
                println!("{:10} {weather:?} {:.1} ms", look.key, start.elapsed().as_secs_f64() * 1000.0 / 16.0);
                let Ok(folder) = std::env::var("SCENES") else { continue };
                for step in [90, 450] {
                    let canvas = draw(&Wanted { step, ..base.clone() });
                    let mut map = tiny_skia::Pixmap::new(1500, 800).unwrap();
                    for (to, from) in map.pixels_mut().iter_mut().zip(canvas.pixels.as_chunks::<4>().0) {
                        let [r, g, b] = mix(lit.background, [from[0], from[1], from[2]], f32::from(from[3]) / 255.0);
                        *to = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, 255).unwrap();
                    }
                    map.save_png(format!("{folder}/{}-{weather:?}-{step}.png", look.key)).unwrap();
                }
            }
        }
    }
}
