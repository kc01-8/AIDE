//! Turns history into shapes for one rectangle of the timeline, filtered by zoom.

use super::history::{History, Level};
use crate::agent::State;
use crate::glow;
use crate::steps::Act;
use crate::style;

pub type Rgb = [u8; 3];

/// The colour of someone's work: that of the agent, or else one of the style's for each person.
pub fn tint(h: &History, who: usize, agent: Option<usize>) -> Rgb {
    let colors = style::now();
    let agent = agent.or(h.people[who].agent);
    if let Some(i) = agent {
        return colors.agents[i];
    }
    // Not one that looks like an agent's, as long as the style has others.
    let far = |c: &&Rgb| colors.agents.iter().all(|a| a.iter().zip(*c).map(|(a, c)| a.abs_diff(*c) as u32).sum::<u32>() > 60);
    let free: Vec<&Rgb> = colors.lines.iter().filter(far).collect();
    // The user's own agents take no place in the row.
    let at = h.people[..who].iter().filter(|p| p.agent.is_none()).count();
    if free.is_empty() { colors.lines[at % colors.lines.len()] } else { *free[at % free.len()] }
}

pub enum Cmd {
    Move(f32, f32),
    Curve([f32; 6]),
}

pub enum Shape {
    Path { cmds: Vec<Cmd>, width: f32, color: Rgb, alpha: f32 },
    /// A level line, by far the most common shape and much cheaper than a path.
    Level { x0: f32, x1: f32, y: f32, width: f32, color: Rgb, alpha: f32 },
    /// Light around a dot, without an edge.
    Halo { x: f32, y: f32, r: f32, color: Rgb, alpha: f32 },
    Dot { x: f32, y: f32, r: f32, color: Rgb, alpha: f32, solid: bool },
}

/// Connectors crossing more lanes than this are cut to a stub at each end. Drawn whole, they hide
/// the lanes they pass over and say little about where they go.
const REACH: usize = 4;
/// In full screen there is room for longer ones.
const FULL_REACH: usize = 12;

/// A rectangle in timeline pixels: unit * scale across, lane * lane height down.
#[derive(Clone, Copy)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: f64,
    pub lane: f64,
    /// Pixels per point, for line widths and dot sizes.
    pub dpi: f64,
    /// Full screen, where old branches count as much as the new ones.
    pub full: bool,
}

fn fade(v: f64, from: f64, to: f64) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0) as f32
}

/// How visible each kind of commit is: milestones always, then tasks, then single commits.
pub fn visibility(level: Level, points_per_unit: f64) -> f32 {
    match level {
        Level::Milestone | Level::Now => 1.0,
        Level::Task => fade(points_per_unit, 1.0, 2.0),
        Level::Commit => fade(points_per_unit, 4.0, 7.0),
        Level::Step => fade(points_per_unit, 8.0, 14.0),
    }
}

