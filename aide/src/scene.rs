//! What stands behind the graphs in some styles: a forest that grows with the project, and weather that
//! follows its tests. Ported from Claude Customizer. Blocks of a few points each, drawn off the drawing
//! thread, a few pictures a second and only while the graphs are open.

use crate::steps::{Act, Step};
use crate::style::{Look, Rgb8, mix};
use iced::advanced::image::Handle;
use serde::Deserialize;
use std::time::Duration;

/// Between two pictures. Slow enough to cost little, and to stay in the background.
pub const FRAME: Duration = Duration::from_millis(250);
/// A block's side in points.
const BLOCK: f32 = 7.0;
/// How much of it shows behind the graphs and their words.
const STRENGTH: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scene {
    World,
    Weather,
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
    pub sun: Rgb8,
    /// Commits, and three for each finished item of the roadmap.
    pub growth: usize,
    pub weather: Weather,
    pub step: u32,
}

type Colors<'a> = &'a [(u8, u32)];
const SOIL: Colors = &[
    (b'G', 0x3f8f4f), (b'L', 0x62b35f), (b'D', 0x2a6640), (b'T', 0x7a5534), (b'S', 0x5a3d26), (b'F', 0xff8fb8), (b'Y', 0xffd95e),
    (b'W', 0xf1e7d6), (b'B', 0xa9744a), (b'R', 0xb5524a), (b'P', 0xffb3d1), (b'V', 0xcfe3c8), (b'O', 0xe8ff7a), (b'M', 0x7fae6a),
];
const AUTUMN: Colors = &[(b'G', 0xa8722e), (b'L', 0xd19a3d), (b'D', 0x7a4a24)];
const PINK: Colors = &[(b'G', 0xb9688f), (b'L', 0xe597b6), (b'D', 0x8a4a6e)];
const PETALS: [Colors; 4] = [&[(b'F', 0xff8fb8)], &[(b'F', 0xffb35c)], &[(b'F', 0xb79bff)], &[(b'F', 0xff7f7f)]];

const SEED: &[&str] = &[".....", ".SSS."];
const SPROUT: &[&str] = &[".L.L.", "..G..", "..G..", ".SSS."];
const SAPLING: &[&str] = &["..L..", ".LGL.", "LGGGL", ".GGG.", "..T..", "..T.."];
const YOUNG: &[&str] = &["...L...", "..LLG..", ".LLGGG.", "LLGGGGD", ".GGGGD.", "...T...", "...T...", "..TTS.."];
const OAK: &[&str] = &[
    "....LLL....", "..LLLLGGG..", ".LLLLGGGGG.", "LLLGGGGGGGD", "LLGGGGGGGDD", ".GGGGGGGDD.", "..GGGGDDD..", "....TTS....", "....TTS....",
    "....TTS....", "....TTS....", "...TTTSS...",
];
const PINE: &[&str] = &[
    "....L....", "...LGD...", "...LGD...", "..LLGGD..", "...LGD...", "..LLGGD..", ".LLGGGDD.", "..LLGGD..", ".LLGGGDD.", "LLLGGGDDD", "....T....",
    "....T....", "...TTS...", ".........",
];
const FLOWER: &[&str] = &[".F.", "FYF", ".F.", ".G.", ".G.", ".G."];
const DEER: &[&str] = &[
    "B.B.......", ".BB.......", ".BBB......", "..BBBBBBB.", "...BBBBBBB", "...BBBBBB.", "...B.B.B.B", "...B.B.B.B",
];
const HUT: &[&str] = &[
    "....RR......", "...RRRRRR...", "..RRRRRRRR..", ".RRRRRRRRRR.", "..WWWWWWWW..", "..WYYWWTTW..", "..WYYWWTTW..", "..WWWWWWTT..",
];
const BUTTERFLY: [&[&str]; 2] = [&["P.P", ".P.", "P.P"], &[".P.", ".P.", ".P."]];
const BIRDS: [&[&str]; 2] = [&["V.V...", ".V.V.V", "....V."], &["......", "VVVV.V", "...VVV"]];

