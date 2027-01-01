//! AIDE: makes the finished picture look like that of an old screen. It can bulge, as through a fisheye lens: the middle is
//! larger and lines curve, but the edges stay where they are, so nothing is cut off. And it can have scanlines, which
//! follow the curve. This file is ours.

use crate::core::{Point, Rectangle, Size};
use std::sync::atomic::{AtomicU32, Ordering};

/// How much is taken from the distance to the middle, in the middle, at full strength.
const BEND: f32 = 0.2;
/// How much darker and lighter scanlines get, at full strength.
const DARK: f32 = 1.0;
const LIGHT: f32 = 0.12;
/// From one scanline to the next, in pixels at a scale of 1.
const APART: f32 = 3.0;
/// From this many pixels on, several threads share the work.
const MANY: usize = 200_000;

static NOW: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// Both from 0, which is off, to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lens {
    pub fisheye: f32,
    pub scanlines: f32,
}

pub fn set(lens: Lens) {
    for (now, new) in NOW.iter().zip([lens.fisheye, lens.scanlines]) {
        now.store(new.to_bits(), Ordering::Relaxed);
    }
}

pub fn now() -> Lens {
    let [fisheye, scanlines] = [0, 1].map(|i: usize| f32::from_bits(NOW[i].load(Ordering::Relaxed)));
    Lens { fisheye, scanlines }
}

/// What is shown at a place of the window, such as under the pointer.
pub fn at(shown: Point, size: Size) -> Point {
    let inside = Rectangle::with_size(size).contains(shown);
    let bend = now().fisheye * BEND;
    if bend == 0.0 || !inside {
        return shown;
    }
    let (x, y) = (shown.x / size.width * 2.0 - 1.0, shown.y / size.height * 2.0 - 1.0);
    let by = 1.0 - bend * (1.0 - x * x) * (1.0 - y * y);
    Point::new((x * by + 1.0) / 2.0 * size.width, (y * by + 1.0) / 2.0 * size.height)
}

/// Where at most a part of the picture ends up, in whole pixels: left, top, right, bottom.
pub(crate) fn reach(lens: Lens, part: Rectangle, (w, h): (usize, usize)) -> [usize; 4] {
    let unit = |v: f32, size: usize| (v / size as f32 * 2.0 - 1.0).clamp(-1.0, 1.0);
    // A pixel more on each side, because neighbours are mixed.
    let (l, r) = (unit(part.x - 2.0, w), unit(part.x + part.width + 2.0, w));
    let (t, b) = (unit(part.y - 2.0, h), unit(part.y + part.height + 2.0, h));
    let nearest = |a: f32, b: f32| if a <= 0.0 && b >= 0.0 { 0.0 } else { a.abs().min(b.abs()) };
    let (x, y) = (nearest(l, r), nearest(t, b));
    let by = 1.0 - lens.fisheye * BEND * (1.0 - x * x) * (1.0 - y * y);
    let low = |v: f32, size: usize| ((if v < 0.0 { v / by } else { v }.max(-1.0) + 1.0) / 2.0 * size as f32).floor() as usize;
    let high = |v: f32, size: usize| (((if v > 0.0 { v / by } else { v }.min(1.0) + 1.0) / 2.0 * size as f32).ceil() as usize).min(size);
    [low(l, w), low(t, h), high(r, w), high(b, h)]
}

fn mix(a: u32, b: u32, t: u32) -> u32 {
    const HALF: u32 = 0x00ff_00ff;
    let even = ((a & HALF) * (256 - t) + (b & HALF) * t) >> 8 & HALF;
    let odd = ((a >> 8 & HALF) * (256 - t) + (b >> 8 & HALF) * t) & !HALF;
    even | odd
}

/// What lies over the pixels from one scanline to the next, for each 1/256 of a pixel: a color, and how much of 256 the
/// pixel keeps. The dark lines alone would not show on a dark style, so those between them are lit.
fn lines(strength: f32, scale: f32) -> Vec<(u32, u32)> {
    let steps = ((APART * scale).round().max(2.0) * 256.0) as usize;
    let keep = |much: f32| (256.0 * (1.0 - strength * much)).round() as u32;
    let wave = |i: usize| (i as f32 / steps as f32 * std::f32::consts::TAU).cos();
    (0..steps).map(wave).map(|w| if w > 0.0 { (0xffff_ffff, keep(w * LIGHT)) } else { (0xff00_0000, keep(-w * DARK)) }).collect()
}

