//! An arcade, the deep sea and outer space.

use super::{Art, Canvas, Colors, Wanted, chance, flipped, packed, spread, turned};

const ALIENS: [[&str; 8]; 2] = [
    ["..G.....G..", "...GGGGG...", "..GGGGGGG..", ".GGKGGGKGG.", "GGGGGGGGGGG", "G.GGGGGGG.G", "G.G.....G.G", "..GG...GG.."],
    ["..G.....G..", "G..GGGGG..G", "G.GGGGGGG.G", "GGGKGGGKGGG", "GGGGGGGGGGG", "..GGGGGGG..", "..G.....G..", ".G.......G."],
];
const BOOM: [&str; 8] = ["W..W...W..W", ".W..W.W..W.", "...Y...Y...", "WW..O.O..WW", "....O.O....", "..Y.....Y..", ".W..W.W..W.", "W..W...W..W"];
const SHIP: [&str; 6] = [".....C.....", "....CCC....", "....CWC....", ".CCCCCCCCC.", "CCCCCCCCCCC", "CC.CC.CC.CC"];
const SPOOK: [[&str; 12]; 2] = [
    [
        "....MMMMM....", "..MMMMMMMMM..", ".MMMMMMMMMMM.", ".MWWWMMMWWWM.", "MMWWKKMMWWKKM", "MMWWKKMMWWKKM", "MMWWWMMMWWWMM", "MMMMMMMMMMMMM",
        "MMMMMMMMMMMMM", "MMMMMMMMMMMMM", "MM.MMM.MMM.MM", "M...M...M...M",
    ],
    [
        "....MMMMM....", "..MMMMMMMMM..", ".MMMMMMMMMMM.", ".MWWWMMMWWWM.", "MMWWKKMMWWKKM", "MMWWKKMMWWKKM", "MMWWWMMMWWWMM", "MMMMMMMMMMMMM",
        "MMMMMMMMMMMMM", "MMMMMMMMMMMMM", "MMM.MMMMM.MMM", ".M...M.M...M.",
    ],
];
/// Columns and rows of four squares each.
const PIECES: [([(usize, usize); 4], u32); 7] = [
    ([(0, 0), (1, 0), (2, 0), (3, 0)], 0x5ff0ff), ([(0, 0), (1, 0), (0, 1), (1, 1)], 0xffe14d), ([(0, 0), (1, 0), (2, 0), (1, 1)], 0xd44dff),
    ([(0, 0), (0, 1), (0, 2), (1, 2)], 0xff9a3c), ([(1, 0), (1, 1), (1, 2), (0, 2)], 0x4d9dff), ([(0, 0), (1, 0), (1, 1), (2, 1)], 0xff5d8f),
    ([(1, 0), (2, 0), (0, 1), (1, 1)], 0x7ee08a),
];

/// Opens and closes its mouth to the right.
pub fn muncher(step: u32) -> Art {
    let open = [0.05, 0.45, 0.85, 0.45][step as usize % 4];
    (0..13)
        .map(|y| {
            let part = |x: i32| {
                let (dx, dy) = ((x - 6) as f32, (y - 6) as f32);
                let eye = (x, y) == (7, 3) || (x, y) == (7, 2);
                match dx.hypot(dy) {
                    far if far > 6.4 || (dx > -1.0 && dy.abs() <= (dx + 1.0) * open) => b'.',
                    _ if eye => b'K',
                    _ => b'Y',
                }
            };
            (0..13).map(part).collect()
        })
        .collect()
}

const FISH: [[&str; 7]; 2] = [
    ["....OOO.....", "O..OOOOOO...", "OOOOWOOOOOO.", "OOOOWOOOKOOO", "OOOOWOOOOOO.", "O..OOOOOO...", "....OO......"],
    ["....OOO.....", "...OOOOOO...", ".OOOWOOOOOO.", "OOOOWOOOKOOO", ".OOOWOOOOO..", "...OOOOOO...", ".....OO....."],
];
pub const SHOALS: [Colors; 4] = [&[], &[(b'O', 0x5fe3c0), (b'W', 0xffe14d)], &[(b'O', 0xd38bff)], &[(b'O', 0xffe14d), (b'W', 0x4d9dff)]];

