//! Styles to get lost in: a kaleidoscope, mushrooms that dance, a lava lamp and a dance floor.

use super::{Art, Canvas, Colors, Wanted, chance, flipped, lay, packed, spread};
use crate::style::{Rgb8, mix};
use std::f32::consts::{FRAC_PI_2, TAU};

const EYE: [&str; 9] = [
    ".....KKKKK.....", "...KKWWWWWKK...", ".KKWWWWWWWWWKK.", "KWWWWWWWWWWWWWK", "KWWWWWWWWWWWWWK", "KWWWWWWWWWWWWWK", ".KKWWWWWWWWWKK.", "...KKWWWWWKK...",
    ".....KKKKK.....",
];
const SHUT: [&str; 9] = [
    "...............", "...............", "...............", ".KKKKKKKKKKKKK.", "KIIIIIIIIIIIIIK", ".KKKKKKKKKKKKK.", "..K..K.K.K..K..", ".K..K..K..K..K.",
    "...............",
];
const IRIS: [&str; 5] = [".III.", "IIKWI", "IKKKI", "IIKII", ".III."];
pub const IRISES: [Colors; 4] = [&[(b'I', 0x39ff14)], &[(b'I', 0xff2bd6)], &[(b'I', 0x00d5ff)], &[(b'I', 0xff9a1f)]];

/// Looks around, and blinks now and then.
pub fn eye(step: u32, kind: usize) -> Art {
    let at = step + kind as u32 * 7;
    let mut eye: Art = if at % 29 < 2 { &SHUT } else { &EYE }.iter().map(|r| r.as_bytes().to_vec()).collect();
    if at % 29 >= 2 {
        let look = (at / 9) as f32 * 2.1;
        lay(&mut eye, &IRIS, (5 + (look.cos() * 3.0).round() as i32, 2 + look.sin().round() as i32));
    }
    eye
}

const SMILE: [&str; 11] = [
    "....YYYYYY....", "..YYYYYYYYYY..", ".YYYYYYYYYYYY.", ".YYYKYYYYKYYY.", "YYYYKYYYYKYYYY", "YYYYKYYYYKYYYY", "YYYYYYYYYYYYYY", "YYKYYYYYYYYKYY",
    ".YYKYYYYYYKYY.", ".YYYKKKKKKYYY.", "..YYYYYYYYYY..",
];
const SHROOM: [&str; 15] = [
    ".....RRRRRR.....", "...RRRWWRRRRR...", "..RRRRWWRRRWRR..", ".RWWRRRRRRRRRRR.", ".RWWRRRRRWWRRRR.", "RRRRRRRRRWWRRRRR", "RRRRWRRRRRRRRWRR",
    ".DDDDDDDDDDDDDD.", "....SSSSSSSS....", "....SKSSSSKS....", "....SKSSSSKS....", "....SPSSSSPS....", "....SSKKKKSS....", "....SSSSSSSS....",
    ".....SSSSSS.....",
];
const SNAIL: [&str; 8] = [
    "..........K..K", "...TTTT...K..K", "..TOOOOT...SS.", ".TOTTTOOT.SSSS", ".TOTOTOOT.SKSS", ".TOOOTOOTSSSSS", "..TTTTTTSSSSS.", "SSSSSSSSSSSS..",
];
const DANCER: [[&str; 10]; 2] = [
    ["...HHH..S", "...SSS..B", "...SSS.B.", ".BBBBBB..", "B..BBB...", "S..BBB...", "...NNN...", "..NN.NN..", "..N...N..", ".NN...NN."],
    ["S..HHH..S", "B..SSS..B", ".B.SSS.B.", "..BBBBB..", "...BBB...", "...BBB...", "...NNN...", "...N.NN..", "..NN..N..", "..N...NN."],
];

fn round(hues: [Rgb8; 6], at: f32) -> Rgb8 {
    let at = at.rem_euclid(6.0);
    mix(hues[at as usize % 6], hues[(at as usize + 1) % 6], at.fract())
}

