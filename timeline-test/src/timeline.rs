//! The timeline as an Iced widget. It redraws only while something moves.

use crate::bench::{Bench, cpu_time};
use crate::camera::{Camera, LANE, MAX_SCALE, MIN_SCALE};
use crate::history::{History, Level};
use crate::paint::{self, Piece, Tiles, Words};
use crate::scene::{Area, visibility};
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::image::{FilterMethod, Image, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, mouse, renderer};
use iced::keyboard::{self, key::Named};
use iced::widget::canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Method {
    Tiles,
    Canvas,
}

pub struct Timeline<'a> {
    pub history: &'a History,
    pub method: Method,
    pub bench: bool,
    pub dpi: f32,
    /// Where to start: how far along the history, and pixels per unit.
    pub look: (f64, f64),
}

pub const HEIGHT: f32 = 280.0;
/// How far below the top the focused lane sits.
const FOCUS: f32 = 96.0;
const LABEL: f32 = 12.0;

struct State {
    cam: Camera,
    tiles: RefCell<Tiles>,
    words: RefCell<Words>,
    labels: RefCell<Labels>,
    bench: Option<Bench>,
    /// Frames are being asked for, and whether the last one moved.
    animating: bool,
    moving: bool,
    last_frame: Instant,
    last_move: Instant,
    moved: f64,
    last_cpu: Duration,
    cost: f64,
    workers: usize,
    /// Changes with every new picture; see `draw`.
    picture: u8,
}

/// Which commit names fit on the focused lane. Chosen from the start of history rather than from
/// the screen edge, so names do not flicker while panning.
#[derive(Default)]
struct Labels {
    made_for: Option<(usize, u64)>,
    commits: Vec<usize>,
}

impl Labels {
    fn update(&mut self, h: &History, lane: usize, scale: f64) {
        let wanted = Some((lane, scale.to_bits()));
        if self.made_for == wanted {
            return;
        }
        self.made_for = wanted;
        let mut taken: BTreeMap<i64, i64> = BTreeMap::new();
        self.commits.clear();
        for level in [Level::Milestone, Level::Task, Level::Commit] {
            if visibility(level, scale) < 0.6 {
                continue;
            }
            for (i, c) in h.commits.iter().enumerate() {
                if c.level != level || h.lane_of[i] != lane {
                    continue;
                }
                let start = (c.x * scale) as i64;
                let end = start + (c.label.chars().count() as f32 * LABEL * 0.6) as i64 + 16;
                let free = taken.range(..end).next_back().is_none_or(|(_, &e)| e <= start);
                if free {
                    taken.insert(start, end);
                    self.commits.push(i);
                }
            }
        }
        self.commits.sort_unstable();
    }
}

impl State {
    fn view(&self, bounds: Rectangle, dpi: f32) -> Area {
        let d = dpi as f64;
        let scale = self.cam.scale * d;
        Area {
            x: self.cam.x * scale - (bounds.width as f64 * d) / 2.0,
            y: self.cam.y * LANE * d - FOCUS as f64 * d,
            w: (bounds.width as f64 * d).ceil(),
            h: (bounds.height as f64 * d).ceil(),
            scale,
            lane: LANE * d,
            dpi: d,
        }
    }

    fn wake<M>(&mut self, shell: &mut Shell<'_, M>) {
        if !self.animating {
            self.animating = true;
            self.last_frame = Instant::now();
            self.last_cpu = cpu_time(libc::CLOCK_THREAD_CPUTIME_ID);
        }
        shell.request_redraw();
    }
}