/// Puts the flat picture into the window's pixels, inside one area.
pub(crate) fn show(lens: Lens, scale: f32, flat: &[u32], window: &mut [u32], (w, h): (usize, usize), [left, top, right, bottom]: [usize; 4]) {
    if left >= right || top >= bottom {
        return;
    }
    let bend = lens.fisheye * BEND;
    let lines = lines(lens.scanlines, scale);
    let lit = lens.scanlines > 0.0;
    let row = |y: usize, into: &mut [u32]| {
        // Letters stay sharp without a bend.
        if bend == 0.0 {
            let (over, keep) = lines[y * 256 % lines.len()];
            for (pixel, &flat) in into[left..right].iter_mut().zip(&flat[y * w + left..y * w + right]) {
                *pixel = mix(over, flat, keep);
            }
            return;
        }
        let v = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
        let c = bend * (1.0 - v * v);
        for (x, pixel) in (left..right).zip(&mut into[left..right]) {
            let u = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
            let by = 1.0 - c * (1.0 - u * u);
            let sx = (((u * by + 1.0) * 0.5 * w as f32 - 0.5) * 256.0).max(0.0) as usize;
            let sy = (((v * by + 1.0) * 0.5 * h as f32 - 0.5) * 256.0).max(0.0) as usize;
            let (x0, y0) = ((sx >> 8).min(w - 1), (sy >> 8).min(h - 1));
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (tx, ty) = ((sx & 255) as u32, (sy & 255) as u32);
            let (a, b) = (flat[y0 * w + x0], flat[y0 * w + x1]);
            let (c, d) = (flat[y1 * w + x0], flat[y1 * w + x1]);
            // Most of a window is plain.
            let color = if a == b && c == d && a == c { a } else { mix(mix(a, b, tx), mix(c, d, tx), ty) };
            let (over, keep) = lines[sy % lines.len()];
            *pixel = if lit { mix(over, color, keep) } else { color };
        }
    };
    let rows = &mut window[top * w..bottom * w];
    let threads = match (right - left) * (bottom - top) {
        n if n < MANY => 1,
        _ => std::thread::available_parallelism().map_or(1, |n| n.get().min(4)),
    };
    let each = (bottom - top).div_ceil(threads);
    if threads == 1 {
        return rows.chunks_mut(w).enumerate().for_each(|(i, into)| row(top + i, into));
    }
    std::thread::scope(|s| {
        for (n, part) in rows.chunks_mut(each * w).enumerate() {
            let row = &row;
            let _ = s.spawn(move || part.chunks_mut(w).enumerate().for_each(|(i, into)| row(top + n * each + i, into)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (400, 300);
    const ALL: [usize; 4] = [0, 0, 400, 300];

    fn shown(lens: Lens, flat: &[u32]) -> Vec<u32> {
        let mut out = vec![0; flat.len()];
        show(lens, 1.0, flat, &mut out, SIZE, ALL);
        out
    }

    #[test]
    fn edges_stay_and_a_changed_part_is_covered() {
        for lens in [(0.4, 0.0), (1.0, 0.6), (0.0, 1.0)].map(|(fisheye, scanlines)| Lens { fisheye, scanlines }) {
            for part in [(30, 40, 20, 10), (180, 140, 40, 30), (380, 280, 20, 20), (0, 0, 5, 300), (250, 20, 60, 8)] {
                let (x, y, w, h) = part;
                let mut flat = vec![0xff00_0000u32; 400 * 300];
                let mut only = shown(lens, &flat);
                for row in y..y + h {
                    flat[row * 400 + x..row * 400 + x + w].fill(0xffff_ffff);
                }
                let area = reach(lens, Rectangle { x: x as f32, y: y as f32, width: w as f32, height: h as f32 }, SIZE);
                show(lens, 1.0, &flat, &mut only, SIZE, area);
                assert!(shown(lens, &flat) == only, "{lens:?} {part:?} {area:?}");
                assert!((area[2] - area[0]) * (area[3] - area[1]) < (w + 40) * (h + 40) * 2, "{part:?} {area:?}");
            }
        }
        set(Lens { fisheye: 0.4, scanlines: 0.0 });
        let all = Size::new(400.0, 300.0);
        assert_eq!(at(Point::new(200.0, 150.0), all), Point::new(200.0, 150.0));
        assert_eq!(at(Point::new(0.0, 100.0), all), Point::new(0.0, 100.0));
        assert!(at(Point::new(300.0, 150.0), all).x < 295.0);
        set(Lens::default());
    }

    #[test]
    fn scanlines_show_on_light_and_dark() {
        let row = |color: u32, y: usize| shown(Lens { fisheye: 0.0, scanlines: 1.0 }, &vec![color; 400 * 300])[y * 400 + 7];
        let (white, black) = (0xffff_ffff, 0xff00_0000);
        assert_eq!(row(white, 0), white);
        assert!(row(white, 1) < 0xff90_9090 && row(white, 1) >> 24 == 0xff && row(white, 4) == row(white, 1));
        assert!(row(black, 0) > 0xff10_1010 && row(black, 3) == row(black, 0) && row(black, 1) == black);
        // A see-through window gets darker there too.
        assert!(row(0, 1) >> 24 > 100);
    }
}
