//! AIDE: bends the finished picture a little, like a fisheye lens. The middle is larger and lines curve. The edges stay
//! where they are, so nothing is cut off. This file is ours.

use crate::core::{Point, Rectangle, Size};
use std::sync::atomic::{AtomicBool, Ordering};

/// How much is taken from the distance to the middle, in the middle.
const BEND: f32 = 0.08;
/// From this many pixels on, several threads share the work.
const MANY: usize = 200_000;

static ON: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What is shown at a place of the window, such as under the pointer.
pub fn at(shown: Point, size: Size) -> Point {
    let inside = Rectangle::with_size(size).contains(shown);
    if !on() || !inside {
        return shown;
    }
    let (x, y) = (shown.x / size.width * 2.0 - 1.0, shown.y / size.height * 2.0 - 1.0);
    let by = 1.0 - BEND * (1.0 - x * x) * (1.0 - y * y);
    Point::new((x * by + 1.0) / 2.0 * size.width, (y * by + 1.0) / 2.0 * size.height)
}

/// Where at most a part of the picture ends up, in whole pixels: left, top, right, bottom.
pub(crate) fn reach(part: Rectangle, (w, h): (usize, usize)) -> [usize; 4] {
    let unit = |v: f32, size: usize| (v / size as f32 * 2.0 - 1.0).clamp(-1.0, 1.0);
    // A pixel more on each side, because neighbours are mixed.
    let (l, r) = (unit(part.x - 2.0, w), unit(part.x + part.width + 2.0, w));
    let (t, b) = (unit(part.y - 2.0, h), unit(part.y + part.height + 2.0, h));
    let nearest = |a: f32, b: f32| if a <= 0.0 && b >= 0.0 { 0.0 } else { a.abs().min(b.abs()) };
    let (x, y) = (nearest(l, r), nearest(t, b));
    let by = 1.0 - BEND * (1.0 - x * x) * (1.0 - y * y);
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

/// Bends the flat picture into the window's pixels, inside one area.
pub(crate) fn bend(flat: &[u32], window: &mut [u32], (w, h): (usize, usize), [left, top, right, bottom]: [usize; 4]) {
    if left >= right || top >= bottom {
        return;
    }
    let row = |y: usize, into: &mut [u32]| {
        let v = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
        let c = BEND * (1.0 - v * v);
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
            *pixel = if a == b && c == d && a == c { a } else { mix(mix(a, b, tx), mix(c, d, tx), ty) };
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

    #[test]
    fn edges_stay_and_a_changed_part_is_covered() {
        let size = (400, 300);
        let mut flat = vec![0u32; 400 * 300];
        for part in [(30, 40, 20, 10), (180, 140, 40, 30), (380, 280, 20, 20), (0, 0, 5, 300), (250, 20, 60, 8)] {
            let (x, y, w, h) = part;
            flat.fill(0xff00_0000);
            let before = bent(&flat, size, [0, 0, 400, 300]);
            for row in y..y + h {
                flat[row * 400 + x..row * 400 + x + w].fill(0xffff_ffff);
            }
            let whole = bent(&flat, size, [0, 0, 400, 300]);
            let area = reach(Rectangle { x: x as f32, y: y as f32, width: w as f32, height: h as f32 }, size);
            let mut only = before.clone();
            bend(&flat, &mut only, size, area);
            assert!(whole == only, "{part:?} {area:?}");
            assert!((area[2] - area[0]) * (area[3] - area[1]) < (w + 30) * (h + 30) * 2, "{part:?} {area:?}");
        }
        assert_eq!(bent(&flat, size, [0, 0, 400, 300])[0], flat[0]);
        set(true);
        let all = Size::new(400.0, 300.0);
        assert_eq!(at(Point::new(200.0, 150.0), all), Point::new(200.0, 150.0));
        assert_eq!(at(Point::new(0.0, 100.0), all), Point::new(0.0, 100.0));
        assert!(at(Point::new(300.0, 150.0), all).x < 295.0);
        set(false);
    }

    fn bent(flat: &[u32], size: (usize, usize), area: [usize; 4]) -> Vec<u32> {
        let mut out = vec![0; flat.len()];
        bend(flat, &mut out, size, area);
        out
    }
}