impl<M> Widget<M, Theme, Renderer> for Timeline<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let now = Instant::now();
        let mut cam = Camera::new(self.history.end, self.history.lanes);
        cam.jump(self.look.0.clamp(0.0, 1.0), self.look.1.clamp(MIN_SCALE, MAX_SCALE));
        tree::State::new(State {
            cam,
            tiles: RefCell::default(),
            words: RefCell::default(),
            labels: RefCell::default(),
            bench: self.bench.then(Bench::new),
            animating: false,
            moving: false,
            last_frame: now,
            last_move: now,
            moved: 0.0,
            last_cpu: Duration::ZERO,
            cost: 0.0,
            workers: std::thread::available_parallelism().map_or(1, |n| n.get().min(8)),
            picture: 0,
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fixed(HEIGHT))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, Length::Fill, HEIGHT)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if s.animating || s.bench.is_some() {
                s.picture = s.picture.wrapping_add(1);
            }
            if let Some(bench) = &mut s.bench {
                let before = s.cam.x;
                if bench.frame(&mut s.cam, std::mem::take(&mut s.tiles.get_mut().waited)) {
                    s.cam.step(crate::bench::DT);
                    s.moved = s.cam.x - before;
                    shell.request_redraw();
                } else {
                    bench.finish(format!(
                        "{:?}, {}x{} timeline, {} commits, {} branches, {} lanes, {} workers",
                        self.method,
                        (bounds.width * self.dpi) as u32,
                        (bounds.height * self.dpi) as u32,
                        self.history.commits.len(),
                        self.history.branches.len(),
                        self.history.lanes,
                        s.workers,
                    ));
                    s.bench = None;
                }
            } else if s.animating {
                let cpu = cpu_time(libc::CLOCK_THREAD_CPUTIME_ID);
                s.cost = (cpu - s.last_cpu).as_secs_f64() * 1000.0;
                s.last_cpu = cpu;
                let before = s.cam.x;
                let dt = now.saturating_duration_since(s.last_frame).as_secs_f64();
                s.last_frame = *now;
                // One more frame after the last movement, to draw any text that was put off.
                let moving = s.cam.step(dt);
                s.animating = moving || s.moving || s.words.get_mut().pending;
                s.moving = moving;
                if !s.cam.dragging() {
                    s.moved = s.cam.x - before;
                }
                if s.animating {
                    shell.request_redraw();
                }
            }
            return;
        }
        if s.bench.is_some() {
            return;
        }

        let centre = bounds.center_x();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(bounds) {
                    s.cam.press((p.x as f64, p.y as f64));
                    s.last_move = Instant::now();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position: p }) if s.cam.dragging() => {
                let before = s.cam.x;
                let dt = s.last_move.elapsed().as_secs_f64();
                s.last_move = Instant::now();
                s.cam.drag_to((p.x as f64, p.y as f64), dt);
                s.moved = s.cam.x - before;
                s.wake(shell);
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if s.cam.dragging() =>
            {
                // Holding still before letting go means "stay here", not "glide".
                if s.last_move.elapsed() > Duration::from_millis(60) {
                    s.cam.stop_glide();
                }
                s.cam.release();
                s.wake(shell);
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y as f64,
                    mouse::ScrollDelta::Pixels { y, .. } => *y as f64 / 60.0,
                };
                let at = cursor.position().map_or(0.0, |p| (p.x - centre) as f64);
                s.cam.zoom_by(1.25f64.powf(lines), at);
                shell.capture_event();
                s.wake(shell);
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                let lane = s.cam.lane as i64;
                match key.as_ref() {
                    keyboard::Key::Named(Named::ArrowLeft) => s.cam.push(-1800.0),
                    keyboard::Key::Named(Named::ArrowRight) => s.cam.push(1800.0),
                    keyboard::Key::Named(Named::ArrowUp) => s.cam.go_to_lane(lane - 1),
                    keyboard::Key::Named(Named::ArrowDown) => s.cam.go_to_lane(lane + 1),
                    keyboard::Key::Character("+" | "=") => s.cam.zoom_by(1.5, 0.0),
                    keyboard::Key::Character("-") => s.cam.zoom_by(1.0 / 1.5, 0.0),
                    _ => return,
                }
                s.wake(shell);
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_ref::<State>();
        let h = self.history;
        let bounds = layout.bounds();
        let view = s.view(bounds, self.dpi);

        let fill = |r: &mut Renderer, x: f32, y: f32, w: f32, height: f32, color: Color| {
            let area = Rectangle::new(Point::new(x, y), Size::new(w, height));
            if let Some(bounds) = area.intersection(&bounds) {
                r.fill_quad(renderer::Quad { bounds, ..Default::default() }, color);
            }
        };
        // Pieces are placed in real pixels from the widget's corner. Iced cuts positions down to
        // whole pixels, so aim just inside the right one.
        let place = |r: &mut Renderer, p: Piece| {
            let snap = |origin: f32, offset: i64| {
                let pixel = (origin * self.dpi).round() + offset as f32;
                (pixel + 0.1 * pixel.signum()) / self.dpi
            };
            let at = Point::new(snap(bounds.x, p.x), snap(bounds.y, p.y));
            let size = Size::new(p.w as f32 / self.dpi, p.h as f32 / self.dpi);
            let image = Image::new(p.handle).filter_method(FilterMethod::Nearest);
            r.draw_image(image, Rectangle::new(at, size), bounds);
        };
        let mut words = s.words.borrow_mut();
        words.next_frame(s.animating || s.bench.is_some());
        let mut write = |r: &mut Renderer, content: &str, x: f32, y: f32, alpha: f32| {
            if let Some(mut p) = words.get(content, LABEL * self.dpi, crate::scene::MAIN, alpha) {
                p.x += ((x - bounds.x) * self.dpi).round() as i64;
                p.y += ((y - bounds.y) * self.dpi).round() as i64;
                place(r, p);
            }
        };
        let x_of = |unit: f64| {
            bounds.x + ((unit - s.cam.x) * s.cam.scale) as f32 + bounds.width / 2.0
        };
        let ink = |a: f32| Color::from_rgba8(214, 218, 234, a);

        // Iced's CPU renderer repaints each changed label and tile as its own area, and areas that
        // overlap are painted again and again. A layer whose bounds differ from last time is
        // repainted once, as a whole, so grow it by an invisible amount for each new picture.
        let grow = 0.001 * (1 + s.picture % 64) as f32;
        let layer = Rectangle { height: bounds.height + grow, ..bounds };
        r.with_layer(layer, |r| {
            let [pr, pg, pb] = paint::PANEL;
            fill(r, bounds.x, bounds.y, bounds.width, bounds.height, Color::from_rgb8(pr, pg, pb));
            let focus = bounds.y + FOCUS;
            let half = LANE as f32 / 2.0;
            fill(r, bounds.x, focus - half, bounds.width, half * 2.0, ink(0.035));
            fill(r, x_of(h.end).round(), bounds.y, 2.0, bounds.height, ink(0.7));

            match self.method {
                Method::Tiles => {
                    let ahead = if s.moved == 0.0 { 0 } else { s.moved.signum() as i64 };
                    let mut tiles = s.tiles.borrow_mut();
                    for piece in tiles.show(h, view, ahead, s.workers) {
                        place(r, piece);
                    }
                }
                Method::Canvas => {
                    let mut frame = canvas::Frame::new(r, bounds.size());
                    paint::on_canvas(&mut frame, h, view);
                    let geometry = frame.into_geometry();
                    r.with_translation(iced::Vector::new(bounds.x, bounds.y), |r| {
                        r.draw_geometry(geometry)
                    });
                }
            }

            let mut labels = s.labels.borrow_mut();
            labels.update(h, s.cam.lane, s.cam.scale);
            let lane_y = focus + ((s.cam.lane as f64 - s.cam.y) * LANE) as f32;
            let from = labels.commits.partition_point(|&c| x_of(h.commits[c].x) < bounds.x - 260.0);
            for &c in &labels.commits[from..] {
                let c = &h.commits[c];
                let x = x_of(c.x);
                if x > bounds.x + bounds.width {
                    break;
                }
                let a = if c.level == Level::Commit { 0.6 } else { 0.95 };
                write(r, &c.label, x - 3.0, lane_y - 27.0, a);
            }

            // Dates sit at fixed places in the history, twice as many each time there is room.
            let step = (130.0 / s.cam.scale).log2().ceil().exp2();
            let half = bounds.width as f64 / 2.0 / s.cam.scale;
            let mut unit = ((s.cam.x - half) / step).floor().max(0.0) * step;
            while unit <= (s.cam.x + half).min(h.end) {
                let c = h.commits.partition_point(|c| c.x < unit).min(h.commits.len() - 1);
                write(r, &h.commits[c].date, x_of(unit), bounds.y + 8.0, 0.4);
                unit += step;
            }
            let status = format!("{:.1} ms", s.cost);
            write(
                r,
                &status,
                bounds.x + bounds.width - 60.0,
                bounds.y + bounds.height - 22.0,
                0.4,
            );
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().cam.dragging() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

impl<'a, M: 'a> From<Timeline<'a>> for Element<'a, M> {
    fn from(t: Timeline<'a>) -> Self {
        Element::new(t)
    }
}