pub fn fish(step: u32) -> Art {
    FISH[step as usize / 2 % 2].iter().map(|r| r.as_bytes().to_vec()).collect()
}

const JELLY: [[&str; 9]; 2] = [
    [
        "...MMMMM...", ".MMPPMMMMM.", "MMPMMMMMMMM", "MMMMMMMMMMM", "MMMMMMMMMMM", ".M.M.M.M.M.", ".M..M.M..M.", "..M.M.M.M..", ".M..M..M.M.",
    ],
    [
        "....MMM....", "..MPPMMMM..", "..MPMMMMM..", "..MMMMMMM..", "..MMMMMMM..", "...M.M.M...", "...M.M.M...", "....M.M....", "....M.M....",
    ],
];
const CRAB: [[&str; 7]; 2] = [
    ["RR.......RR", "R.R.W.W.R.R", ".RR.K.K.RR.", "..RRRRRRR..", ".RRRRRRRRR.", "R.RRRRRRR.R", "R.R.....R.R"],
    ["...........", "RRR.W.W.RRR", "R.R.K.K.R.R", "..RRRRRRR..", ".RRRRRRRRR.", ".RRRRRRRRR.", "R..R...R..R"],
];
const WHALE: [&str; 10] = [
    ".............BBBBBB.....", "BB.......BBBBBBBBBBBBB..", "BBBB...BBBBBBBBBBBBBBBB.", ".BBBBBBBBBBBBBBBBBBBBBBB", "..BBBBBBBBBBBBBBBBBBKBBB",
    "...BBBBBBBBBBBBBBBBBBBBB", "......BBBBBBBBBBWWWWWWW.", "........BBBBBWWWWWWWWW..", "..........BBB.WWWWW.....", ".........BBB............",
];
const SUB: [&str; 11] = [
    "..........YYY.........", "..........Y...........", "..........Y...........", "........YYYYYY........", "........YYYYYY........", "...YYYYYYYYYYYYYYY....",
    "..YYYYYYYYYYYYYYYYYY..", ".YYYYCCYYYCCYYYCCYYYY.", ".YYYYCCYYYCCYYYCCYYYYY", "..OOOOOOOOOOOOOOOOOO..", "...OOOOOOOOOOOOOOOO...",
];
const ANGLER: [&str; 8] = [
    "........FFFF...", ".......F....LL.", "F...FFFFFFF.LL.", "FF.FFFFFFWKF...", "FFFFFFFFFFFFF..", "FF.FFFFFW.W.W..", "F..FFFFF.W.W.F.", "....FFFFFFFFF..",
];
const CHEST: [[&str; 8]; 2] = [
    [".........", ".........", ".........", "TTTTTTTTT", "TTTTYTTTT", "TTTTYTTTT", "TTTTTTTTT", "TTTTTTTTT"],
    [".TTTTTTT.", "TTTTTTTTT", "T.......T", ".YYWYYCY.", "TTTTTTTTT", "TTTTYTTTT", "TTTTTTTTT", "TTTTTTTTT"],
];
const OCTOPUS: [[&str; 10]; 2] = [
    [
        "....VVVVV....", "..VVVVVVVVV..", "..VVVVVVVVV..", "..VWWVVVWWV..", "..VWKVVVWKV..", "..VVVVVVVVV..", "..VVVKKKVVV..", ".VV.VV.VV.VV.",
        "VV..V...V..VV", "V..VV...VV..V",
    ],
    [
        "....VVVVV....", "..VVVVVVVVV..", "..VVVVVVVVV..", "..VWWVVVWWV..", "..VKWVVVKWV..", "..VVVVVVVVV..", "..VVVKKKVVV..", "..VV.VVV.VV..",
        "..V..V.V..V..", ".VV.VV.VV.VV.",
    ],
];

