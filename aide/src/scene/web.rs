//! The internet as it was: Nyan Cat, and everything from around 2008 at once.

use super::{Art, Canvas, Colors, Wanted, chance, flipped, lay, packed, spread};
use std::sync::LazyLock;

const TART: [&str; 18] = [
    "..KKKKKKKKKKKKKKKKK..", ".KTTTTTTTTTTTTTTTTTK.", "KTTTPPPPPPPPPPPPPTTTK", "KTTPPPPPPDPPDPPPPPTTK", "KTPPDPPPPPPPPPPPPPPTK",
    "KTPPPPPPPPPPPPDPPPPTK", "KTPPPPPPPPPPPPPPPPPTK", "KTPPPPPPDPPPPPPPPPPTK", "KTPPPPPPPPPPPPPPPPPTK", "KTPPPDPPPPPPPPPPPPPTK",
    "KTPPPPPPPPPPPPPPPPPTK", "KTPDPPPPPPPPPPPPPPPTK", "KTPPPPPPDPPPPPPPPPPTK", "KTPPPPPPPPPPPPPPPPPTK", "KTTPDPPPPPPPPPPPPPTTK",
    "KTTTPPPPPPPPPPPPPTTTK", ".KTTTTTTTTTTTTTTTTTK.", "..KKKKKKKKKKKKKKKKK..",
];
const HEAD: [&str; 13] = [
    "..KK........KK..", ".KGGK......KGGK.", ".KGGGK....KGGGK.", ".KGGGGKKKKGGGGK.", ".KGGGGGGGGGGGGK.", "KGGGGGGGGGGGGGGK", "KGGGWKGGGGGWKGGK",
    "KGGGKKGGGKGKKGGK", "KGCCGGGGGGGGGCCK", "KGCCGKGGKGGKGCCK", ".KGGGKKKKKKKGGK.", "..KGGGGGGGGGGK..", "...KKKKKKKKKK...",
];
const PAW: [&str; 3] = ["KGGK", "KGGK", ".KK."];
const TAILS: [[&str; 5]; 3] = [
    ["KKKK...", "KGGKK..", "KKGGKKK", ".KKGGGG", "..KKKKK"],
    [".......", "KKKKKKK", "KGGGGGG", "KKKKKKK", "......."],
    ["..KKKKK", ".KKGGGG", "KKGGKKK", "KGGKK..", "KKKK..."],
];
/// Each step of the run: tail, how far body and head sit from their place, and how far the paws have swung.
const RUN: [(usize, i32, (i32, i32), i32); 6] =
    [(0, 0, (0, 0), 0), (1, 0, (1, 0), 1), (2, 1, (1, 1), 2), (2, 1, (1, 1), 1), (1, 1, (0, 1), 0), (0, 0, (0, 0), -1)];
pub const TART_COLORS: Colors =
    &[(b'K', 0), (b'T', 0xffcc99), (b'P', 0xff99ff), (b'D', 0xff3399), (b'G', 0x999999), (b'W', 0xffffff), (b'C', 0xff9999)];
const TRAIL: [u32; 6] = [0xff2a2a, 0xff9900, 0xffff00, 0x33ff00, 0x0099ff, 0x6633ff];

static CATS: LazyLock<[Art; 6]> = LazyLock::new(|| {
    RUN.map(|(tail, body, head, paws)| {
        let mut cat = vec![vec![b'.'; 34]; 22];
        lay(&mut cat, &TAILS[tail], (0, 7 + body));
        [6, 11, 21, 26].iter().for_each(|x| lay(&mut cat, &PAW, (x + paws, 17 + body)));
        lay(&mut cat, &TART, (6, body));
        lay(&mut cat, &HEAD, (16 + head.0, 5 + head.1));
        cat
    })
});

const BURST: [[&str; 5]; 6] = [
    [".....", ".....", "..W..", ".....", "....."],
    [".....", "..W..", ".W.W.", "..W..", "....."],
    ["..W..", "..W..", "WW.WW", "..W..", "..W.."],
    ["..W..", ".....", "W.W.W", ".....", "..W.."],
    [".W.W.", "W...W", ".....", "W...W", ".W.W."],
    ["..W..", ".....", "W...W", ".....", "..W.."],
];
const DONUT: [&str; 9] = [
    "..PPPPP..", ".PPCPPYP.", "PPPPPPPPP", "PYPP.PPCP", "PPP...PPP", "TPPP.PPPT", "TTPCPPYTT", ".TTTTTTT.", "..TTTTT..",
];
const MILK: [&str; 10] =
    ["..WWWW..", "..EEEE..", ".WWWWWW.", "WWWWWWWW", "WBBBBBBW", "WBWWWWBW", "WBBBBBBW", "WWWWWWWW", "WWWWWWWW", "WWWWWWWW"];