const SUN: &[&str] = &[
    "......R......", "..R...R...R..", "...R.....R...", ".....YYY.....", "....YYYYY....", "...YYYYYYY...", "RR.YYYYYYY.RR", "...YYYYYYY...",
    "....YYYYY....", ".....YYY.....", "...R.....R...", "..R...R...R..", "......R......",
];
const CLOUD: &[&str] = &[
    "......CCCC......", "...CCCCCCCCC....", "..CCCCCCCCCCCC..", ".CCCCCCCCCCCCCC.", "CCCCCCCCCCCCCCCC", ".DDDDDDDDDDDDDD.",
];
const WISP: &[&str] = &["...CCCC...", ".CCCCCCCC.", "CCCCCCCCCC", ".DDDDDDDD."];
const BOLT: &[&str] = &["....YY", "...YY.", "..YY..", ".YYYYY", "...YY.", "..YY..", ".YY...", ".Y...."];

struct Canvas {
    pixels: Vec<u8>,
    size: (i32, i32),
    block: i32,
    alpha: u8,
}

/// Even over 0 to 1, and always the same for the same number.
fn spread(n: usize, by: f32) -> f32 {
    (0.137 + n as f32 * by).fract()
}

impl Canvas {
    fn fill(&mut self, (x, y): (i32, i32), (w, h): (i32, i32), [r, g, b]: Rgb8) {
        let (left, right) = (x.max(0), (x + w).min(self.size.0));
        for y in y.max(0)..(y + h).min(self.size.1) {
            let at = |x: i32| (y as usize * self.size.0 as usize + x as usize) * 4;
            if left < right {
                self.pixels[at(left)..at(right)].as_chunks_mut::<4>().0.fill([r, g, b, self.alpha]);
            }
        }
    }

    /// Letters are colours: those given first, then those of the forest.
    fn stamp(&mut self, art: &[&str], (x, y): (i32, i32), colors: Colors, small: i32) {
        let block = (self.block / small).max(1);
        for (row, line) in art.iter().enumerate() {
            for (column, letter) in line.bytes().enumerate() {
                if let Some(c) = colors.iter().chain(SOIL).find(|c| c.0 == letter) {
                    self.fill((x + column as i32 * block, y + row as i32 * block), (block, block), rgb(c.1));
                }
            }
        }
    }

    fn wide(&self, art: &[&str]) -> i32 {
        art[0].len() as i32 * self.block
    }

    /// On the ground, `along` from left to right and so many blocks up.
    fn stand(&mut self, art: &[&str], along: f32, up: i32, colors: Colors) {
        let x = ((self.size.0 - self.wide(art)) as f32 * along) as i32;
        self.stamp(art, (x, self.size.1 - (art.len() as i32 + up) * self.block), colors, 1);
    }

    /// In the sky, at a share of the way across and down.
    fn hang(&mut self, art: &[&str], (x, y): (f32, f32), colors: Colors) {
        let room = (self.size.0 - self.wide(art), self.size.1 - art.len() as i32 * self.block);
        self.stamp(art, ((room.0 as f32 * x) as i32, (room.1 as f32 * y) as i32), colors, 1);
    }

    /// From one side to the other and in again. `speed` is in blocks per picture.
    fn drift(&mut self, art: &[&str], from: f32, down: f32, speed: f32, step: u32, colors: Colors, small: i32) {
        let wide = self.wide(art) / small;
        let way = (self.size.0 + wide) as f32;
        let x = (way * from + step as f32 * speed * self.block as f32).rem_euclid(way) as i32 - wide;
        self.stamp(art, (x, (self.size.1 as f32 * down) as i32), colors, small);
    }

    /// Here and there around a place that itself moves slowly.
    fn roam(&mut self, art: &[&str], n: usize, step: u32, colors: Colors, small: i32) {
        let (t, n) = (step as f32 / 14.0, n as f32);
        let x = 0.5 + 0.34 * (t * 0.31 + n * 2.4).sin() + 0.08 * (t * 1.3 + n).sin();
        let y = 0.62 + 0.2 * (t * 0.43 + n * 1.7).cos() + 0.05 * (t * 1.9 + n * 3.0).sin();
        self.stamp(art, ((self.size.0 as f32 * x) as i32, (self.size.1 as f32 * y) as i32), colors, small);
    }