const ROCKET: [&str; 9] = [
    "........RR............", "........RRR...........", ".......WWWWWWWWWW.....", "......WWWWWWWCCWWRR...", "....EEWWWWWWCCCCWWRRRR", "......WWWWWWWCCWWRR...",
    ".......WWWWWWWWWW.....", "........RRR...........", "........RR............",
];
const FLAMES: [[&str; 5]; 3] = [[".....", "..OO.", "OYYY.", "..OO.", "....."], [".....", ".OOO.", "YYWY.", ".OOO.", "....."], ["...O.", ".OYO.", "OYWY.", ".OYO.", "...O."]];

pub fn rocket(step: u32) -> Art {
    let mut rocket: Art = ROCKET.iter().map(|r| r.as_bytes().to_vec()).collect();
    super::lay(&mut rocket, &FLAMES[step as usize % 3], (0, 2));
    rocket
}

const UFO: [&str; 6] = ["......CCCC......", "....CCCCCCCC....", "....CCGGCGGC....", "..EEEEEEEEEEEE..", "EEYEEYEEEEYEEYEE", "..FFFFFFFFFFFF.."];
const COW: [[&str; 7]; 2] = [
    ["..........E.E", "WWWWWKKWWWWWW", "WWKWWKKWWWWKW", "W.WWWWWWWWWPP", "W.WWKKWWWW.PP", "..W.W..W.W...", "..K.K..K.K..."],
    [".............", "WWWWWKKWWWE.E", "WWKWWKKWWWWWW", "W.WWWWWWWWWKW", "..WWKKWWW.WPP", "..W.W..W.W.PP", "..K.K..K.K..."],
];
const ASTRONAUT: [&str; 10] =
    ["..WWWWW..", ".WNNNNCW.", ".WNNNNNW.", "..WWWWW..", "WWWRWWWWW", "W.WWWBW.W", "E.WWWWW.E", "..WW.WW..", "..WW.WW..", "..EE.EE.."];

impl Canvas {
    /// Pieces fall into a well until it is full, and then it starts again.
    fn well(&mut self, (x, y): (f32, f32), cell: f32, step: u32) {
        const WIDE: usize = 10;
        const TALL: usize = 18;
        const EACH: u32 = 10;
        let (round, now) = (step / (EACH * 22), step % (EACH * 22));
        let mut well = [[0u32; WIDE]; TALL];
        for n in 0..=now / EACH {
            let (squares, color) = PIECES[(chance(round, n) * 7.0) as usize % 7];
            let wide = squares.iter().map(|s| s.0).max().unwrap_or(0) + 1;
            let free = |well: &[[u32; WIDE]; TALL], left: usize, down: usize| {
                squares.iter().all(|s| well.get(down + s.1).is_some_and(|row| row[left + s.0] == 0))
            };
            let fall = |left: usize| (0..TALL).take_while(|&down| free(&well, left, down)).last();
            let Some((left, down)) = (0..=WIDE - wide).filter_map(|left| Some((left, fall(left)?))).max_by_key(|l| l.1) else { break };
            let falling = n == now / EACH;
            let down = if falling { down * (now % EACH) as usize / EACH as usize } else { down };
            squares.iter().for_each(|s| well[down + s.1][left + s.0] = color);
            if !falling && let Some(full) = well.iter().position(|row| row.iter().all(|c| *c != 0)) {
                well[..=full].rotate_right(1);
                well[0] = [0; WIDE];
            }
        }
        for (row, line) in well.iter().enumerate() {
            for (column, &color) in line.iter().enumerate().filter(|c| *c.1 != 0) {
                self.rect((x + column as f32 * cell, y + row as f32 * cell), (cell - 1.0, cell - 1.0), color);
            }
        }
        let (w, h) = (WIDE as f32 * cell, TALL as f32 * cell);
        for (at, size) in [((x - 5.0, y), (3.0, h + 4.0)), ((x + w + 1.0, y), (3.0, h + 4.0)), ((x - 5.0, y + h + 1.0), (w + 9.0, 3.0))] {
            self.rect(at, size, 0x9aa3b5);
        }
    }