/// `new` has the dots that are just coming in, each with how far it is, from 0 to 1.
pub fn shapes(h: &History, states: [State; 4], a: Area, new: &[(usize, f32)]) -> Vec<Shape> {
    let colors = style::now();
    let mut lines = Vec::new();
    let mut dots = Vec::new();
    let d = a.dpi;
    let pad = 12.0 * d;
    let (left, right) = (a.x - pad, a.x + a.w + pad);
    let (top, bottom) = (a.y - pad, a.y + a.h + pad);
    let row = |lane: usize| lane as f64 * a.lane;
    let unit = |c: usize| h.commits[c].x * a.scale;

    for (i, b) in h.branches.iter().enumerate() {
        let first = unit(b.commits[0]);
        let last = unit(*b.commits.last().unwrap());
        let start = b.fork.map_or(first, |_| b.leaves * a.scale);
        let end = b.merge.map_or(last, unit);
        if end < left || start > right {
            continue;
        }
        let y = row(b.lane);
        let ends = [b.fork, b.merge].map(|c| c.map(|c| h.lane_of[c]));
        let near_lane = |to: usize| to.abs_diff(b.lane) <= if a.full { FULL_REACH } else { REACH };
        let seen = |lane: usize| (top..=bottom).contains(&row(lane));
        // Something shows if the line itself, either end, or a connector between them does.
        let shows = seen(b.lane)
            || ends.iter().flatten().any(|&to| {
                seen(to) || near_lane(to) && row(to.min(b.lane)) < top && row(to.max(b.lane)) > bottom
            });
        if !shows {
            continue;
        }
        // Branches too short to read are clutter when zoomed out.
        let alpha = if i == 0 || b.agent.is_some() { 1.0 } else { fade((end - start) / d, 8.0, 24.0) };
        if alpha == 0.0 {
            continue;
        }
        let color = match b.agent {
            Some(agent) => colors.agents[agent],
            None if i == 0 => colors.ink,
            None => b.who.map_or(colors.lines[i % colors.lines.len()], |who| tint(h, who, None)),
        };
        // Old lines step back behind the ones that are moving now.
        let alpha = if i == 0 || b.agent.is_some() || a.full { alpha } else { alpha * 0.55 };

        let bend = (22.0 * d).min((end - start) / 2.0);
        let px = |v: f64| (v.clamp(left - 100.0, right + 100.0) - a.x) as f32;
        let py = |v: f64| (v - a.y) as f32;
        let alpha_line = alpha * 0.85;
        let width = if i == 0 || b.agent.is_some() { 2.0 } else { 1.25 } * d as f32;
        // `at` is the commit joined to, and `turn` is where this branch's own level line begins.
        let mut connect = |at: f64, turn: f64, to: usize| {
            if at.max(turn) < left || at.min(turn) > right {
                return;
            }
            let (x0, x1) = ((at - a.x) as f32, (turn - a.x) as f32);
            let (y0, y1) = (py(row(to)), py(y));
            let mid = (x0 + x1) / 2.0;
            let mut path = |cmds, alpha| lines.push(Shape::Path { cmds, width, color, alpha });
            if near_lane(to) {
                let curve = Cmd::Curve([mid, y0, mid, y1, x1, y1]);
                path(vec![Cmd::Move(x0, y0), curve], alpha_line);
            } else {
                // Joining the main line is a task-sized event, so stubs fade out with tasks.
                let alpha = alpha_line * 0.6 * visibility(Level::Task, a.scale / d);
                if alpha == 0.0 {
                    return;
                }
                let stub = a.lane as f32 * 0.4 * (y1 - y0).signum();
                if seen(to) {
                    let curve = Cmd::Curve([mid, y0, mid, y0 + stub * 0.5, mid, y0 + stub]);
                    path(vec![Cmd::Move(x0, y0), curve], alpha);
                }
                if seen(b.lane) {
                    let curve = Cmd::Curve([mid, y1 - stub * 0.5, mid, y1, x1, y1]);
                    path(vec![Cmd::Move(mid, y1 - stub), curve], alpha);
                }
            }
        };
        let from = if b.fork.is_some() { start + bend } else { start };
        let to = if b.merge.is_some() { end - bend } else { end };
        if let Some(lane) = ends[0].filter(|_| !b.resting) {
            connect(start, from, lane);
        }
        if let Some(lane) = ends[1] {
            connect(end, to, lane);
        }
        if !b.resting && seen(b.lane) && to >= left && from <= right {
            let (x0, x1) = (px(from), px(to));
            lines.push(Shape::Level { x0, x1, y: py(y), width, color, alpha: alpha_line });
        }

        if y < top || y > bottom {
            continue;
        }
        let from = b.commits.partition_point(|&c| unit(c) < left);
        for &c in b.commits[from..].iter().take_while(|&&c| unit(c) <= right) {
            let level = h.commits[c].level;
            let alpha = alpha * visibility(level, a.scale / d);
            if alpha > 0.0 {
                let r = match level {
                    Level::Milestone => 6.5,
                    Level::Task => 4.5,
                    Level::Commit => 3.0,
                    Level::Step => 2.0,
                    Level::Now => 6.0,
                } * d as f32;
                let act = h.commits[c].act.and_then(|act| Act::COLORED.iter().position(|a| *a == act));
                let own = act.and_then(|i| colors.acts[i]);
                // An agent's commit on the main line is in the agent's colour.
                let by = h.commits[c].who.and_then(|who| h.people[who].agent).map(|i| colors.agents[i]);
                let (color, r) = own.map_or((by.unwrap_or(color), r), |own| (own, r * 1.4));
                let busy = level == Level::Now && b.agent.is_some_and(|i| states[i].busy());
                let solid = busy || own.is_some();
                let (x, y) = ((unit(c) - a.x) as f32, py(y));
                let mut halo = |r, alpha| dots.push(Shape::Halo { x, y, r, color, alpha });
                if busy && glow::glows() {
                    halo(r * 2.0, 0.1);
                    halo(r * 1.5, 0.18);
                }
                // A new one grows into place while a ring runs out from it.
                let r = match new.iter().find(|(i, _)| *i == c) {
                    Some(&(_, share)) => {
                        halo(r * (1.0 + 3.5 * share), 0.45 * (1.0 - share));
                        r * (1.0 + 0.8 * (share * std::f32::consts::PI).sin() - 0.6 * (1.0 - share).powi(4))
                    }
                    None => r,
                };
                dots.push(Shape::Dot { x, y, r, color, alpha, solid });
            }
        }
    }
    lines.extend(dots);
    lines
}
