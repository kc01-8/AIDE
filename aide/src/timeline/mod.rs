//! The timeline as an Iced widget. It redraws only while something moves.
//!
//! It grew out of `timeline-test/`, which stays as it was measured.

mod camera;
pub mod history;
mod paint;
mod scene;

use crate::agent::{self, State as Doing};
use crate::in_use::Overlap;
use crate::steps::Ahead;
use crate::{glow, style};
use camera::{Camera, LANE};
use history::{History, Level};
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::image::{FilterMethod, Image, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, mouse, renderer};
use iced::keyboard::{self, key::Named};
use iced::widget::canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use std::cell::RefCell;
use paint::{Piece, Words};
use scene::{Area, visibility};
use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

pub struct Timeline<'a> {
    pub history: &'a History,
    /// Counts reloads of the history.
    pub version: u32,
    pub states: [Doing; 4],
    /// What to say next to each agent's end of the line.
    pub notes: [String; 4],
    /// What each agent is likely to do next.
    pub ahead: [Vec<Ahead>; 4],
    /// Agents with changes in the same files.
    pub overlaps: Vec<Overlap>,
    /// What the project's roadmap has next.
    pub next: Vec<String>,
    pub dpi: f32,
    /// Has most of the window, so the lanes spread out and each one shows its names.
    pub full: bool,
}

/// How far below the top the focused lane sits, and with room for more names in full screen.
const FOCUS: f32 = 50.0;
const FOCUS_FULL: f32 = 92.0;
/// Names over a line in full screen, one above the other.
const ROWS: usize = 4;
const ROW: f32 = 15.0;
const LABEL: f32 = 12.0;
/// The dotted line before something that is still to come.
const DOTS: f32 = 32.0;
/// Where Now rests, along the width. The room after it is for what is going on.
const ANCHOR: f32 = 0.74;
const MOST: f64 = 240.0;
/// For words that stay where they are put.
const FREE: (f32, f32) = (f32::MIN, f32::MAX);

fn focus(full: bool) -> f32 {
    if full { FOCUS_FULL } else { FOCUS }
}

/// Room for each lane. A full-screen timeline spreads all of them over its height, if they fit.
fn row(height: f32, full: bool, lanes: usize) -> f64 {
    if !full {
        return LANE;
    }
    let gaps = lanes.max(2) - 1;
    ((height - FOCUS_FULL - FOCUS) as f64 / gaps as f64).clamp(LANE, MOST)
}

struct State {
    cam: Camera,
    words: RefCell<Words>,
    /// The finished shapes, reused until something moves or changes.
    drawn: canvas::Cache,
    drawn_at: std::cell::Cell<(u8, f32, [f32; 2])>,
    labels: RefCell<Labels>,
    /// Frames are being asked for, and whether the last one moved.
    animating: bool,
    moving: bool,
    last_frame: Instant,
    last_move: Instant,
    version: u32,
    /// What the last picture was made from.
    shown: Shown,
    /// Changes with every new picture; see `draw`.
    picture: u8,
    /// What was on it before, and what came since, for as long as that stands out.
    known: HashSet<Mark>,
    new: Vec<(Mark, Instant)>,
}

type Shown = (u32, [Doing; 4], [String; 4], [Vec<Ahead>; 4], Vec<String>, Vec<Overlap>);

/// Tells the same commit or step in another history.
type Mark = (i64, String);

const POP: Duration = Duration::from_millis(550);
/// More at once are not news, but a history that was read for the first time.
const MOST_NEW: usize = 6;

fn marks(h: &History) -> impl Iterator<Item = Mark> {
    h.commits.iter().filter(|c| c.level != Level::Now).map(|c| (c.time, c.label.clone()))
}

/// Which commit names fit on each of the lanes `from..to`. Chosen from the start of history rather than from
/// the screen edge, so names do not flicker while panning.
#[derive(Default)]
struct Labels {
    made_for: Option<(usize, usize, u64, u32, usize)>,
    /// For each of the lanes, in order, and how far up.
    commits: Vec<Vec<(usize, usize)>>,
}