/// Next to each other in the order of a rainbow, so that they flow.
fn rainbow([red, green, yellow, blue, magenta, cyan]: [Rgb8; 6]) -> [Rgb8; 6] {
    [red, yellow, green, cyan, blue, magenta]
}

impl Canvas {
    /// Flowing colours, mirrored so many times around the middle.
    pub(super) fn mandala(&mut self, hues: [Rgb8; 6], t: f32, mirrors: f32, cell: f32) {
        let (hues, part) = (rainbow(hues), TAU / mirrors);
        for row in 0..(self.tall / cell).ceil() as i32 {
            for column in 0..(self.wide / cell).ceil() as i32 {
                let (x, y) = (column as f32 * cell, row as f32 * cell);
                let (dx, dy) = (x + cell / 2.0 - self.wide / 2.0, y + cell / 2.0 - self.tall / 2.0);
                let far = dx.hypot(dy) / 70.0;
                let fold = ((dy.atan2(dx) + t * 0.12).rem_euclid(part) - part / 2.0).abs();
                let bend = (far * 2.0 - t * 1.3).sin() + (fold * 9.0 + far * 1.4 + t * 0.7).sin() + (far * (fold * 3.0).cos() * 2.3 - t).sin();
                self.rect((x, y), (cell, cell), packed(round(hues, bend * 1.15 + t * 0.4)));
            }
        }
    }

    /// Petals that turn.
    fn bloom(&mut self, at: (f32, f32), reach: f32, petals: f32, turn: f32, [outer, inner]: [u32; 2]) {
        self.shape(at, reach, 4.0, |far, angle| {
            let edge = 0.68 + 0.32 * (petals * (angle + turn)).cos();
            if far < 0.24 { Some(0xffe14d) } else if far < edge * 0.66 { Some(inner) } else { (far < edge).then_some(outer) }
        });
    }

    pub(super) fn trip(&mut self, wanted: &Wanted, t: f32) {
        let (step, hues) = (wanted.step, rainbow(wanted.hues));
        self.faint(0.25, |c| c.mandala(wanted.hues, t, 8.0, 9.0));

        // Paint runs down from the top, and back up again.
        for n in 0..(self.wide / 16.0) as usize + 1 {
            let long = 8.0 + 46.0 * ((t * 0.35 + n as f32 * 1.9).sin() * (t * 0.21 + n as f32 * 0.7).cos()).abs();
            let color = packed(round(hues, n as f32 * 0.35 + t));
            self.rect((n as f32 * 16.0, 0.0), (16.0, long), color);
            self.rect((n as f32 * 16.0 + 3.0, long), (10.0, 5.0), color);
        }

        for n in 0..7 {
            let (i, size) = (n as f32, 34.0 + 30.0 * spread(n, 0.381));
            let x = self.wide * spread(n, 0.618_034) + 40.0 * (t * 0.3 + i).sin();
            let y = self.tall * (0.15 + 0.75 * spread(n, 0.754_878)) + 26.0 * (t * 0.42 + i * 2.0).cos();
            let size = size * (1.0 + 0.16 * (t * 2.0 + i).sin());
            let way = if n % 2 == 0 { 0.7 } else { -0.9 };
            let colors = [0.0, 2.5].map(|more| packed(round(hues, i + t * 0.8 + more)));
            self.bloom((x, y), size, 5.0 + (n % 3) as f32, t * way, colors);
        }

        // Worms made of light.
        for worm in 0..3 {
            for i in (0..26).rev() {
                let time = t * 0.55 + worm as f32 * 2.3 - i as f32 * 0.05;
                let x = self.wide * (0.5 + 0.46 * (time * 0.83 + worm as f32).sin());
                let y = self.tall * (0.5 + 0.42 * (time * 1.31).sin()) + 14.0 * (time * 7.0).sin();
                self.disc((x, y), 15.0 - i as f32 * 0.35, 4.0, packed(round(hues, i as f32 * 0.4 - t * 3.0)));
            }
        }

        for (n, along) in [0.16, 0.55, 0.84].into_iter().enumerate() {
            let (cell, lean) = (6.0, 22.0 * (t * 1.1 + n as f32 * 2.0).sin());
            let at = (self.wide * along - 42.0, self.tall * [0.56, 0.16, 0.66][n]);
            let skin = packed(round(hues, 1.0 + n as f32 * 2.0 + t * 0.5));
            for (i, column) in [2, 5, 8, 11].into_iter().enumerate() {
                let long = cell * (2.0 + 7.0 * (t * 0.5 + i as f32 * 1.3 + n as f32).sin().abs());
                self.rect((at.0 + column as f32 * cell, at.1 + 10.0 * cell), (cell * 1.6, long), skin);
            }
            self.bent(&SMILE, at, cell, &[(b'Y', skin)], lean);
        }

        for n in 0..6 {
            let x = self.pass(t, 44.0 + 9.0 * n as f32, spread(n, 0.618_034), 90.0);
            let y = self.tall * (0.08 + 0.15 * n as f32) + 24.0 * (t * 0.7 + n as f32 * 1.4).sin();
            self.sprite(&eye(step, n), (x, y), 3.2 + (n % 3) as f32 * 1.3, IRISES[n % 4]);
        }
    }