pub fn nyan(step: u32) -> Art {
    CATS[step as usize % 6].clone()
}

const FACE: [&str; 17] = [
    ".....KKKKKKKK.....", "...KKYYYYYYYYKK...", "..KYYYYYYYYYYYYK..", ".KYYYYYYYYYYYYYYK.", ".KYYYYYYYYYYYYYYK.", "KYYYYYYYYYYYYYYYYK",
    "KYYYYYYYYYYYYYYYYK", "KYYYYYYYYYYYYYYYYK", "KYYYYYYYYYYYYYYYYK", "KYYYYYYYYYYYYYYYYK", "KYYYYYYYYYYYYYYYYK", "KYYYYYYYYYYYYYYYYK",
    ".KYYYYYYYYYYYYYYK.", ".KYYYYYYYYYYYYYYK.", "..KYYYYYYYYYYYYK..", "...KKYYYYYYYYKK...", ".....KKKKKKKK.....",
];
const EYEBALL: [&str; 6] = [".KKKK.", "KWWWWK", "KWWWWK", "KWWWWK", "KWWWWK", ".KKKK."];
const MOUTHS: [&[&str]; 4] = [
    &["KKKKKKKKKK", ".KPPPPPK..", "..KPPPK...", "..KPPPK...", "...KKK...."],
    &[".KK...KK..", "K..KKK..KK", ".........."],
    &["KKKKKKKKKKK", "KWWWWWWWWWK", ".KWWWWWWWK.", "..KKKKKKK.."],
    &["...KKKK...", "..KRRRRK..", "..KRRRRK..", "...KKKK..."],
];

/// A face with eyes that roll each their own way.
pub fn derp(step: u32, kind: usize) -> Art {
    let mut face: Art = FACE.iter().map(|r| r.as_bytes().to_vec()).collect();
    for (at, way, lag) in [((1, 3), 1.0, 0.0), ((10, 2), -1.3, 2.0)] {
        lay(&mut face, &EYEBALL, at);
        let turn = step as f32 * 0.9 * way + lag + kind as f32;
        lay(&mut face, &["KK", "KK"], (at.0 + 2 + (turn.cos() * 1.4).round() as i32, at.1 + 2 + (turn.sin() * 1.4).round() as i32));
    }
    lay(&mut face, MOUTHS[kind % 4], (4, 10));
    face
}

const LOLCAT: [&str; 11] = [
    "KK........KK", "KOK......KOK", "KOOKKKKKKOOK", "KOOOTOOTOOOK", "KOGGKOOGGKOK", "KOGGKOOGGKOK", "KOOOOPPOOOOK", "KWWKWKKWKWWK", "KOOWKWWKWOOK",
    ".KOOOOOOOOK.", "..KKKKKKKK..",
];
const OWL: [&str; 12] = [
    "..WW....WW..", "..WWWWWWWW..", ".WEEEWWEEEW.", "WEYYYEEYYYEW", "WEYKYEEYKYEW", "WEYYYEEYYYEW", ".WEEEOOEEEW.", "WWWWWOOWWWWW", "WWEWWEEWWEWW",
    "WWWEWWWWEWWW", ".WWWWWWWWWW.", "...OO..OO...",
];
const BANANA: [&str; 14] = [
    "....TT....", "...YYY....", "..YYYYY...", "..YKYYKY..", "..YYYYYY..", "W.YKYYKYY.", ".KYYKKYYYK", "..YYYYYY.K", "..YYYYYY.W", "..YYYYY...",
    "...YYYY...", "...K..K...", "..KK..K...", "......KK..",
];
const COPTER: [&str; 9] = [
    "............F...........", ".........EEEEEEE........", "F.......EEEEECCCEE......", "FFEEEEEEEEEEECCCCEE.....", "F.EEEEEEEEEEEECCCCEE....",
    "........EEEEEEEEEEEE....", ".........EEEEEEEEEE.....", "..........F.....F.......", ".......FFFFFFFFFFFFF....",
];
const SHOUTS: [&str; 16] = [
    "DERP", "LOL", "O RLY?", "FAIL", "PWNED", "OVER 9000!", "ROFL", "ZOMG", "HERP DERP", "1337", "NOOB", "FIRST!", "KTHXBAI", "EPIC WIN", "W00T",
    "WTF?",
];
const ERRORS: [(&str, &str); 4] = [("ERROR", "U MAD?"), ("DERP.EXE", "OH NOES!"), ("ERROR 404", "BRAIN?"), ("WARNING", "TOO EPIC")];