    pub(super) fn arcade(&mut self, wanted: &Wanted, t: f32) {
        let (step, hues) = (wanted.step, wanted.hues.map(packed));
        for n in 0..50 {
            if chance(n as u32, step / 6) > 0.25 {
                self.rect((self.wide * spread(n, 0.618_034), self.tall * spread(n, 0.754_878)), (2.0, 2.0), 0xffffff);
            }
        }
        // They march to the side, come down one row, and turn.
        let (cell, across, down) = (3.4, 8, 4);
        let room = (self.wide * 0.66 - across as f32 * 52.0).max(20.0);
        let (beat, turns) = (step / 4, (room / 12.0) as u32 + 1);
        let (lap, part) = (beat / turns, beat % turns);
        let left = self.wide * 0.03 + 12.0 * if lap % 2 == 0 { part } else { turns - part } as f32;
        let top = 30.0 + 14.0 * (lap % 9) as f32;
        let (shot, shooting) = (step / 20, (step % 20) as f32 / 20.0);
        let hit = (chance(shot, 9) * (across * down) as f32) as usize;
        for n in 0..across * down {
            let at = (left + (n % across) as f32 * 52.0, top + (n / across) as f32 * 40.0);
            let color = [hues[4], hues[5], hues[2], hues[3]][n / across];
            if n == hit && shooting > 0.8 {
                self.sprite(&BOOM, at, cell, &[]);
            } else {
                self.sprite(&ALIENS[beat as usize % 2], at, cell, &[(b'G', color)]);
            }
        }
        let target = (left + (hit % across) as f32 * 52.0 + 18.0, top + (hit / across) as f32 * 40.0);
        let ship = (target.0 - 20.0, self.tall - 92.0);
        self.sprite(&SHIP, ship, 3.6, &[]);
        if shooting < 0.8 {
            let y = ship.1 + (target.1 - ship.1) * shooting / 0.8;
            self.rect((target.0 - 1.5, y), (4.0, 14.0), 0xffe14d);
        }

        self.well((self.wide * 0.8, (self.tall - 18.0 * 15.0) * 0.4), 15.0, step);

        // The chase runs along the bottom, and back the other way round.
        let time = t / 11.0;
        let back = (time as u32) % 2 == 1;
        let long = self.wide + 360.0;
        let x = time.fract() * long - 60.0;
        let foot = self.tall - 34.0;
        let wide = self.wide;
        let place = |x: f32| if back { wide - x } else { x };
        for n in 0..(self.wide / 26.0) as i32 {
            let dot = (n as f32 + 0.5) * 26.0;
            if dot > x + 30.0 {
                let side = if n % 9 == 4 { 11.0 } else { 4.0 };
                let at = (place(dot) - side / 2.0, foot + 16.0 - side / 2.0);
                self.rect(at, (side, side), 0xffd9a8);
            }
        }
        let spooks: Vec<_> = (0..4).map(|n| (place(x - 70.0 - n as f32 * 46.0), [hues[0], hues[4], hues[5], 0xff9a3c][n])).collect();
        let hero = if back { flipped(&muncher(step)) } else { muncher(step) };
        self.middle(&hero, (place(x), foot + 16.0), 2.8, &[]);
        for (x, color) in spooks {
            self.middle(&SPOOK[step as usize / 2 % 2], (x, foot + 15.0), 2.8, &[(b'M', color)]);
        }

        // In the middle, as titles are along the top.
        let under = self.tall * 0.62 + 26.0;
        self.words(&format!("1UP {:06}", step / 20 * 30 % 1_000_000), (self.wide * 0.5 - 124.0, under), 2.0, |_| (0xffffff, 0.0));
        self.words("HI 009001", (self.wide * 0.5 + 18.0, under), 2.0, |_| (hues[4], 0.0));
        if step % 12 < 8 {
            self.words("INSERT COIN", (self.wide * 0.5 - 100.0, self.tall * 0.62), 3.2, |_| (hues[2], 0.0));
        }
    }