    pub(super) fn shrooms(&mut self, wanted: &Wanted, t: f32) {
        let hues = wanted.hues;
        let dark = packed(mix(wanted.ground, hues[1], 0.3));
        // Rings that open over the clearing.
        self.faint(0.16, |c| {
            let (at, reach) = ((c.wide * 0.5, c.tall * 1.02), c.wide.max(c.tall) * 0.62);
            c.shape(at, reach, 10.0, |far, angle| {
                let ring = far * 9.0 - t * 0.9 + 0.5 * (angle * 12.0 + (far * 9.0).floor() * 2.0).sin();
                (far < 1.0 && ring.rem_euclid(1.0) < 0.42).then(|| packed([hues[4], hues[5], hues[0], hues[2]][ring.floor().rem_euclid(4.0) as usize]))
            });
        });
        self.motes(60, t, 20.0, (2.0, 5.0), &[0xffe9c9, packed(hues[1]), packed(hues[4]), packed(hues[5])]);

        let caps = [(0xff5147, 0x9c2a2e), (0xe06bff, 0x7d2f9c), (0x8fa2ff, 0x4450a8), (0xffb13d, 0xa8621c), (0x6fe0c8, 0x2b8a78)];
        let count = (self.wide / 92.0).clamp(4.0, 24.0) as usize;
        for n in 0..count {
            let i = n as f32;
            // The small ones in front are quicker.
            let cell = [6.5, 3.6, 5.0, 2.8][n % 4];
            let (cap, deep) = caps[n % 5];
            let beat = t * (2.6 + 0.9 * (n % 3) as f32) + i * 1.9;
            let hop = beat.sin().abs() * cell * if n % 3 == 1 { 3.0 } else { 0.8 };
            let along = (i + 0.5) / count as f32 + 0.02 * (i * 5.0).sin();
            let blink = (wanted.step as usize + n * 11) % 31 < 2;
            let colors = [(b'R', cap), (b'D', deep), (b'K', if blink { 0xffd9a8 } else { 0x2a1c20 }), (b'P', 0xff9db0)];
            // Each glows a little.
            self.faint(0.1, |c| {
                let at = (c.wide * along, c.tall - hop - cell * 10.0);
                c.disc(at, cell * (13.0 + 2.0 * beat.sin()), cell, cap);
            });
            self.stand(&SHROOM, along, hop + 6.0, cell, &colors, cell * 3.2 * (beat * 0.5).sin());
        }
        for i in 0..(self.wide / 7.0) as i32 + 1 {
            let tall = 7.0 + 8.0 * chance(i as u32, 3);
            let lean = 3.0 * (t * 1.4 + i as f32 * 0.4).sin();
            self.rect((i as f32 * 7.0, self.tall - tall * 0.6), (4.0, tall), dark);
            self.rect((i as f32 * 7.0 + lean, self.tall - tall), (3.0, tall * 0.5), dark);
        }
        let x = self.pass(t, 90.0, 0.35, 60.0);
        self.sprite(&SNAIL, (x, self.tall - 36.0), if (wanted.step / 4).is_multiple_of(2) { 4.0 } else { 4.2 }, &[]);

        // Some that fly, because they can.
        for n in 0..5 {
            let (i, cell) = (n as f32, 2.4 + 0.5 * n as f32);
            let x = self.wide * (0.5 + 0.44 * (t * 0.17 + i * 1.3).sin());
            let y = self.tall * (0.36 + 0.26 * (t * 0.23 + i * 2.1).cos());
            let (cap, deep) = caps[(n + 2) % 5];
            let art = super::turned(&SHROOM, ((t * 0.7 + i) as u32) % 4);
            self.middle(&art, (x, y), cell, &[(b'R', cap), (b'D', deep)]);
        }
        for n in 0..12 {
            let i = n as f32;
            if (t * 1.3 + i * 0.37).fract() < 0.66 {
                let x = self.wide * (0.5 + 0.48 * (t * 0.13 + i * 2.4).sin());
                self.disc((x, self.tall * (0.6 + 0.34 * (t * 0.19 + i * 1.7).cos())), 5.0, 2.5, 0xe8ff7a);
            }
        }
    }

