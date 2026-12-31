//! Glow means "look here": around what has the keys, around an agent that needs the user, and on the
//! lights of agents at work. It is made of small pictures that are kept, so that it costs nothing
//! while nothing moves.

use crate::screen::{pixels, place_picture};
use iced::advanced::image::Handle;
use iced::advanced::renderer::Quad;
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Layout, Renderer as _, layout, mouse, renderer};
use iced::{Border, Color, Element, Length, Rectangle, Renderer, Size, Theme, Vector};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How far it reaches, in points.
const REACH: f32 = 11.0;
const GLIDE: Duration = Duration::from_millis(170);
const CLOSE_IN: Duration = Duration::from_millis(420);
/// Between two frames of an animation.
pub const FRAME: Duration = Duration::from_millis(8);
/// The one around what has the keys. The others are those of the agents.
pub const FOCUS: usize = 0;

static GLOW: AtomicBool = AtomicBool::new(true);
static MOTION: AtomicBool = AtomicBool::new(true);

pub fn set(glow: bool, motion: bool) {
    GLOW.store(glow, Ordering::Relaxed);
    MOTION.store(motion, Ordering::Relaxed);
}

pub fn glows() -> bool {
    GLOW.load(Ordering::Relaxed)
}

pub fn moves() -> bool {
    MOTION.load(Ordering::Relaxed)
}

/// Fast at first, then slower.
pub fn ease(share: f32) -> f32 {
    1.0 - (1.0 - share.clamp(0.0, 1.0)).powi(3)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub id: usize,
    pub place: Rectangle,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    place: Rectangle,
    color: Color,
    strength: f32,
}

impl Look {
    fn toward(self, to: Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let (p, q, c, d) = (self.place, to.place, self.color, to.color);
        Self {
            place: Rectangle { x: mix(p.x, q.x), y: mix(p.y, q.y), width: mix(p.width, q.width), height: mix(p.height, q.height) },
            color: Color { r: mix(c.r, d.r), g: mix(c.g, d.g), b: mix(c.b, d.b), a: mix(c.a, d.a) },
            strength: mix(self.strength, to.strength),
        }
    }
}

type Pictures = Vec<(Rectangle, Handle)>;

struct Moving {
    id: usize,
    from: Look,
    to: Look,
    start: Instant,
    length: Duration,
    /// The pictures of the last look.
    made: RefCell<Option<(Look, f32, Pictures)>>,
}

impl Moving {
    fn at(&self, now: Instant) -> Look {
        let share = now.saturating_duration_since(self.start).as_secs_f32() / self.length.as_secs_f32();
        if share >= 1.0 { self.to } else { self.from.toward(self.to, ease(share)) }
    }

    fn moving(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.start) < self.length
    }
}

/// All rings of the window, on their way or where they belong.
#[derive(Default)]
pub struct Rings {
    all: Vec<Moving>,
    window: Size,
    workspace: usize,
    now: Option<Instant>,
}

impl Rings {
    /// Has each go to where it should be now.
    pub fn aim(&mut self, rings: &[Ring], window: Size, workspace: usize) {
        let now = Instant::now();
        // Whoever changes the size of the window wants it to follow at once.
        let still = !moves() || self.window != window;
        // They come in from the side the other workspace is on.
        let side = (self.workspace != workspace).then_some(if workspace > self.workspace { 140.0 } else { -140.0 });
        (self.window, self.workspace) = (window, workspace);
        self.now = Some(now);
        self.all.retain(|m| rings.iter().any(|r| r.id == m.id));
        for ring in rings {
            let to = Look { place: ring.place, color: ring.color, strength: 1.0 };
            let at = self.all.iter().position(|m| m.id == ring.id);
            let (from, length) = match (at, side) {
                _ if still => (to, GLIDE),
                (_, Some(by)) => (Look { place: ring.place + Vector::new(by, 0.0), strength: 0.0, ..to }, GLIDE),
                (Some(i), _) if self.all[i].to == to => continue,
                (Some(i), _) => (self.all[i].at(now), GLIDE),
                (None, _) if ring.id == FOCUS => (to, GLIDE),
                (None, _) => (Look { place: ring.place.expand(26.0), strength: 0.0, ..to }, CLOSE_IN),
            };
            let new = Moving { id: ring.id, from, to, start: now, length, made: RefCell::default() };
            match at {
                Some(i) => self.all[i] = new,
                None => self.all.push(new),
            }
        }
    }

    /// Takes the time of a frame, and says whether it needs another one.
    pub fn step(&mut self, now: Instant) -> bool {
        self.now = Some(now);
        self.all.iter().any(|m| m.moving(now))
    }

    pub fn draw(&self, r: &mut Renderer, dpi: f32, round: f32, bounds: Rectangle) {
        let Some(now) = self.now.filter(|_| glows()) else { return };
        for ring in &self.all {
            let look = ring.at(now);
            let mut made = ring.made.borrow_mut();
            if made.as_ref().is_none_or(|(l, d, _)| (*l, *d) != (look, dpi)) {
                *made = Some((look, dpi, pictures(look, dpi, round)));
            }
            for (place, picture) in made.iter().flat_map(|(.., all)| all) {
                place_picture(r, picture, *place, dpi, bounds);
            }
        }
    }
}