impl Labels {
    fn update(&mut self, h: &History, version: u32, (from, to): (usize, usize), scale: f64, rows: usize) {
        let wanted = Some((from, to, scale.to_bits(), version, rows));
        if self.made_for == wanted {
            return;
        }
        self.made_for = wanted;
        let mut taken = vec![vec![BTreeMap::<i64, i64>::new(); rows]; to - from];
        self.commits = vec![Vec::new(); to - from];
        for level in [Level::Milestone, Level::Task, Level::Commit, Level::Step] {
            if visibility(level, scale) < 0.6 {
                continue;
            }
            for (i, c) in h.commits.iter().enumerate().rev() {
                if c.level != level || !(from..to).contains(&h.lane_of[i]) {
                    continue;
                }
                let lane = h.lane_of[i] - from;
                let start = (c.x * scale) as i64;
                let end = start + (c.label.chars().count() as f32 * LABEL * 0.6) as i64 + 16;
                // Steps have one row, so that they leave the rest to what was made.
                let rows = if level == Level::Step { 1 } else { rows };
                let free = |t: &BTreeMap<i64, i64>| t.range(..end).next_back().is_none_or(|(_, &e)| e <= start);
                if let Some(row) = taken[lane][..rows].iter().position(free) {
                    taken[lane][row].insert(start, end);
                    self.commits[lane].push((i, row));
                }
            }
        }
        self.commits.iter_mut().for_each(|c| c.sort_unstable());
    }
}

impl Timeline<'_> {
    fn shown(&self) -> Shown {
        (self.version, self.states, self.notes.clone(), self.ahead.clone(), self.next.clone(), self.overlaps.clone())
    }
}

impl State {
    fn view(&self, bounds: Rectangle, dpi: f32, full: bool) -> Area {
        let d = dpi as f64;
        let scale = self.cam.scale * d;
        Area {
            x: self.cam.x * scale - (bounds.width * ANCHOR) as f64 * d,
            y: self.cam.top() * self.cam.row * d - focus(full) as f64 * d,
            w: (bounds.width as f64 * d).ceil(),
            h: (bounds.height as f64 * d).ceil(),
            scale,
            lane: self.cam.row * d,
            dpi: d,
            full,
        }
    }