    pub(super) fn sea(&mut self, step: u32, t: f32) {
        // Light from above, that wanders with the waves.
        self.faint(0.1, |c| {
            for n in 0..7 {
                let x = c.wide * (n as f32 + 0.5) / 7.0 + 46.0 * (t * 0.3 + n as f32 * 1.3).sin();
                for row in 0..(c.tall / 8.0) as i32 {
                    let down = row as f32 * 8.0;
                    c.rect((x - down * 0.3, down), (26.0 + down * 0.16 + 8.0 * (t * 0.8 + n as f32).sin(), 8.0), 0x9fe8ff);
                }
            }
        });
        let x = self.pass(t, 74.0, 0.3, 340.0);
        self.faint(0.34, |c| {
            c.bent(&WHALE, (x, c.tall * 0.2 + 18.0 * (t * 0.5).sin()), 11.0, &[(b'B', 0x3f78b8), (b'W', 0xa8c8e0)], 10.0 * (t * 0.8).sin());
        });

        let sand = |x: f32| 16.0 + 6.0 * (x / 90.0).sin() + 4.0 * (x / 37.0).sin();
        for i in 0..(self.wide / 46.0) as usize + 1 {
            let x = (i as f32 + 0.3 * spread(i, 0.381)) * 46.0;
            let tall = 7 + (spread(i, 0.618_034) * 16.0) as i32;
            let color = [0x2f8f6a, 0x3fb87a, 0x1f6f5a, 0x8a5c9c][i % 4];
            for k in 0..tall {
                let lean = k as f32 * 0.9 * (t * 1.3 + i as f32 * 0.8 - k as f32 * 0.22).sin();
                let y = self.tall - sand(x) - k as f32 * 7.0;
                self.rect((x + lean, y - 7.0), (6.0, 7.0), color);
                if k % 3 == 1 {
                    let side = if k % 2 == 0 { -5.0 } else { 5.0 };
                    self.rect((x + lean + side, y - 7.0), (6.0, 4.0), color);
                }
            }
        }
        for i in 0..(self.wide / 8.0) as i32 + 1 {
            let x = i as f32 * 8.0;
            self.rect((x, self.tall - sand(x)), (8.0, 30.0), if chance(i as u32, 1) > 0.8 { 0xb89a62 } else { 0xd9b878 });
        }

        for n in 0..9 {
            let (i, cell) = (n as f32, 2.4 + 2.4 * spread(n, 0.381));
            let x = self.pass(t, 20.0 + 22.0 * spread(n, 0.754_878), spread(n, 0.618_034), 12.0 * cell);
            let y = self.tall * (0.08 + 0.72 * spread(n, 0.29)) + 12.0 * (t * 1.2 + i).sin();
            let (art, x) = if n % 2 == 0 { (fish(step + n as u32), x) } else { (flipped(&fish(step + n as u32)), self.wide - x - 12.0 * cell) };
            self.sprite(&art, (x, y), cell, SHOALS[n % 4]);
        }
        // A shoal that turns as one.
        for n in 0..26 {
            let time = t * 0.36 - 0.05 * spread(n, 0.381);
            let x = self.wide * (0.5 + 0.38 * time.sin()) + 130.0 * (spread(n, 0.618_034) - 0.5);
            let y = self.tall * (0.42 + 0.2 * (time * 1.7).sin()) + 70.0 * (spread(n, 0.754_878) - 0.5) + 4.0 * (t * 3.0 + n as f32).sin();
            let art: Art = ["B.BBB.", ".BBBBB", "B.BBB."].iter().map(|r| r.as_bytes().to_vec()).collect();
            let art = if time.cos() > 0.0 { art } else { flipped(&art) };
            self.sprite(&art, (x, y), 2.0, &[(b'B', 0x9fe8ff)]);
        }
        for n in 0..4 {
            let i = n as f32;
            let pulse = (step as usize / 5 + n) % 2;
            let x = self.wide * (0.14 + 0.25 * i) + 30.0 * (t * 0.25 + i).sin();
            let way = self.tall + 90.0;
            let y = way - (t * 11.0 + i * way * 0.31).rem_euclid(way) - 70.0;
            let color = [0xd38bff, 0xff8fd0, 0x7fa8ff, 0x5ff0d8][n];
            self.faint(0.1, |c| c.disc((x + 22.0, y + 16.0), 40.0, 5.0, color));
            self.sprite(&JELLY[pulse], (x, y), 4.0, &[(b'M', color), (b'P', 0xffffff)]);
        }

        let x = self.pass(t, 38.0, 0.7, 120.0);
        let y = self.tall * 0.6 + 12.0 * (t * 0.9).sin();
        self.sprite(&SUB, (x, y), 5.0, &[]);
        let blade = if step % 2 == 0 { 24.0 } else { 9.0 };
        self.rect((x - 4.0, y + 40.0 - blade / 2.0), (5.0, blade), 0x9aa3b5);
        for n in 0..6 {
            let way = (t * 0.8 + n as f32 / 6.0).fract();
            self.rect((x - 12.0 - 60.0 * way, y + 36.0 - 30.0 * way), (5.0, 5.0), 0x9fe8ff);
        }

        let x = self.wide - self.pass(t, 58.0, 0.5, 90.0) - 90.0;
        let y = self.tall * 0.8 - 10.0 * (t * 0.7).sin();
        let glow = 0.14 + 0.1 * (t * 2.0).sin();
        self.faint(glow, |c| c.disc((x + 10.0, y + 10.0), 46.0, 5.0, 0xfff27a));
        self.sprite(&flipped(&ANGLER), (x, y), 5.0, &[(b'L', 0xfff27a)]);

        let open = step % 72 < 30;
        let along = 0.3;
        self.stand(&CHEST[usize::from(open)], along, 12.0, 5.0, &[], 0.0);
        if open {
            for n in 0..7 {
                let way = ((step % 72) as f32 / 30.0 + n as f32 * 0.14).fract();
                let x = self.wide * along + 8.0 * (way * 9.0 + n as f32).sin() + 5.0 * n as f32 - 16.0;
                self.rect((x, self.tall - 50.0 - 190.0 * way), (6.0, 6.0), 0xbff4ff);
            }
        }
        self.stand(&OCTOPUS[step as usize / 7 % 2], 0.62, 12.0 + 5.0 * (t * 1.1).sin(), 5.0, &[], 6.0 * (t * 0.9).sin());
        let x = self.wide * (0.5 + 0.42 * (t * 0.12).sin());
        self.sprite(&CRAB[step as usize / 2 % 2], (x, self.tall - 40.0), 4.0, &[]);
        self.motes(46, t, 42.0, (3.0, 8.0), &[0x7fe7ff, 0xbff4ff, 0x3fb8d9]);
    }