/// The four corners and the four sides, with nothing in the middle.
fn pictures(look: Look, dpi: f32, round: f32) -> Pictures {
    let p = look.place;
    if p.width < 2.0 * round || p.height < 2.0 * round {
        return Vec::new();
    }
    let (corner, thick) = (REACH + round, REACH + 1.0);
    let (left, top, right, bottom) = (p.x - REACH, p.y - REACH, p.x + p.width - round, p.y + p.height - round);
    let (wide, high) = (p.width - 2.0 * round, p.height - 2.0 * round);
    let part = |x, y, width, height| Rectangle { x, y, width, height };
    let parts = [
        part(left, top, corner, corner),
        part(right, top, corner, corner),
        part(left, bottom, corner, corner),
        part(right, bottom, corner, corner),
        part(p.x + round, top, wide, thick),
        part(p.x + round, p.y + p.height - 1.0, wide, thick),
        part(left, p.y + round, thick, high),
        part(p.x + p.width - 1.0, p.y + round, thick, high),
    ];
    // How far outside the outline a point is.
    let far = |x: f32, y: f32| {
        let dx = (x - p.center_x()).abs() - p.width / 2.0 + round;
        let dy = (y - p.center_y()).abs() - p.height / 2.0 + round;
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round
    };
    let [red, green, blue, _] = look.color.into_rgba8();
    let level = |d: f32| {
        // The outline itself is on the inside.
        let line = (1.0 - ((d + 0.5).abs() - 0.5).max(0.0) * dpi).clamp(0.0, 1.0);
        let glow = if d >= 0.0 { 0.4 * (1.0 - d / REACH).max(0.0).powi(2) } else { 0.0 };
        (line.max(glow) * look.color.a * look.strength * 255.0).round() as u8
    };
    let picture = |place: Rectangle| {
        let (x, y, w, h) = pixels(place, dpi);
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h {
            for column in 0..w {
                let at = |start: f32, n: u32| (start + n as f32 + 0.5) / dpi;
                data.extend([red, green, blue, level(far(at(x, column), at(y, row)))]);
            }
        }
        (w > 0 && h > 0).then(|| (place, Handle::from_rgba(w, h, data)))
    };
    // Places left of the window or above it are not cut down to whole pixels like the others.
    let window = part(0.0, 0.0, f32::MAX, f32::MAX);
    parts.into_iter().filter_map(|p| p.intersection(&window)).filter_map(picture).collect()
}

/// A small round light. One that is on shines a little beyond its edge.
pub struct Lamp {
    pub color: Color,
    pub on: bool,
}

const LAMP: f32 = 9.0;

impl<M> Widget<M, Theme, Renderer> for Lamp {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(LAMP), Length::Fixed(LAMP))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fixed(LAMP), Length::Fixed(LAMP))
    }

    fn draw(&self, _: &Tree, r: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let place = layout.bounds();
        let mut round = |by: f32, line: f32, fill: f32| {
            let bounds = place.expand(by);
            let border = Border { color: self.color, width: line, radius: (bounds.width / 2.0).into() };
            r.fill_quad(Quad { bounds, border, ..Quad::default() }, self.color.scale_alpha(fill));
        };
        if self.on && glows() {
            round(4.0, 0.0, 0.1);
            round(2.0, 0.0, 0.2);
        }
        round(0.0, 1.0, if self.on { 1.0 } else { 0.12 });
    }
}

impl<'a, M: 'a> From<Lamp> for Element<'a, M> {
    fn from(lamp: Lamp) -> Self {
        Element::new(lamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(id: usize, x: f32) -> Ring {
        Ring { id, place: Rectangle { x, y: 50.0, width: 300.0, height: 200.0 }, color: Color::WHITE }
    }

    #[test]
    fn glides_from_where_it_is_and_then_rests() {
        let (mut rings, window) = (Rings::default(), Size::new(900.0, 600.0));
        rings.aim(&[ring(FOCUS, 0.0)], window, 0);
        let start = Instant::now();
        assert!(!rings.step(start), "the first one is just there");
        rings.aim(&[ring(FOCUS, 400.0)], window, 0);
        let half = Instant::now() + GLIDE / 2;
        assert!(rings.step(half));
        let there = rings.all[0].at(half).place.x;
        assert!(there > 200.0 && there < 400.0, "{there}");
        assert!(!rings.step(start + GLIDE * 3));
        assert_eq!(rings.all[0].at(start + GLIDE * 3).place.x, 400.0);
        // Changing the window's size moves it at once.
        rings.aim(&[ring(FOCUS, 500.0)], Size::new(1000.0, 600.0), 0);
        assert!(!rings.step(Instant::now()));
    }

    #[test]
    fn the_middle_stays_clear() {
        let place = Rectangle { x: 20.0, y: 20.0, width: 300.0, height: 200.0 };
        let all = pictures(Look { place, color: Color::WHITE, strength: 1.0 }, 1.0, 8.0);
        assert_eq!(all.len(), 8);
        let inside = place.shrink(9.0);
        assert!(all.iter().all(|(p, _)| p.intersection(&inside).is_none()));
    }
}