    pub(super) fn lava(&mut self, wanted: &Wanted, t: f32) {
        const CELL: f32 = 7.0;
        let count = (self.wide / 130.0).clamp(4.0, 16.0) as usize;
        let blobs: Vec<(f32, f32, f32)> = (0..count)
            .map(|n| {
                let i = n as f32;
                let reach = 32.0 + 44.0 * spread(n, 0.381);
                let x = self.wide * (i + 0.5) / count as f32 + 34.0 * (t * 0.16 + i * 1.9).sin();
                // They wait at the heater and at the top, and go quickly in between.
                let rise = (t * (0.10 + 0.07 * spread(n, 0.618_034)) + i * 2.3).sin();
                (x, self.tall * (0.5 - 0.47 * (rise * 1.3).clamp(-1.0, 1.0)), reach * (1.0 + 0.08 * (t + i).sin()))
            })
            .collect();
        let [red, _, yellow, _, magenta, _] = wanted.hues;
        for row in 0..(self.tall / CELL).ceil() as i32 {
            let y = (row as f32 + 0.5) * CELL;
            // Pools at both ends.
            let edge = (22.0 / (self.tall - y).max(1.0)).powi(2) + (12.0 / y.max(1.0)).powi(2);
            let high = y / self.tall;
            for column in 0..(self.wide / CELL).ceil() as i32 {
                let x = (column as f32 + 0.5) * CELL;
                let heat = edge + blobs.iter().map(|b| b.2 * b.2 / ((x - b.0).powi(2) + (y - b.1).powi(2)).max(1.0)).sum::<f32>();
                if heat < 0.72 {
                    continue;
                }
                let color = packed(mix(mix(magenta, red, (high * 1.6).min(1.0)), yellow, ((heat - 1.0) * 0.26 + high * 0.25).clamp(0.0, 0.85)));
                let at = ((column as f32) * CELL, (row as f32) * CELL);
                if heat < 1.0 { self.faint(0.14, |c| c.rect(at, (CELL, CELL), color)) } else { self.rect(at, (CELL, CELL), color) }
            }
        }
    }