impl Canvas {
    fn cat(&mut self, (x, y): (f32, f32), cell: f32, step: u32) {
        // The trail is in pieces that go up and down in turn, as if it flew with the cat.
        let (piece, band) = (8.0 * cell, 3.0 * cell);
        let count = ((x + 8.0 * cell) / piece).ceil().max(0.0) as i32;
        for i in 0..count {
            let up = if (i + (step / 2) as i32) % 2 == 0 { 0.0 } else { cell };
            for (row, &color) in TRAIL.iter().enumerate() {
                self.rect((x + 8.0 * cell - (i + 1) as f32 * piece, y + up + row as f32 * band), (piece, band), color);
            }
        }
        self.sprite(&CATS[step as usize % 6], (x, y), cell, TART_COLORS);
    }

    pub(super) fn nyan(&mut self, step: u32, t: f32) {
        for n in 0..34 {
            let (near, wide) = (1.0 + (n % 3) as f32, self.wide + 20.0);
            let x = wide - (spread(n, 0.618_034) * wide + t * 46.0 * near).rem_euclid(wide) - 10.0;
            let frame = (step as usize / 2 + n) % 6;
            self.sprite(&BURST[frame], (x, spread(n, 0.754_878) * self.tall), 1.4 + near * 0.5, &[]);
        }
        for (n, art) in [&DONUT[..], &MILK, &DONUT, &MILK].into_iter().enumerate() {
            let x = self.wide - self.pass(t, 17.0 + 5.0 * n as f32, spread(n, 0.381), 40.0) - 40.0;
            let y = self.tall * (0.12 + 0.24 * n as f32) + 22.0 * (t * 0.8 + n as f32 * 2.0).sin();
            let art = super::turned(art, step / 6 + n as u32);
            self.sprite(&art, (x, y), 2.6, &[(b'T', 0xd9a066)]);
        }
        // One far away, one near, and one that is in a hurry.
        for (seconds, from, down, cell) in [(19.0, 0.55, 0.2, 1.6), (13.0, 0.0, 0.62, 4.2), (7.0, 0.3, 0.86, 2.2)] {
            let x = self.pass(t, seconds, from, 34.0 * cell + self.wide * 0.35);
            self.cat((x, (self.tall - 22.0 * cell) * down + 16.0 * (t * 1.7 + from * 9.0).sin()), cell, step);
        }
    }

    /// A message nobody asked for.
    fn popup(&mut self, (x, y): (f32, f32), (title, words): (&str, &str)) {
        self.rect((x, y), (150.0, 78.0), 0x0a3fb8);
        self.rect((x + 3.0, y + 18.0), (144.0, 57.0), 0xece9d8);
        self.rect((x + 133.0, y + 3.0), (13.0, 13.0), 0xe0402a);
        self.words("X", (x + 136.0, y + 6.0), 1.4, |_| (0xffffff, 0.0));
        self.words(title, (x + 6.0, y + 5.0), 1.6, |_| (0xffffff, 0.0));
        self.disc((x + 20.0, y + 37.0), 10.0, 2.0, 0xe0402a);
        self.words("X", (x + 15.0, y + 32.0), 2.0, |_| (0xffffff, 0.0));
        self.words(words, (x + 38.0, y + 32.0), 2.0, |_| (0x15131c, 0.0));
        self.rect((x + 54.0, y + 54.0), (42.0, 15.0), 0x8a8a80);
        self.rect((x + 55.0, y + 55.0), (40.0, 13.0), 0xfafaf4);
        self.words("OK", (x + 66.0, y + 57.0), 1.6, |_| (0x15131c, 0.0));
    }