    fn planet(&mut self, at: (f32, f32), reach: f32, bands: [u32; 3], turn: f32, ring: Option<u32>) {
        let half = |c: &mut Self, front: bool| {
            let Some(color) = ring else { return };
            c.shape(at, reach * 2.1, 4.0, |far, angle| {
                let (x, y) = (far * angle.cos(), far * angle.sin());
                let wide = x.hypot((y + x * 0.25) * 3.6);
                ((0.66..0.96).contains(&wide) && (y + x * 0.25 > 0.0) == front).then_some(color)
            });
        };
        half(self, false);
        self.shape(at, reach, 4.0, |far, angle| {
            let (x, y) = (far * angle.cos(), far * angle.sin());
            let band = (y * 3.2 + 0.35 * ((x + turn) * 5.0).sin() + 6.0) as usize;
            (far < 1.0).then(|| if far > 0.8 && x - y > 0.9 { 0xffffff } else { bands[band % 3] })
        });
        half(self, true);
    }

    pub(super) fn space(&mut self, wanted: &Wanted, t: f32) {
        let step = wanted.step;
        for n in 0..120 {
            let near = 1 + n % 3;
            let wide = self.wide + 6.0;
            let x = wide - (spread(n, 0.618_034) * wide + t * 7.0 * (near * near) as f32).rem_euclid(wide) - 3.0;
            let side = near as f32 * if chance(n as u32, step / 5) > 0.12 { 1.2 } else { 2.0 };
            let color = [0xffffff, 0xc9d6ff, 0xffe9a8, 0x82aaff][n % 4];
            self.rect((x, spread(n, 0.754_878) * self.tall), (side, side), color);
        }
        self.planet((self.wide * 0.8, self.tall * 0.26), 66.0, [0xe8b06a, 0xc9844a, 0xf2d09a], t * 0.12, Some(0xd8c8ff));
        self.planet((self.wide * 0.12, self.tall * 0.62), 38.0, [0x4d9dff, 0x3fb87a, 0x7fc8ff], t * 0.3, None);
        let moon = (self.wide * 0.12 + 74.0 * (t * 0.5).cos(), self.tall * 0.62 + 20.0 * (t * 0.5).sin());
        self.disc(moon, 9.0, 3.0, 0xd8dce8);

        for n in 0..3u32 {
            let time = t / 2.6 + n as f32 / 3.0;
            let (round, part) = (time as u32, time.fract());
            if part < 0.3 {
                let from = (self.wide * chance(round, n + 3), self.tall * 0.5 * chance(round, n + 17));
                for i in 0..14 {
                    let way = part * 900.0 - i as f32 * 7.0;
                    self.rect((from.0 + way, from.1 + way * 0.4), (6.0, 3.0), if i < 4 { 0xffffff } else { 0x82aaff });
                }
            }
        }

        // Ground to stand on, with craters, and cows that should not be here.
        for i in 0..(self.wide / 6.0) as i32 + 1 {
            let x = i as f32 * 6.0;
            let high = 24.0 + 8.0 * (x / 130.0).sin() + 3.0 * (x / 41.0).sin();
            let pit = f32::from((x / 29.0).sin() > 0.8);
            self.rect((x, self.tall - high + pit * 6.0), (6.0, 50.0), 0x7c8299);
            self.rect((x, self.tall - high + pit * 6.0), (6.0, 4.0), 0xb4bace);
        }
        for (n, along) in [0.2, 0.36, 0.72].into_iter().enumerate() {
            let art = &COW[(step as usize / 14 + n) % 2];
            self.stand(art, along, 24.0, 4.0, &[], 0.0);
        }

        // Comes, takes the cow, and brings another next time.
        let (round, part) = ((t / 15.0) as u32, (t / 15.0).fract());
        let goal = self.wide * (0.44 + 0.14 * chance(round, 5));
        let over = self.tall * 0.34;
        let (x, y) = match part {
            p if p < 0.22 => (goal * p / 0.22 - 90.0 * (1.0 - p / 0.22), over - 120.0 * (1.0 - p / 0.22)),
            p if p < 0.78 => (goal + 5.0 * (t * 3.0).sin(), over + 4.0 * (t * 2.2).cos()),
            p => (goal + (self.wide - goal + 120.0) * ((p - 0.78) / 0.22).powi(2), over - 190.0 * (p - 0.78) / 0.22),
        };
        let lift = ((part - 0.34) / 0.4).clamp(0.0, 1.0);
        let ground = self.tall - 52.0;
        if (0.26..0.76).contains(&part) {
            self.faint(if step % 2 == 0 { 0.2 } else { 0.26 }, |c| {
                for row in 0..((ground + 28.0 - y - 22.0) / 6.0).max(0.0) as i32 {
                    let down = row as f32 * 6.0;
                    let wide = 30.0 + down * 0.34;
                    c.rect((x - wide / 2.0, y + 22.0 + down), (wide, 6.0), if (row + step as i32) % 6 < 2 { 0xeaffb0 } else { 0xa8ff6a });
                }
            });
        }
        if part < 0.74 {
            let art = turned(&COW[0], if lift > 0.0 { step / 5 } else { 0 });
            let at = (goal + 6.0 * (lift * 20.0).sin(), ground + 14.0 - (ground - y - 26.0) * lift);
            self.middle(&art, at, 4.0 * (1.0 - lift * 0.45), &[]);
        }
        let lamps = if step % 4 < 2 { [(b'Y', 0xffe14d)] } else { [(b'Y', 0xff4d5e)] };
        self.middle(&UFO, (x, y), 6.0, &lamps);

        let x = self.pass(t, 21.0, 0.4, 100.0);
        self.sprite(&rocket(step), (x, self.tall * 0.14 + 20.0 * (t * 0.8).sin()), 4.2, &[]);
        let at = (self.wide * (0.56 + 0.12 * (t * 0.11).sin()), self.tall * (0.66 + 0.08 * (t * 0.17).cos()));
        self.middle(&turned(&ASTRONAUT, step / 12), at, 5.0, &[]);
    }
}