    pub(super) fn disco(&mut self, wanted: &Wanted, t: f32) {
        let (step, hues) = (wanted.step, rainbow(wanted.hues));
        let ball = (self.wide / 2.0, 66.0);
        // Beams swing over the room.
        self.faint(0.13, |c| {
            for n in 0..8 {
                let angle = (t * (0.5 + 0.06 * n as f32) + n as f32 * 1.1).sin() * 0.95;
                let color = packed(hues[(n + step as usize / 8) % 6]);
                for row in 0..((c.tall - ball.1) / 8.0) as i32 {
                    let down = row as f32 * 8.0;
                    let wide = 8.0 + down * 0.13;
                    c.rect((ball.0 + angle.tan() * down - wide / 2.0, ball.1 + down), (wide, 8.0), color);
                }
            }
        });
        // And its mirrors throw spots on the walls.
        self.faint(0.34, |c| {
            for n in 0..70 {
                let angle = spread(n, 0.618_034) * TAU + t * 0.45;
                let x = ball.0 + angle.sin() * c.wide * (0.16 + 0.42 * spread(n, 0.381));
                let y = c.tall * spread(n, 0.754_878);
                let side = 8.0 + 9.0 * angle.cos().abs();
                c.rect((x, y), (side, side * 0.7), packed(hues[n % 6]));
            }
        });
        self.rect((ball.0 - 1.5, 0.0), (3.0, 24.0), 0x9aa3b5);
        let turn = t * 1.1;
        self.shape(ball, 42.0, 6.0, |far, angle| {
            let (x, y) = (far * angle.cos(), far * angle.sin());
            let across = (x / (1.0 - y * y).max(0.05).sqrt()).clamp(-1.0, 1.0).asin() + turn;
            let shine = chance((across * 5.0).floor() as i32 as u32, ((y + 1.0) * 7.0) as u32 + step / 3 * 31);
            (far < 1.0).then(|| if shine > 0.9 { 0xffffff } else { packed(mix([70, 74, 100], [214, 222, 245], shine * (1.0 - far * 0.5))) })
        });

        let (side, beat) = (34.0, step / 4);
        for column in 0..(self.wide / side) as u32 + 1 {
            for row in 0..2u32 {
                let color = hues[(chance(column + beat * 7, row + 5) * 6.0) as usize % 6];
                let on = chance(column + 50, row + beat) > 0.35;
                let color = if on { color } else { mix(wanted.ground, color, 0.3) };
                let y = self.tall - 26.0 + row as f32 * 13.0;
                self.rect((column as f32 * side + 1.0, y + 1.0), (side - 2.0, 11.0), packed(color));
            }
        }
        let dancers = (self.wide / 110.0).clamp(2.0, 16.0) as usize;
        for n in 0..dancers {
            let beat = step as usize / 2 + n * 3;
            let art = &DANCER[beat / 2 % 2];
            let art = if beat % 8 < 4 { flipped(art) } else { art.iter().map(|r| r.as_bytes().to_vec()).collect() };
            let colors = [(b'B', packed(hues[n % 6])), (b'N', packed(hues[(n + 3) % 6])), (b'H', [0x3a2418, 0xe8c04a, 0xb5432e, 0x15131c][n % 4])];
            let hop = (t * 8.0 * FRAC_PI_2 + n as f32).sin().abs() * 7.0;
            self.stand(&art, (n as f32 + 0.5) / dancers as f32, 22.0 + hop, 5.0, &colors, 0.0);
        }
        // Notes rise from the floor.
        for n in 0..10 {
            let way = (t * 0.16 + spread(n, 0.618_034)).fract();
            let x = self.wide * spread(n, 0.754_878) + 16.0 * (t * 2.0 + n as f32).sin();
            self.sprite(&["..KK", "..K.", "..K.", "KKK.", "KKK."], (x, self.tall * (0.95 - way)), 4.0, &[(b'K', packed(hues[n % 6]))]);
        }
    }
}
