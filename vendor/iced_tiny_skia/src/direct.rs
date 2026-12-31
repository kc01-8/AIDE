//! AIDE: draws boxes and letters straight onto the pixels. The general path of tiny-skia goes through
//! a mask as large as the window for everything that is cut off by the edge of its area, which is most
//! of a page that is being scrolled. Areas are always plain rectangles here, so no mask is needed.

use crate::core::{Color, Rectangle};

/// The whole pixels in an area: a pixel is inside when its centre is.
#[derive(Debug, Clone, Copy)]
struct Inside {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Inside {
    fn new(clip: Rectangle, pixels: &tiny_skia::PixmapMut<'_>) -> Self {
        let edge =
            |v: f32, max: u32| (v - 0.5).ceil().clamp(0.0, max as f32) as i32;
        let (w, h) = (pixels.width(), pixels.height());
        Self {
            x0: edge(clip.x, w),
            y0: edge(clip.y, h),
            x1: edge(clip.x + clip.width, w),
            y1: edge(clip.y + clip.height, h),
        }
    }
}

/// Two channels at a time, as c * by / 255, rounded.
#[inline(always)]
fn scale(pixel: u32, by: u32) -> u32 {
    let half = |pair: u32| {
        let v = pair * by + 0x0080_0080;
        ((v + ((v >> 8) & 0x00FF_00FF)) >> 8) & 0x00FF_00FF
    };
    half(pixel & 0x00FF_00FF) | half((pixel >> 8) & 0x00FF_00FF) << 8
}

/// Puts a premultiplied colour over a pixel.
#[inline(always)]
fn over(below: u32, color: u32) -> u32 {
    let [_, _, _, alpha] = color.to_ne_bytes();
    color.wrapping_add(scale(below, 255 - alpha as u32))
}

/// Premultiplied, in the order the window wants.
fn premultiplied(color: Color, cover: f32) -> [f32; 4] {
    let a = color.a * cover;
    [color.b * a, color.g * a, color.r * a, a]
}

fn packed(c: [f32; 4]) -> u32 {
    // The alpha is never below another channel, because all round the same way.
    u32::from_ne_bytes(c.map(|v| (v * 255.0 + 0.5) as u8))
}

/// A rectangle with round corners.
#[derive(Debug, Clone, Copy)]
struct Shape {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    /// From the top left, clockwise.
    radii: [f32; 4],
}

impl Shape {
    fn new(b: Rectangle, radii: [f32; 4]) -> Self {
        let radii = radii.map(|r| r.min(b.width / 2.0).min(b.height / 2.0).max(0.0));
        Self {
            x0: b.x,
            y0: b.y,
            x1: b.x + b.width,
            y1: b.y + b.height,
            radii,
        }
    }

    /// How much of the pixel row or column is between two edges.
    fn between(at: f32, from: f32, to: f32) -> f32 {
        ((at + 1.0).min(to) - at.max(from)).clamp(0.0, 1.0)
    }

    /// How much of a pixel it covers.
    fn cover(&self, x: f32, y: f32) -> f32 {
        let (cx, cy) = (x + 0.5, y + 0.5);
        let r = match (cx < (self.x0 + self.x1) / 2.0, cy < (self.y0 + self.y1) / 2.0) {
            (true, true) => self.radii[0],
            (false, true) => self.radii[1],
            (false, false) => self.radii[2],
            (true, false) => self.radii[3],
        };
        let dx = (self.x0 + r - cx).max(cx - (self.x1 - r));
        let dy = (self.y0 + r - cy).max(cy - (self.y1 - r));
        if r > 0.0 && dx > 0.0 && dy > 0.0 {
            return (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        }
        Self::between(x, self.x0, self.x1) * Self::between(y, self.y0, self.y1)
    }
}

/// A box with a plain colour and maybe a border. The radii go clockwise from the top left.
pub fn draw_box(
    bounds: Rectangle,
    radii: [f32; 4],
    fill: Color,
    border: Color,
    thick: f32,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip: Rectangle,
) {
    let thick = thick.min(bounds.width / 2.0).min(bounds.height / 2.0);
    let outer = Shape::new(bounds, radii);
    let inner = Shape::new(
        Rectangle {
            x: bounds.x + thick,
            y: bounds.y + thick,
            width: bounds.width - 2.0 * thick,
            height: bounds.height - 2.0 * thick,
        },
        outer.radii.map(|r| r - thick),
    );

    let clip = Inside::new(clip, pixels);
    let x0 = clip.x0.max(outer.x0.floor() as i32);
    let x1 = clip.x1.min(outer.x1.ceil() as i32);
    let y0 = clip.y0.max(outer.y0.floor() as i32);
    let y1 = clip.y1.min(outer.y1.ceil() as i32);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    let color = |x: f32, y: f32| {
        let all = outer.cover(x, y);
        let within = if thick > 0.0 { inner.cover(x, y).min(all) } else { all };
        let a = premultiplied(fill, within);
        let b = premultiplied(border, all - within);
        packed([a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]])
    };
    // Between these columns every pixel of a row is the same.
    let side = outer.radii.into_iter().fold(thick, f32::max);
    let from = ((outer.x0 + side).ceil() as i32).clamp(x0, x1);
    let to = ((outer.x1 - side).floor() as i32).clamp(from, x1);

