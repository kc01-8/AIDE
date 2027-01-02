//! A forest that grows with the project, and weather that follows its tests.

use super::{Canvas, Colors, Wanted, Weather, chance, flipped, packed, spread};
use crate::style::mix;

/// A block's side for the larger things.
const BLOCK: f32 = 7.0;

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

const CLOUD: &[&str] = &[
    "......CCCC......", "...CCCCCCCCC....", "..CCCCCCCCCCCC..", ".CCCCCCCCCCCCCC.", "CCCCCCCCCCCCCCCC", ".DDDDDDDDDDDDDD.",
];
const WISP: &[&str] = &["...CCCC...", ".CCCCCCCC.", "CCCCCCCCCC", ".DDDDDDDD."];

const RABBIT: [[&str; 6]; 2] = [
    ["....WW..", "....W.W.", ".WWWWWW.", "WWWWWWKW", "WWWWWWWP", ".WW..WW."],
    ["........", "...WWW..", ".WWW.WWW", "WWWWWWKW", "WWWWWWWP", "W......W"],
];
const GRAZING: &[&str] = &["..........", "..........", "..........", "..BBBBBBB.", "...BBBBBBB", "...BBBBBBB", "...B.B..BB", "...B.B.BBB"];
const WALKING: &[&str] = &["B.B.......", ".BB.......", ".BBB......", "..BBBBBBB.", "...BBBBBBB", "...BBBBBB.", "..B..BB..B", ".B...BB..B"];
const MILL: &[&str] = &[
    "...RRR...", "..RRRRR..", "..WWWWW..", "..WWNWW..", "..WWWWW..", ".WWWWWWW.", ".WWWNWWW.", ".WWWWWWW.", ".WWNNNWW.", ".WWNNNWW.",
];
const BALLOON: &[&str] = &[
    "...RRYRR...", ".RRRYYYRRR.", "RRRRYYYRRRR", "RRRRYYYRRRR", "RRRRYYYRRRR", ".RRRYYYRRR.", "..RRYYYRR..", "...RRYRR...", "....T.T....", "....T.T....",
    "....TTT....", "....TTT....",
];
const KITE: &[&str] = &["...R...", "..RRY..", ".RRRYY.", "MMMMVVV", ".MMMVV.", "..MMV..", "...M..."];
const BEE: [&[&str]; 2] = [&[".WW..", "YKYKY", "YKYKY"], &[".....", "YKYKY", "YKYKY"]];
const GOLD: &[&str] = &[".YYWYYY.", "FFFFFFFF", ".FFFFFF.", "FFFFFFFF", "FFFFFFFF", ".FFFFFF."];

impl Canvas {
    /// The sun, with beams that turn.
    fn sun(&mut self, (x, y): (f32, f32), t: f32, disc: u32, beams: u32) {
        self.shape((x, y), 66.0, 5.0, |far, angle| {
            let beam = ((angle + t * 0.25) * 5.0).sin() > 0.35;
            let reach = 0.86 + 0.14 * (t * 2.0).sin();
            if far < 0.46 { Some(disc) } else { (beam && far > 0.56 && far < reach).then_some(beams) }
        });
    }

    /// On its way across in so many seconds, from a share of it, so far down.
    fn cloud(&mut self, art: &[&str], t: f32, (seconds, from, down): (f32, f32, f32), cell: f32, colors: Colors) {
        let x = self.pass(t, seconds, from, art[0].len() as f32 * cell);
        self.sprite(art, (x, self.tall * down), cell, colors);
    }

    fn birds(&mut self, step: u32, t: f32, color: u32) {
        for (n, (away, below)) in [(0.0, 0.0), (30.0, 16.0), (34.0, -14.0), (62.0, 30.0)].into_iter().enumerate() {
            let x = self.pass(t, 30.0, 0.2, 120.0) - away + 90.0;
            let y = self.tall * 0.1 + below + 5.0 * (t * 1.4 + n as f32).sin();
            self.sprite(BIRDS[(step as usize / 2 + n) % 2], (x, y), 3.5, &[(b'V', color)]);
        }
    }