    /// A bare field at first, a forest with animals once much has been done.
    fn world(&mut self, growth: usize, step: u32) {
        let frame = step as usize % 2;
        if growth >= 100 {
            for n in 0..6 {
                if !(step as usize + n * 3).is_multiple_of(5) {
                    self.roam(&["O"], n + 1, step, &[], 2);
                }
            }
        }
        if growth >= 30 {
            self.drift(BIRDS[frame], 0.2, 0.09, 0.75, step, &[], 2);
        }
        (0..5).for_each(|n| self.drift(&["M"], spread(n, 0.381), 0.55 + 0.4 * spread(n, 0.618), 0.12, step, &[], 3));

        // What comes later stands further back, and small plants in front of trees.
        let sown = |n: usize| (n as f32).powf(1.7).round() as usize;
        let plants: Vec<_> = (0..16).filter(|n| sown(*n) <= growth).rev().collect();
        for grown in [true, false] {
            for &n in &plants {
                let age = growth - sown(n);
                if (age >= 24) != grown {
                    continue;
                }
                let tree = if n % 4 == 2 { PINE } else { OAK };
                let art = match age {
                    0 => SEED,
                    1..4 => SPROUT,
                    4..10 => SAPLING,
                    10..24 => YOUNG,
                    _ => tree,
                };
                let colors = match n % 7 {
                    4 if grown && tree == OAK => PINK,
                    6 if grown && tree == OAK => AUTUMN,
                    _ => &[],
                };
                self.stand(art, (0.31 + n as f32 * 0.618_034).fract(), n as i32 % 3, colors);
            }
        }
        if growth >= 150 {
            self.stand(HUT, 0.86, 0, &[]);
        }
        if growth >= 60 {
            self.stand(DEER, 0.44, 0, &[]);
        }
        for n in 0..(growth / 6).min(9) {
            self.stand(FLOWER, (0.12 + n as f32 * 0.754_878).fract(), 0, PETALS[n % 4]);
        }
        if growth >= 12 {
            self.roam(BUTTERFLY[frame], 0, step, &[], 2);
        }
    }

    fn weather(&mut self, wanted: &Wanted) {
        let Wanted { weather, step, ground, ink, sun, .. } = *wanted;
        let packed = |[r, g, b]: Rgb8| u32::from_be_bytes([0, r, g, b]);
        // Shares are of the full colour, which `STRENGTH` then halves.
        let clouds = |share: f32| [(b'C', packed(mix(ground, ink, share))), (b'D', packed(mix(ground, ink, share * 0.6)))];
        let shine = |share: f32| [(b'Y', packed(mix(ground, sun, share))), (b'R', packed(mix(ground, sun, share * 0.6)))];
        let high = (0.70, 0.12);
        match weather {
            Weather::Fair => {
                self.hang(SUN, high, &shine(0.6));
                self.drift(CLOUD, 0.8, 0.3, 0.12, step, &clouds(0.3), 1);
                self.drift(WISP, 0.45, 0.62, 0.3, step, &clouds(0.36), 1);
                self.drift(CLOUD, 0.25, 0.12, 0.2, step, &clouds(0.42), 1);
            }
            Weather::Clear => {
                self.hang(SUN, high, &shine(1.0));
                self.drift(BIRDS[step as usize % 2], 0.3, 0.1, 0.75, step, &[(b'V', 0xffd9b0)], 2);
                self.drift(WISP, 0.35, 0.5, 0.2, step, &clouds(0.36), 1);
            }
            Weather::Rainbow => {
                self.rainbow();
                self.hang(SUN, high, &shine(1.0));
                self.drift(BIRDS[step as usize % 2], 0.3, 0.1, 0.75, step, &[(b'V', 0xffd9b0)], 2);
                self.drift(WISP, 0.55, 0.5, 0.2, step, &clouds(0.42), 1);
            }
            Weather::Storm => {
                let (thin, long) = ((self.block / 4).max(1), self.block * 2);
                let way = (self.size.1 + long) as f32;
                let drops = self.size.0 as usize / self.block as usize;
                for n in 0..drops {
                    let fall = spread(n, 0.618_034) * way + step as f32 * (3.0 + spread(n, 0.29) * 2.0) * self.block as f32;
                    let at = ((spread(n, 0.754_878) * self.size.0 as f32) as i32, fall.rem_euclid(way) as i32 - long);
                    self.fill(at, (thin, long), rgb(if n % 2 == 0 { 0x7d92d8 } else { 0x5f74b8 }));
                }
                self.drift(CLOUD, 0.5, 0.2, 0.37, step, &clouds(0.36), 1);
                for (x, y, due, share) in [(0.27, 0.05, 0, 0.5), (0.70, 0.1, 11, 0.42)] {
                    if (step + due) % 28 < 2 {
                        self.hang(BOLT, (x, y + 0.1), &[(b'Y', 0xfff27a)]);
                    }
                    self.hang(CLOUD, (x - 0.01, y), &clouds(share));
                }
            }
        }
    }