    let width = pixels.width() as usize;
    let to_pixels: &mut [u32] = bytemuck::cast_slice_mut(pixels.data_mut());
    for y in y0..y1 {
        let start = y as usize * width;
        let row = &mut to_pixels[start + x0 as usize..start + x1 as usize];
        let (left, rest) = row.split_at_mut((from - x0) as usize);
        let (middle, right) = rest.split_at_mut((to - from) as usize);
        for (part, begin) in [(left, x0), (right, to)] {
            for (i, t) in part.iter_mut().enumerate() {
                let c = color((begin + i as i32) as f32, y as f32);
                if c != 0 {
                    *t = over(*t, c);
                }
            }
        }
        if middle.is_empty() {
            continue;
        }
        let c = color(from as f32, y as f32);
        let [_, _, _, alpha] = c.to_ne_bytes();
        match alpha {
            0 => {}
            255 => middle.fill(c),
            _ => middle.iter_mut().for_each(|t| *t = over(*t, c)),
        }
    }
}

/// A letter, already in its colour, with its top left corner at `x`, `y`.
pub fn draw_letter(
    letter: &[u32],
    (w, h): (u32, u32),
    (x, y): (i32, i32),
    opacity: f32,
    pixels: &mut tiny_skia::PixmapMut<'_>,
    clip: Rectangle,
) {
    let clip = Inside::new(clip, pixels);
    let (x0, y0) = (x.max(clip.x0), y.max(clip.y0));
    let (x1, y1) = ((x + w as i32).min(clip.x1), (y + h as i32).min(clip.y1));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let count = (x1 - x0) as usize;
    let width = pixels.width() as usize;
    let to: &mut [u32] = bytemuck::cast_slice_mut(pixels.data_mut());
    for row in y0..y1 {
        let start = (row - y) as usize * w as usize + (x0 - x) as usize;
        let source = &letter[start..start + count];
        let start = row as usize * width + x0 as usize;
        for (t, &s) in to[start..start + count].iter_mut().zip(source) {
            if s != 0 {
                *t = over(*t, if opacity == 255 { s } else { scale(s, opacity) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Rectangle = Rectangle { x: 0.0, y: 0.0, width: 60.0, height: 40.0 };

    fn drawn(bounds: Rectangle, radii: [f32; 4], fill: Color, border: Color, thick: f32, clip: Rectangle) -> Vec<[u8; 4]> {
        let mut map = tiny_skia::Pixmap::new(60, 40).unwrap();
        map.fill(tiny_skia::Color::from_rgba8(20, 30, 40, 255));
        draw_box(bounds, radii, fill, border, thick, &mut map.as_mut(), clip);
        map.data().chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
    }

    #[test]
    fn looks_like_the_general_path() {
        let color = Color::from_rgba(0.9, 0.5, 0.2, 0.6);
        for (bounds, radii) in [
            (Rectangle { x: 5.0, y: 4.0, width: 44.0, height: 30.0 }, [9.0; 4]),
            (Rectangle { x: 5.3, y: 4.7, width: 40.2, height: 20.6 }, [5.0; 4]),
            (Rectangle { x: 8.0, y: 8.0, width: 16.0, height: 16.0 }, [8.0; 4]),
            (Rectangle { x: 5.25, y: 4.0, width: 40.0, height: 1.0 }, [0.0; 4]),
            (Rectangle { x: 4.0, y: 6.0, width: 50.0, height: 20.0 }, [8.0, 8.0, 0.0, 0.0]),
            (Rectangle { x: 4.0, y: 6.0, width: 50.0, height: 30.0 }, [0.0, 3.0, 9.0, 6.0]),
        ] {
            let ours = drawn(bounds, radii, color, Color::TRANSPARENT, 0.0, ALL);
            let mut map = tiny_skia::Pixmap::new(60, 40).unwrap();
            map.fill(tiny_skia::Color::from_rgba8(20, 30, 40, 255));
            let paint = tiny_skia::Paint {
                shader: tiny_skia::Shader::SolidColor(crate::engine::into_color(color)),
                anti_alias: true,
                ..Default::default()
            };
            let path = crate::engine::rounded_rectangle(bounds, radii);
            map.fill_path(&path, &paint, tiny_skia::FillRule::EvenOdd, tiny_skia::Transform::identity(), None);
            let far = map.data().chunks_exact(4).zip(&ours).flat_map(|(a, b)| (0..4).map(move |i| a[i].abs_diff(b[i]))).max();
            assert!(far.unwrap() <= 26, "{bounds:?} is off by {far:?}");
        }
    }

    #[test]
    fn a_part_is_the_same_as_that_part_of_the_whole() {
        let bounds = Rectangle { x: 3.0, y: 3.0, width: 50.0, height: 33.0 };
        let (fill, border) = (Color::from_rgba(1.0, 1.0, 1.0, 0.1), Color::from_rgba(0.2, 0.4, 1.0, 0.8));
        let whole = drawn(bounds, [8.0; 4], fill, border, 1.0, ALL);
        let clip = Rectangle { x: 10.0, y: 5.0, width: 45.0, height: 12.0 };
        let part = drawn(bounds, [8.0; 4], fill, border, 1.0, clip);
        for (i, (a, b)) in whole.iter().zip(&part).enumerate() {
            let (x, y) = (i % 60, i / 60);
            let inside = (10..55).contains(&x) && (5..17).contains(&y);
            assert_eq!(*b, if inside { *a } else { [20, 30, 40, 255] }, "{x}, {y}");
        }
    }
}