    pub(super) fn derp(&mut self, wanted: &Wanted, t: f32) {
        let (step, hues) = (wanted.step, wanted.hues.map(packed));
        self.faint(0.2, |c| c.mandala(wanted.hues, t * 0.8, 6.0, 12.0));

        // Words that pop up somewhere, hop for a while and are gone.
        for n in 0..9u32 {
            let time = t / 3.2 + n as f32 / 9.0;
            let (round, part) = (time as u32, time.fract());
            let words = SHOUTS[(chance(n, round) * 16.0) as usize % 16];
            let cell = 2.0 + 2.6 * chance(round, n + 40);
            let room = (self.wide - words.len() as f32 * 6.0 * cell, self.tall - 60.0);
            let at = (room.0 * chance(n + 7, round), 15.0 + room.1 * chance(round, n + 91));
            if part > 0.06 && part < 0.9 {
                self.words(words, at, cell, |i| (hues[(i + n as usize + step as usize / 2) % 6], 5.0 * (t * 9.0 + i as f32).sin()));
            }
        }

        // A window that left copies of itself behind, as they did when the computer hung.
        for n in 0..2u32 {
            let time = t / 9.0 + n as f32 * 0.5;
            let (round, part) = (time as u32, time.fract());
            let from = (self.wide * 0.7 * chance(round, n + 11), self.tall * 0.5 * chance(round, n + 23));
            let copies = (part * 26.0) as i32;
            for i in (copies - 14).max(0)..=copies.min(16) {
                let i = i as f32;
                self.popup((from.0 + i * 11.0, from.1 + 26.0 * (i * 0.5).sin() + i * 5.0), ERRORS[(round + n) as usize % 4]);
            }
        }

        let x = self.pass(t, 16.0, 0.1, 190.0);
        let y = self.tall * 0.1 + 14.0 * (t * 2.0).sin();
        let blades = if step % 2 == 0 { ("ROFL", "    :ROFL") } else { ("    ROFL:", "") };
        for words in [blades.0, blades.1] {
            self.words(words, (x + 14.0, y - 14.0), 2.2, |_| (0xffffff, 0.0));
        }
        self.sprite(&COPTER, (x, y), 5.0, &[]);
        self.words("LOL", (x + 42.0, y + 21.0), 1.8, |_| (0x15131c, 0.0));

        let dance = |n: usize| (step as usize / 2 + n).is_multiple_of(2);
        for n in 0..4 {
            let art = if dance(n) { BANANA.iter().map(|r| r.as_bytes().to_vec()).collect() } else { flipped(&BANANA) };
            self.stand(&art, 0.08 + 0.05 * n as f32, 20.0 + if dance(n) { 0.0 } else { 7.0 }, 4.0, &[], 0.0);
        }
        let hop = (t * 5.0).sin().abs() * 8.0;
        self.stand(&LOLCAT, 0.5, 20.0 + hop, 5.0, &[(b'T', 0xc46a1e)], 0.0);
        self.words("I CAN HAS CODE?", (self.wide * 0.5 - 92.0, self.tall - 112.0), 2.0, |i| (0xffffff, 2.0 * (t * 4.0 + i as f32).sin()));
        let blink = step % 26 < 2;
        self.stand(&OWL, 0.9, 20.0, 5.0, if blink { &[(b'Y', 0xffffff), (b'K', 0x9aa3b5)] } else { &[] }, 9.0 * (t * 1.5).sin());
        self.words(if step % 32 < 16 { "O RLY?" } else { "YA RLY!" }, (self.wide * 0.9 - 62.0, self.tall - 102.0), 2.4, |_| (0xffffff, 0.0));

        // Faces that bounce from wall to wall, and never quite hit the corner.
        for n in 0..5usize {
            let cell = 3.0 + 1.1 * (n % 3) as f32;
            let side = 18.0 * cell;
            let bounce = |way: f32, room: f32| room * (1.0 - (way.rem_euclid(2.0) - 1.0).abs());
            let x = bounce(t * (0.07 + 0.013 * n as f32) + spread(n, 0.618_034) * 2.0, (self.wide - side).max(1.0));
            let y = bounce(t * (0.11 + 0.017 * n as f32) + spread(n, 0.381) * 2.0, (self.tall - side).max(1.0));
            let skins: [Colors; 5] = [&[], &[(b'Y', 0x7dff5a)], &[(b'Y', 0xff8fd0)], &[(b'Y', 0x5ff0ff)], &[(b'Y', 0xffa64d)]];
            self.sprite(&derp(step, n), (x, y), cell, skins[n]);
        }

        // Under construction, like every page then.
        let foot = self.tall - 16.0;
        self.rect((0.0, foot), (self.wide, 16.0), 0xffe14d);
        for i in -1..(self.wide / 28.0) as i32 + 2 {
            for row in 0..4 {
                self.rect((i as f32 * 28.0 + (t * 16.0) % 28.0 - row as f32 * 4.0, foot + row as f32 * 4.0), (14.0, 4.0), 0x15131c);
            }
        }
        let count = format!("{:07}", 1337 + step / 11);
        self.rect((self.wide * 0.7 - 6.0, foot - 24.0), (100.0, 20.0), 0x15131c);
        self.words(&count, (self.wide * 0.7, foot - 19.0), 2.1, |_| (0x39ff14, 0.0));
    }
}