    fn wake<M>(&mut self, shell: &mut Shell<'_, M>) {
        if !self.animating {
            self.animating = true;
            self.last_frame = Instant::now();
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
        tree::State::new(State {
            cam: Camera::new(self.history.end, self.history.lanes),
            words: RefCell::default(),
            drawn: canvas::Cache::new(),
            drawn_at: Default::default(),
            labels: RefCell::default(),
            animating: false,
            moving: false,
            last_frame: now,
            last_move: now,
            version: self.version,
            shown: self.shown(),
            picture: 0,
            known: marks(self.history).collect(),
            new: Vec::new(),
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.version != self.version {
            s.version = self.version;
            let before = std::mem::replace(&mut s.known, marks(self.history).collect());
            let new: Vec<_> = s.known.difference(&before).cloned().collect();
            if glow::moves() && !before.is_empty() && (1..=MOST_NEW).contains(&new.len()) {
                s.new.extend(new.into_iter().map(|mark| (mark, Instant::now())));
            }
            if s.cam.extend(self.history.end, self.history.lanes) && !s.animating {
                s.animating = true;
                s.last_frame = Instant::now();
            }
        }
        let shown = self.shown();
        if s.shown != shown {
            s.shown = shown;
            s.picture = s.picture.wrapping_add(1);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let s = tree.state.downcast_mut::<State>();
        let height = limits.max().height;
        let row = row(height, self.full, self.history.lanes);
        let last = focus(self.full) as f64 + self.history.lanes.saturating_sub(1) as f64 * row;
        let fixed = last + LABEL as f64 <= height as f64;
        if (s.cam.row, s.cam.fixed) != (row, fixed) {
            (s.cam.row, s.cam.fixed) = (row, fixed);
            s.picture = s.picture.wrapping_add(1);
        }
        layout::atomic(limits, Length::Fill, Length::Fill)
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
            if s.animating {
                s.picture = s.picture.wrapping_add(1);
                let dt = now.saturating_duration_since(s.last_frame).as_secs_f64();
                s.last_frame = *now;
                // One more frame after the last movement, to draw any text that was put off.
                let moving = s.cam.step(dt);
                s.animating = moving || s.moving || s.words.get_mut().pending;
                s.moving = moving;
                if s.animating {
                    shell.request_redraw();
                }
            }
            if !s.new.is_empty() {
                s.new.retain(|(_, since)| now.saturating_duration_since(*since) < POP);
                s.picture = s.picture.wrapping_add(1);
                shell.request_redraw_at(*now + glow::FRAME);
            }
            return;
        }

        let anchor = bounds.x + bounds.width * ANCHOR;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(bounds) {
                    s.cam.press((p.x as f64, p.y as f64));
                    s.last_move = Instant::now();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position: p }) if s.cam.dragging() => {
                let dt = s.last_move.elapsed().as_secs_f64();
                s.last_move = Instant::now();
                s.cam.drag_to((p.x as f64, p.y as f64), dt);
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
                let at = cursor.position().map_or(0.0, |p| (p.x - anchor) as f64);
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
                    keyboard::Key::Named(Named::Home | Named::End) => s.cam.go_to_now(),
                    keyboard::Key::Character("+" | "=") => s.cam.zoom_by(1.5, 0.0),
                    keyboard::Key::Character("-") => s.cam.zoom_by(1.0 / 1.5, 0.0),
                    _ => return,
                }
                shell.capture_event();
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
        let view = s.view(bounds, self.dpi, self.full);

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
        words.next_frame(s.animating);
        // Gives the places it starts and ends at. What would go past `end` moves to the left, as far as `least`, or is
        // left out.
        let mut fit = |r: &mut Renderer, content: &str, x: f32, y: f32, (least, end): (f32, f32), may_move: bool, color, alpha: f32| {
            let mut p = words.get(content, LABEL * self.dpi, color, alpha)?;
            let most = end - (p.x + p.w) as f32 / self.dpi;
            if x > most && !may_move {
                return None;
            }
            let x = x.min(most).max(least);
            p.x += ((x - bounds.x) * self.dpi).round() as i64;
            p.y += ((y - bounds.y) * self.dpi).round() as i64;
            let to = x + (p.w as f32) / self.dpi;
            place(r, p);
            Some((x, to))
        };
        let x_of = |unit: f64| {
            bounds.x + ((unit - s.cam.x) * s.cam.scale) as f32 + bounds.width * ANCHOR
        };
        let colors = style::now();
        let ink = |a: f32| Color { a, ..style::color(colors.ink) };

        // Iced's CPU renderer repaints each changed label and tile as its own area, and areas that
        // overlap are painted again and again. A layer whose bounds differ from last time is
        // repainted once, as a whole, so grow it by an invisible amount for each new picture.
        let grow = 0.001 * (1 + s.picture % 64) as f32;
        let layer = Rectangle { height: bounds.height + grow, ..bounds };
        r.with_layer(layer, |r| {
            let focus_at = self::focus(self.full);
            let focus = bounds.y + focus_at;
            let half = LANE as f32 / 2.0;
            let (row, top) = (s.cam.row, s.cam.top());
            let band = focus + ((s.cam.y - top) * row) as f32;
            fill(r, bounds.x, band - half, bounds.width, half * 2.0, ink(0.035));
            // Now, with a faint glow to the side where things are going on.
            let now = x_of(h.end).round();
            const STEPS: usize = 16;
            for i in 0..STEPS {
                let left = 1.0 - i as f32 / STEPS as f32;
                fill(r, now + 2.0 * i as f32, bounds.y, 2.0, bounds.height, ink(0.12 * left * left));
            }
            fill(r, now, bounds.y, 1.0, bounds.height, ink(0.6));

            let drawn = (s.picture, self.dpi, style::clear());
            if s.drawn_at.replace(drawn) != drawn {
                s.drawn.clear();
            }
            let new: Vec<_> = s.new.iter().filter_map(|((time, label), since)| {
                let at = h.commits.iter().rposition(|c| c.time == *time && c.label == *label && c.level != Level::Now)?;
                Some((at, (since.elapsed().as_secs_f32() / POP.as_secs_f32()).min(1.0)))
            }).collect();
            let geometry = s.drawn.draw(r, bounds.size(), |frame| {
                paint::on_canvas(frame, h, self.states, view, &new);
            });
            r.with_translation(iced::Vector::new(bounds.x, bounds.y), |r| r.draw_geometry(geometry));

            let main = colors.ink;
            let mut labels = s.labels.borrow_mut();
            let lanes = match self.full {
                true => {
                    let first = (top - focus_at as f64 / row).ceil().max(0.0) as usize;
                    let last = top + (bounds.height - focus_at) as f64 / row;
                    (first, (last.floor() as usize + 1).clamp(first, h.lanes.max(first)))
                }
                false => (s.cam.lane, s.cam.lane + 1),
            };
            let rows = if self.full { (((row as f32 - 30.0) / ROW) as usize).clamp(1, ROWS) } else { 1 };
            labels.update(h, self.version, lanes, s.cam.scale, rows);
            for (lane, commits) in (lanes.0..).zip(&labels.commits) {
                let lane_y = focus + ((lane as f64 - top) * row) as f32;
                // Above it are the dates.
                if lane_y - 22.0 < bounds.y + 5.0 + LABEL {
                    continue;
                }
                // Who made each branch, at its start or, while that is out of view, at the edge.
                let mut names: Vec<(f32, f32)> = Vec::new();
                for b in h.branches.iter().filter(|b| self.full && b.lane == lane && !b.resting) {
                    let Some((name, agent)) = b.who.and_then(|_| h.maker(b)) else { continue };
                    let last = b.merge.unwrap_or(*b.commits.last().expect("lines have commits"));
                    let (start, end) = (x_of(b.fork.map_or(h.commits[b.commits[0]].x, |_| b.leaves)), x_of(h.commits[last].x));
                    if end < bounds.x + 40.0 || start > bounds.x + bounds.width || end - start < 24.0 {
                        continue;
                    }
                    let x = (start + if b.fork.is_some() { 27.0 } else { 0.0 }).max(bounds.x + 10.0);
                    let color = scene::tint(h, b.who.unwrap_or(0), agent);
                    if names.iter().all(|&(from, to)| x > to + 8.0 || x + 40.0 < from)
                        && let Some(at) = fit(r, &name, x, lane_y + 8.0, (f32::MIN, now - 8.0), false, color, 1.0)
                    {
                        names.push(at);
                    }
                }
                let from = commits.partition_point(|&(c, _)| x_of(h.commits[c].x) < bounds.x - 260.0);
                let to = commits.partition_point(|&(c, _)| x_of(h.commits[c].x) <= bounds.x + bounds.width);
                // From the newest back. That one makes room for Now, and the one before it for that.
                let mut end = [now - 8.0; ROWS];
                for (i, &(c, up)) in commits[from..to].iter().rev().enumerate() {
                    let c = &h.commits[c];
                    let a = if c.level == Level::Commit { 0.6 } else { 0.95 };
                    let y = lane_y - 22.0 - up as f32 * ROW;
                    if let Some((x, _)) = fit(r, &c.label, x_of(c.x) - 3.0, y, (f32::MIN, end[up]), i == 0, main, a) {
                        end[up] = x - 8.0;
                        if up > 0 {
                            // From the name down to its dot.
                            fill(r, x_of(c.x).round(), y + LABEL + 3.0, 1.0, lane_y - y - LABEL - 7.0, ink(0.16));
                        }
                    }
                }
            }

            // A bar from one agent to the other, where both are now.
            let at = |i: usize| h.branches.iter().find(|b| b.agent == Some(i)).map(|b| focus + ((b.lane as f64 - top) * row) as f32);
            for (n, o) in self.overlaps.iter().enumerate() {
                let (Some(a), Some(b)) = (at(o.agents.0), at(o.agents.1)) else { continue };
                let x = x_of(h.end) - 2.0 - 7.0 * n as f32;
                let warn = style::color(colors.attention);
                fill(r, x - 3.0, a.min(b), 10.0, (a - b).abs(), Color { a: 0.2, ..warn });
                fill(r, x, a.min(b), 4.0, (a - b).abs(), warn);
                for y in [a, b] {
                    let ring = Rectangle { x: x_of(h.end) - 9.0, y: y - 9.0, width: 18.0, height: 18.0 };
                    if ring.y >= bounds.y && ring.y + ring.height <= bounds.y + bounds.height {
                        let border = iced::Border { color: warn, width: 2.5, radius: 9.0.into() };
                        r.fill_quad(renderer::Quad { bounds: ring, border, ..Default::default() }, Color::TRANSPARENT);
                    }
                }
            }
            for b in h.branches.iter().filter(|b| b.agent.is_some() || b.lane == 0) {
                let last = &h.commits[*b.commits.last().expect("lines have commits")];
                let y = focus + ((b.lane as f64 - top) * row) as f32;
                if last.level != Level::Now || y < bounds.y + LABEL {
                    continue;
                }
                let (words, color) = match b.agent {
                    Some(i) => (self.notes[i].as_str(), colors.agents[i]),
                    None => ("Your project", main),
                };
                // At the right edge, or beyond it while Now is that far to the right.
                let node = x_of(last.x);
                let Some((mut end, _)) = fit(r, words, f32::MAX, y - LABEL * 0.7, (node + 16.0, bounds.x + bounds.width - 12.0), true, color, 1.0) else { continue };
                for o in &self.overlaps {
                    let other = match b.agent {
                        Some(i) if i == o.agents.0 => o.agents.1,
                        Some(i) if i == o.agents.1 => o.agents.0,
                        _ => continue,
                    };
                    let files = match &o.files[..] {
                        [one] => history::shorten(one.rsplit('/').next().unwrap_or(one)),
                        more => format!("{} files", more.len()),
                    };
                    let words = format!("{files}: {} too", agent::name(other));
                    if end - 17.0 - words.chars().count() as f32 * LABEL * 0.62 < node + 16.0 {
                        break;
                    }
                    let Some((from, to)) = fit(r, &words, f32::MAX, y - LABEL * 0.7, (node, end - 17.0), true, colors.attention, 1.0) else { break };
                    let area = Rectangle { x: from - 7.0, y: y - LABEL * 0.7 - 2.0, width: to - from + 14.0, height: LABEL * 1.4 + 4.0 };
                    if let Some(area) = area.intersection(&bounds) {
                        let border = iced::Border { color: style::color(colors.attention), width: 1.0, radius: 5.0.into() };
                        r.fill_quad(renderer::Quad { bounds: area, border, ..Default::default() }, Color { a: 0.18, ..style::color(colors.attention) });
                    }
                    end = from - 7.0;
                }
                // What is still to come, from the dot on, for as long as there is room.
                let mut x = node;
                let next = self.next.iter().map(|words| (words.as_str(), false));
                let ahead = b.agent.map(|i| self.ahead[i].iter().map(|a| (a.words.as_str(), a.begun)));
                let all: Vec<_> = ahead.map_or_else(|| next.collect(), Iterator::collect);
                for (words, begun) in all {
                    let words = history::shorten(words);
                    let room = words.chars().count() as f32 * LABEL * 0.62 + DOTS + 16.0;
                    if x + room > end - 8.0 {
                        break;
                    }
                    let alpha = if begun { 0.75 } else { 0.42 };
                    let tint = Color { a: alpha, ..style::color(color) };
                    let mut dot = x + 9.0;
                    while dot < x + DOTS - 5.0 {
                        fill(r, dot, y - 1.0, 2.0, 2.0, tint);
                        dot += 5.0;
                    }
                    let ring = Rectangle { x: x + DOTS - 1.0, y: y - 3.5, width: 7.0, height: 7.0 };
                    let border = iced::Border { color: tint, width: 1.5, radius: 3.5.into() };
                    if ring.y >= bounds.y && ring.y + ring.height <= bounds.y + bounds.height {
                        let inside = if begun { tint } else { Color::TRANSPARENT };
                        r.fill_quad(renderer::Quad { bounds: ring, border, ..Default::default() }, inside);
                    }
                    let Some((_, to)) = fit(r, &words, x + DOTS + 11.0, y - LABEL * 0.7, FREE, false, color, alpha) else { break };
                    x = to;
                }
            }

            // Dates sit at fixed places in the history, twice as many each time there is room.
            let step = (130.0 / s.cam.scale).log2().ceil().exp2();
            let before = (bounds.width * ANCHOR) as f64 / s.cam.scale;
            let after = bounds.width as f64 / s.cam.scale - before;
            let mut unit = ((s.cam.x - before) / step).floor().max(0.0) * step;
            // Not over the word that marks Now.
            while unit <= (s.cam.x + after).min(h.end - 90.0 / s.cam.scale) {
                let c = h.commits.partition_point(|c| c.x < unit).min(h.commits.len() - 1);
                fit(r, &h.commits[c].date, x_of(unit), bounds.y + 5.0, FREE, false, main, 0.4);
                unit += step;
            }
            fit(r, "NOW", x_of(h.end) + 7.0, bounds.y + 5.0, FREE, false, main, 0.8);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_spread_out_only_when_full() {
        assert_eq!(row(230.0, false, 5), LANE);
        // All five show at the usual height.
        assert!(FOCUS as f64 + 4.0 * LANE < crate::places::TIMELINE as f64);
        for lanes in [1, 2, 5, 400] {
            for height in [300.0, 600.0, 900.0, 2000.0] {
                let room = row(height, true, lanes);
                assert!((LANE..=MOST).contains(&room));
                let last = FOCUS_FULL as f64 + (lanes - 1) as f64 * room;
                assert!(last < height as f64 || room == LANE, "{lanes} {height}");
            }
        }
        assert!(row(700.0, true, 5) > 3.0 * LANE);
    }
}