    /// Here and there around a place that itself moves slowly.
    fn roam(&self, n: usize, t: f32) -> (f32, f32) {
        let (t, n) = (t * 0.3, n as f32);
        let x = 0.5 + 0.34 * (t * 0.62 + n * 2.4).sin() + 0.08 * (t * 2.6 + n).sin();
        let y = 0.62 + 0.2 * (t * 0.86 + n * 1.7).cos() + 0.05 * (t * 3.8 + n * 3.0).sin();
        (self.wide * x, self.tall * y)
    }

    fn grass(&mut self, t: f32, wind: f32, colors: [u32; 2]) {
        for i in 0..(self.wide / 6.0) as u32 + 1 {
            let (x, tall) = (i as f32 * 6.0, 6.0 + 13.0 * chance(i, 2));
            let lean = wind * (t * 1.8 - x / 60.0).sin() + wind * 0.6;
            let color = colors[i as usize % 2];
            self.rect((x, self.tall - tall * 0.55), (4.0, tall), color);
            self.rect((x + lean, self.tall - tall), (3.0, tall * 0.5), color);
        }
    }

    /// A bare field at first, a forest with animals once much has been done. Days and nights pass over it.
    pub(super) fn world(&mut self, growth: usize, step: u32, t: f32) {
        let block = (self.tall / 90.0).clamp(4.0, 12.0);
        let day = (t / 80.0 + 0.18).fract();
        let night = day > 0.56;
        // Both cross the sky in a bow.
        let way = if night { (day - 0.56) / 0.44 } else { day / 0.56 };
        let at = (self.wide * way, self.tall * (0.62 - 0.5 * (way * std::f32::consts::PI).sin()));
        if night {
            for n in 0..60 {
                if chance(n as u32, step / 5) > 0.15 {
                    let side = if n % 5 == 0 { 3.0 } else { 2.0 };
                    self.rect((self.wide * spread(n, 0.618_034), self.tall * 0.7 * spread(n, 0.754_878)), (side, side), 0xdfe8ff);
                }
            }
            self.disc(at, 26.0, 4.0, 0xe9edf8);
            for (x, y, reach) in [(-9.0, -5.0, 6.0), (7.0, 7.0, 8.0), (8.0, -10.0, 4.0)] {
                self.disc((at.0 + x, at.1 + y), reach, 4.0, 0xb9c1d8);
            }
        } else {
            self.sun(at, t, 0xffe27a, 0xf2b84a);
        }
        self.faint(0.26, |c| {
            let white: Colors = if night { &[(b'C', 0x66748f), (b'D', 0x4b5870)] } else { &[(b'C', 0xe8f4f0), (b'D', 0xb4cfc8)] };
            c.cloud(CLOUD, t, (120.0, 0.7, 0.14), block, white);
            c.cloud(WISP, t, (84.0, 0.2, 0.3), block, white);
        });
        if growth >= 20 && !night {
            self.birds(step, t, 0xcfe3c8);
        }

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
                let colors: Vec<_> = match n % 7 {
                    4 if grown && tree == OAK => PINK,
                    6 if grown && tree == OAK => AUTUMN,
                    _ => &[],
                }
                .iter()
                .chain(SOIL)
                .copied()
                .collect();
                let (along, up) = ((0.31 + n as f32 * 0.618_034).fract(), (n % 3) as f32 * block);
                let wind = 1.3 * block * (t * 0.9 - along * 5.0).sin() * (0.6 + 0.4 * (t * 0.23).sin());
                self.stand(art, along, up, block, &colors, wind);
                // Leaves and petals come down from the trees that have them.
                if grown && tree == OAK && matches!(n % 7, 4 | 6) {
                    for leaf in 0..5 {
                        let fall = (t * 0.14 + leaf as f32 * 0.2).fract();
                        let x = self.wide * along + 30.0 * (leaf as f32 - 2.0) * 0.6 + 26.0 * (fall * 7.0 + leaf as f32).sin();
                        self.rect((x, self.tall - up - 9.0 * block * (1.0 - fall)), (5.0, 4.0), if n % 7 == 4 { 0xffb3d1 } else { 0xe8a23d });
                    }
                }
            }
        }
        if growth >= 150 {
            let lamp = if night && step % 9 != 0 { 0xfff0a0 } else { 0xffd95e };
            let colors: Vec<_> = [(b'Y', lamp)].iter().chain(SOIL).copied().collect();
            self.stand(HUT, 0.86, 0.0, block, &colors, 0.0);
            let chimney = ((self.wide - 12.0 * block) * 0.86 + 8.0 * block, self.tall - 8.0 * block);
            self.faint(0.3, |c| {
                for n in 0..6 {
                    let up = (t * 0.16 + n as f32 / 6.0).fract();
                    c.disc((chimney.0 + 26.0 * up + 7.0 * (up * 8.0).sin(), chimney.1 - 110.0 * up), 5.0 + 11.0 * up, 4.0, 0xc8d2d8);
                }
            });
        }
        if growth >= 60 {
            // Walks a while, and then eats.
            let (round, part) = ((t / 24.0) as u32, (t / 24.0).fract());
            let back = round % 2 == 1;
            let way = (part / 0.6).min(1.0);
            let x = self.wide * (0.2 + 0.44 * if back { 1.0 - way } else { way });
            let art = if part > 0.6 { if step % 40 < 30 { GRAZING } else { DEER } } else { [DEER, WALKING][step as usize / 2 % 2] };
            let facing = if back || part > 0.6 { art.iter().map(|r| r.as_bytes().to_vec()).collect() } else { flipped(art) };
            self.sprite(&facing, (x, self.tall - 8.0 * block), block, &[(b'B', 0xe0a468)]);
        }
        for n in 0..(growth / 6).min(9) {
            let colors: Vec<_> = PETALS[n % 4].iter().chain(SOIL).copied().collect();
            self.stand(FLOWER, (0.12 + n as f32 * 0.754_878).fract(), 0.0, block, &colors, 6.0 * (t * 1.5 + n as f32).sin());
        }
        let blades = if growth >= 3 { [0x3f8f4f, 0x62b35f] } else { [0x5a3d26, 0x7a5534] };
        self.grass(t, 2.5, blades);

        if growth >= 30 {
            for n in 0..2 {
                // Hops, sits still, and hops on.
                let time = t / 15.0 + n as f32 * 0.43;
                let hops = time.fract() * 14.0;
                let hop = if (hops as u32).is_multiple_of(4) { 0.0 } else { hops.fract() };
                let x = (hops.floor() + hop) / 14.0 * (self.wide + 80.0) - 40.0;
                let up = (hop * std::f32::consts::PI).sin() * 24.0;
                let art = RABBIT[usize::from(hop > 0.1 && hop < 0.9)];
                let (art, x) = if n == 0 { (art.map(|r| r.as_bytes().to_vec()).to_vec(), x) } else { (flipped(&art), self.wide - x) };
                self.sprite(&art, (x, self.tall - 28.0 - up), 4.0, &[(b'W', [0xd8c0a0, 0xf1e7d6][n])]);
            }
        }
        if growth >= 6 {
            for n in 0..if growth >= 40 { 3 } else { 1 } {
                let at = self.roam(n * 2, t);
                if !night {
                    let colors = [(b'P', [0xffb3d1, 0x9fc8ff, 0xffd95e][n])];
                    self.sprite(BUTTERFLY[step as usize / 2 % 2], at, 4.5, &colors);
                }
            }
        }
        if growth >= 12 && !night {
            let at = self.roam(7, t * 1.7);
            self.sprite(BEE[step as usize % 2], (at.0, self.tall - 90.0 + at.1 * 0.1), 3.5, &[]);
        }
        if night {
            for n in 0..(6 + growth / 8).min(26) {
                if (t * 0.9 + n as f32 * 0.37).fract() < 0.6 {
                    let at = self.roam(n + 1, t);
                    self.faint(0.2, |c| c.disc(at, 9.0, 3.0, 0xe8ff7a));
                    self.rect((at.0 - 2.5, at.1 - 2.5), (5.0, 5.0), 0xf4ffb0);
                }
            }
        }
        self.motes(14, t, -7.0, (3.0, 5.0), &[0x7fae6a, 0xa8c98a]);
    }

    /// Hills with a mill, whose sails say how hard it blows.
    fn land(&mut self, wanted: &Wanted, t: f32, wind: f32, wet: bool) {
        let Wanted { ground, hues, .. } = *wanted;
        let green = |share: f32| packed(mix(ground, if wet { mix(hues[1], hues[3], 0.5) } else { hues[1] }, share));
        for (share, high, long, shift) in [(0.3, 64.0, 210.0, 0.0), (0.46, 38.0, 150.0, 2.0)] {
            for i in 0..(self.wide / 7.0) as i32 + 1 {
                let x = i as f32 * 7.0;
                let up = high + high * 0.4 * (x / long + shift).sin();
                self.rect((x, self.tall - (up / 7.0).round() * 7.0), (7.0, up + 7.0), green(share));
            }
        }
        let (x, y) = (self.wide * 0.86, self.tall - 142.0);
        self.sprite(MILL, (x - 32.0, y), BLOCK, &[(b'W', packed(mix(ground, [240, 232, 214], 0.85))), (b'R', 0xb5524a)]);
        let hub = (x, y + 24.0);
        // The sum of a steady turn and gusts, so that it never jumps.
        let turn = t * wind * 0.55 + 0.3 * (t * 0.7).sin();
        for arm in 0..4 {
            let (sin, cos) = (turn + arm as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            for k in 2..15 {
                let far = k as f32 * 4.5;
                self.rect((hub.0 + cos * far - 2.0, hub.1 + sin * far - 2.0), (4.5, 4.5), 0x8a6a4a);
                if k > 4 {
                    for side in [5.0, 9.5] {
                        self.rect((hub.0 + cos * far - sin * side - 2.0, hub.1 + sin * far + cos * side - 2.0), (6.0, 6.0), 0xe9dfc8);
                    }
                }
            }
        }
        for (n, along) in [0.07, 0.3, 0.64].into_iter().enumerate() {
            let sway = wind * (3.0 + 2.5 * (t * (1.0 + wind * 0.3) + n as f32).sin());
            let colors: Vec<_> = [(b'G', green(0.8)), (b'L', green(1.0)), (b'D', green(0.62))].iter().chain(SOIL).copied().collect();
            self.stand([OAK, YOUNG, PINE][n], along, 20.0, 6.0, &colors, sway);
        }
        self.grass(t, wind * 2.2, [green(0.7), green(0.9)]);
    }

    fn seeds(&mut self, t: f32, wind: f32, color: u32) {
        for n in 0..22 {
            let x = self.pass(t * wind, 22.0 + 9.0 * spread(n, 0.29), spread(n, 0.618_034), 10.0);
            let y = self.tall * (0.2 + 0.7 * spread(n, 0.754_878)) + 22.0 * (t * 1.1 + n as f32).sin();
            self.rect((x, y), (3.0, 3.0), color);
            self.rect((x - 3.0, y - 3.0), (9.0, 2.0), color);
        }
    }

    pub(super) fn weather(&mut self, wanted: &Wanted, t: f32) {
        let Wanted { weather, step, ground, ink, hues, .. } = *wanted;
        // Shares are of the full colour, which `STRENGTH` then halves.
        let clouds = |share: f32| [(b'C', packed(mix(ground, ink, share))), (b'D', packed(mix(ground, ink, share * 0.6)))];
        let shine = |share: f32| packed(mix(ground, hues[2], share));
        let high = (self.wide * 0.72, 92.0);
        match weather {
            Weather::Fair => {
                self.sun(high, t, shine(0.7), shine(0.4));
                self.cloud(CLOUD, t, (90.0, 0.8, 0.3), BLOCK, &clouds(0.3));
                self.cloud(WISP, t, (55.0, 0.45, 0.5), BLOCK, &clouds(0.36));
                self.cloud(CLOUD, t, (68.0, 0.25, 0.08), BLOCK, &clouds(0.42));
                self.land(wanted, t, 1.0, false);
                // A kite on a string, with a tail that follows it.
                let hand = (self.wide * 0.42, self.tall - 50.0);
                let kite = (self.wide * 0.5 + 60.0 * (t * 0.5).sin(), self.tall * 0.26 + 26.0 * (t * 0.83).cos());
                for i in 0..40 {
                    let way = i as f32 / 40.0;
                    let sag = 34.0 * (way * std::f32::consts::PI).sin();
                    self.rect((hand.0 + (kite.0 - hand.0) * way, hand.1 + (kite.1 - hand.1) * way + sag), (2.0, 2.0), 0xd8dfe6);
                }
                for i in 0..9 {
                    let i = i as f32;
                    self.rect((kite.0 - 8.0 * i + 4.0, kite.1 + 18.0 + 8.0 * i + 7.0 * (t * 4.0 - i).sin()), (6.0, 5.0), if i % 2.0 == 0.0 { 0xffe14d } else { 0xff8fd0 });
                }
                self.middle(KITE, kite, 6.0, &[]);
                self.seeds(t, 1.0, 0xe9f0f5);
            }
            Weather::Clear => {
                self.sun(high, t, shine(1.0), shine(0.66));
                self.birds(step, t, 0xffd9b0);
                self.cloud(WISP, t, (80.0, 0.35, 0.34), BLOCK, &clouds(0.36));
                self.land(wanted, t, 0.8, false);
                for (n, (along, colors)) in [(0.2, &[][..]), (0.52, &[(b'R', 0x4d9dff), (b'Y', 0xffffff)])].into_iter().enumerate() {
                    let i = n as f32;
                    let x = self.wide * along + 60.0 * (t * 0.11 + i * 2.0).sin();
                    let y = self.tall * (0.2 + 0.16 * i) + 20.0 * (t * 0.4 + i).sin();
                    self.sprite(BALLOON, (x, y), 7.0 - 1.5 * i, colors);
                    if (step + n as u32 * 9) % 26 < 7 {
                        self.rect((x + 33.0 - 7.0 * i, y + 58.0 - 12.0 * i), (8.0, 8.0), 0xffb13d);
                    }
                }
                for n in 0..3 {
                    let at = self.roam(n, t * 1.4);
                    self.sprite(BUTTERFLY[step as usize / 2 % 2], at, 4.5, &[(b'P', packed(hues[[4, 2, 5][n]]))]);
                }
                self.seeds(t, 0.7, 0xfff3c0);
            }
            Weather::Rainbow => {
                self.rainbow(t);
                self.sun(high, t, shine(1.0), shine(0.66));
                self.birds(step, t, 0xffd9b0);
                self.cloud(WISP, t, (70.0, 0.55, 0.5), BLOCK, &clouds(0.42));
                self.land(wanted, t, 1.0, false);
                // What is left of the rain sparkles.
                for n in 0..34 {
                    if chance(n as u32, step / 3) > 0.6 {
                        let at = (self.wide * spread(n, 0.618_034), self.tall * spread(n, 0.754_878));
                        self.rect((at.0 - 4.0, at.1), (11.0, 3.0), 0xffffff);
                        self.rect((at.0, at.1 - 4.0), (3.0, 11.0), 0xffffff);
                    }
                }
                self.stand(GOLD, 0.5, 8.0, 6.0, &[], 0.0);
                for n in 0..6 {
                    let way = (t * 0.7 + n as f32 / 6.0).fract();
                    let x = self.wide * 0.5 + (n as f32 - 2.5) * 26.0 * way;
                    self.rect((x, self.tall - 44.0 - 90.0 * way * (1.0 - way) * 2.4), (6.0, 6.0), 0xffe14d);
                }
            }
            Weather::Storm => self.storm(wanted, t, clouds),
        }
    }

    fn storm(&mut self, wanted: &Wanted, t: f32, clouds: impl Fn(f32) -> [(u8, u32); 2]) {
        let step = wanted.step;
        let strikes = [(0.27, 0u32), (0.62, 23)].map(|(x, due)| (x, (step + due) % 56, (step + due) / 56));
        // The sky lights up with each one, and once more right after.
        if strikes.iter().any(|s| matches!(s.1, 0 | 2)) {
            self.faint(0.2, |c| c.rect((0.0, 0.0), (c.wide, c.tall), 0xc9d4ff));
        }
        self.land(wanted, t, 3.6, true);
        for n in 0..(self.wide * self.tall / 2600.0) as usize {
            let (way, long) = (self.tall + 40.0, 12.0 + 9.0 * spread(n, 0.381));
            let fall = (spread(n, 0.618_034) * way + t * 560.0 * (0.8 + 0.4 * spread(n, 0.29))).rem_euclid(way);
            let x = (spread(n, 0.754_878) * (self.wide + 90.0) - fall * 0.18).rem_euclid(self.wide + 10.0);
            let color = if n % 2 == 0 { 0x8ea4ea } else { 0x6a80c4 };
            self.rect((x, fall - 30.0), (2.0, long * 0.5), color);
            self.rect((x - 2.0, fall - 30.0 + long * 0.5), (2.0, long * 0.5), color);
        }
        for n in 0..(self.wide / 40.0) as u32 {
            let (round, part) = (step / 4, step % 4);
            let x = self.wide * chance(n, round + n);
            let (wide, up) = (3.0 + part as f32 * 5.0, 6.0 - part as f32);
            self.rect((x - wide, self.tall - 6.0 - up), (3.0, 3.0), 0xb8c8ff);
            self.rect((x + wide, self.tall - 6.0 - up), (3.0, 3.0), 0xb8c8ff);
        }
        // Leaves that are torn away.
        for n in 0..12 {
            let x = self.pass(t, 3.2 + 2.0 * spread(n, 0.29), spread(n, 0.618_034), 12.0);
            let y = self.tall * (0.3 + 0.6 * spread(n, 0.754_878)) + 34.0 * (t * 3.0 + n as f32).sin();
            self.rect((x, y), (7.0, 4.0), 0x8a9c6a);
        }
        for (x, age, round) in strikes {
            if age < 4 && age != 1 {
                self.bolt((self.wide * (x + 0.12 * chance(round, 3)), 60.0), round);
            }
        }
        for (seconds, from, down, cell, share) in [(34.0, 0.1, 0.05, 9.0, 0.3), (26.0, 0.5, -0.01, 11.0, 0.42), (22.0, 0.85, 0.07, 9.0, 0.36), (40.0, 0.3, 0.0, 10.0, 0.5)] {
            self.cloud(CLOUD, t, (seconds, from, down), cell, &clouds(share));
        }
    }

    /// From the clouds to the hills, never the same way twice.
    fn bolt(&mut self, (mut x, mut y): (f32, f32), round: u32) {
        let steps = ((self.tall - 120.0) / 14.0).max(1.0) as u32;
        for i in 0..steps {
            let to = x + 34.0 * (chance(round, i + 7) - 0.5) * 1.6;
            self.rect((x.min(to) - 2.0, y), ((to - x).abs() + 6.0, 6.0), 0xfff27a);
            self.rect((to - 2.0, y), (6.0, 15.0), 0xffffff);
            if i % 5 == 3 {
                for k in 1..5 {
                    let side = if chance(round, i) > 0.5 { 1.0 } else { -1.0 };
                    self.rect((to + side * k as f32 * 8.0, y + k as f32 * 9.0), (8.0, 5.0), 0xfff27a);
                }
            }
            (x, y) = (to, y + 14.0);
        }
    }

    /// Half a ring for each colour, the outermost first, with light that runs along it.
    fn rainbow(&mut self, t: f32) {
        const RINGS: [[u8; 3]; 6] = [[225, 72, 84], [240, 140, 62], [242, 214, 82], [84, 200, 110], [80, 150, 240], [158, 104, 226]];
        let reach = (self.wide * 0.36).min(self.tall * 0.86);
        self.shape((self.wide * 0.5, self.tall - 30.0), reach, 7.0, |far, angle| {
            let ring = (1.0 - far) / 0.055;
            let light = (angle * 3.0 + t * 1.6).sin().max(0.0).powi(6) * 0.5;
            (ring >= 0.0 && angle < 0.0).then(|| RINGS.get(ring as usize).map(|c| packed(mix(*c, [255; 3], light)))).flatten()
        });
    }
}