    /// Half a ring for each colour, the outermost first.
    fn rainbow(&mut self) {
        const REACH: i32 = 22;
        const RINGS: [u32; 6] = [0xc9484f, 0xcc7a3c, 0xccb84a, 0x4fae62, 0x4a86cc, 0x8a5fc4];
        let block = self.block;
        let corner = (((self.size.0 - REACH * 2 * block) as f32 * 0.2) as i32, ((self.size.1 - REACH * block) as f32 * 0.3) as i32);
        for y in 0..REACH {
            for x in 0..REACH * 2 {
                let far = ((x - REACH) as f32 + 0.5).hypot((REACH - y) as f32 - 0.5);
                let ring = ((REACH as f32 - far) / 1.6).floor();
                if let Some(c) = RINGS.get(ring as usize).filter(|_| ring >= 0.0) {
                    self.fill((corner.0 + x * block, corner.1 + y * block), (block, block), rgb(*c));
                }
            }
        }
    }
}

fn draw(wanted: &Wanted) -> Canvas {
    let size = (wanted.size.0.max(1), wanted.size.1.max(1));
    let mut canvas = Canvas {
        pixels: vec![0; size.0 as usize * size.1 as usize * 4],
        size: (size.0 as i32, size.1 as i32),
        block: (BLOCK * wanted.dpi).round().max(1.0) as i32,
        alpha: (255.0 * STRENGTH * wanted.clear).round() as u8,
    };
    match wanted.scene {
        Scene::World => canvas.world(wanted.growth, wanted.step),
        Scene::Weather => canvas.weather(wanted),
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

    #[test]
    fn scenes_grow_and_move_at_any_size() {
        let base = Wanted {
            scene: Scene::World, size: (900, 600), dpi: 1.0, clear: 1.0, ground: [0; 3], ink: [255; 3], sun: [255, 230, 110],
            growth: 0, weather: Weather::Fair, step: 0,
        };
        let filled = |w: &Wanted| draw(w).pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        let grown = [0, 5, 20, 60, 200].map(|growth| filled(&Wanted { growth, ..base.clone() }));
        assert!(grown.is_sorted() && grown[0] < grown[4], "{grown:?}");
        for weather in [Weather::Fair, Weather::Clear, Weather::Storm, Weather::Rainbow] {
            let sky = Wanted { scene: Scene::Weather, weather, ..base.clone() };
            assert!(draw(&sky).pixels != draw(&Wanted { step: 9, ..sky.clone() }).pixels);
            for size in [(0, 0), (1, 1), (40, 900), (900, 40)] {
                paint(&Wanted { size, step: u32::MAX, ..sky.clone() });
                paint(&Wanted { size, growth: 500, ..base.clone() });
            }
        }
    }
}
