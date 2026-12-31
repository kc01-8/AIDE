//! Where everything goes in the window. An agent owns its corner and never moves; a neighbour may
//! stretch over an empty corner.

use iced::{Point, Rectangle, Size};

pub const BAR: f32 = 36.0;
pub const PROMPT: f32 = 38.0;
pub const TIMELINE: f32 = 230.0;
pub const USAGE: f32 = 32.0;
pub const PANEL: f32 = 320.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extras {
    pub panel: bool,
    pub page: Option<Page>,
    /// The timeline has the agents' place too.
    pub timeline: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Graphs,
    Settings,
}

/// The space around and between agents.
const GAP: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    pub bar: Rectangle,
    pub prompt: Rectangle,
    pub timeline: Rectangle,
    /// Right above the timeline, and gone with it.
    pub usage: Rectangle,
    /// On the right, beside the agents.
    pub panel: Rectangle,
    /// Over all agents, which keep their places behind it.
    pub page: Rectangle,
    pub workspace: Rectangle,
    /// Empty for corners without an agent.
    pub corners: [Rectangle; 4],
    /// The one agent on show, if it fills the window.
    pub full: Option<usize>,
    /// The timeline covers the agents, which keep their places behind it.
    pub tall: bool,
}

impl Places {
    pub fn shows(&self, corner: usize) -> bool {
        self.page.width == 0.0 && !self.tall && self.corners[corner].width > 0.0 && self.full.is_none_or(|f| f == corner)
    }

    /// Everything but the agents, in the order of the window's contents. Empty for what is not there.
    pub fn fixed(&self) -> [Rectangle; 6] {
        [self.bar, self.prompt, self.timeline, self.usage, self.panel, self.page]
    }
}

/// `full` fills the workspace. The others keep their size behind it, so their programs do not have
/// to redraw for nothing.
pub fn arrange(size: Size, open: [bool; 4], full: Option<usize>, extras: Extras) -> Places {
    let bar = Rectangle::new(Point::ORIGIN, Size::new(size.width, BAR.min(size.height)));
    let inner = (size.width - 2.0 * GAP).max(1.0);
    let prompt = Rectangle::new(Point::new(GAP, bar.height), Size::new(inner, PROMPT));
    // A small window keeps its agents and gives up the timeline.
    let below = (size.height - TIMELINE - GAP).max(0.0);
    let small = size.height < 2.0 * TIMELINE + BAR + PROMPT;
    let timeline = match small {
        true => Rectangle::default(),
        false => Rectangle::new(Point::new(GAP, below), Size::new(inner, TIMELINE)),
    };
    let top = bar.height + PROMPT + GAP;
    let end = if small { size.height } else { below - USAGE };
    let usage = match small {
        true => Rectangle::default(),
        false => Rectangle::new(Point::new(GAP, end), Size::new(inner, USAGE)),
    };
    // A narrow window has no room for it.
    let beside = if extras.panel && size.width >= 3.0 * PANEL { PANEL + GAP } else { 0.0 };
    let workspace =
        Rectangle::new(Point::new(0.0, top), Size::new(size.width - beside, (end - top).max(1.0)));
    let left = GAP;
    let width = (size.width - beside - 2.0 * GAP).max(1.0);
    // The usage line has room of its own around it.
    let height = (workspace.height - if small { GAP } else { 0.0 }).max(1.0);
    let half = |all: f32| ((all - GAP) / 2.0).max(1.0);

    let mut corners = [Rectangle::default(); 4];
    let rows = [open[0] || open[1], open[2] || open[3]];
    for i in (0..4).filter(|&i| open[i]) {
        let (row, column) = (i / 2, i % 2);
        let (mut at, mut size) = (Point::new(left, top), Size::new(width, height));
        if open[i ^ 1] {
            size.width = half(width);
            at.x += column as f32 * (size.width + GAP);
        }
        if rows[1 - row] {
            size.height = half(height);
            at.y += row as f32 * (size.height + GAP);
        }
        corners[i] = Rectangle::new(at, size);
    }
    let full = full.filter(|&i| open[i]);
    if let Some(i) = full {
        corners[i] = Rectangle::new(Point::new(left, top), Size::new(width, height));
    }
    let mut panel = match beside > 0.0 {
        true => Rectangle::new(Point::new(size.width - beside, top), Size::new(PANEL, height)),
        false => Rectangle::default(),
    };
    let page = match extras.page.is_some() {
        true => Rectangle::new(Point::new(left, top), Size::new(width, height)),
        false => Rectangle::default(),
    };
    let tall = extras.timeline && extras.page.is_none() && !small;
    let (mut timeline, mut usage) = (timeline, usage);
    if tall {
        let bottom = timeline.y + timeline.height;
        usage = Rectangle::new(Point::new(left, top - GAP), Size::new(width, USAGE));
        let under = usage.y + usage.height;
        timeline = Rectangle::new(Point::new(left, under), Size::new(width, bottom - under));
        if beside > 0.0 {
            panel.height = bottom - top;
        }
    }
    Places { bar, prompt, timeline, usage, panel, page, workspace, corners, full, tall }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size::new(1000.0, 800.0);
    const NONE: Extras = Extras { panel: false, page: None, timeline: false };

    fn all_cases() -> impl Iterator<Item = [bool; 4]> {
        (0..16).map(|n| std::array::from_fn(|i| n >> i & 1 == 1))
    }

    #[test]
    fn agents_fill_the_workspace_without_overlapping() {
        for open in all_cases().filter(|o| o.contains(&true)) {
            let p = arrange(SIZE, open, None, NONE);
            let shown: Vec<_> = (0..4).filter(|&i| p.shows(i)).map(|i| p.corners[i]).collect();
            assert_eq!(shown.len(), open.iter().filter(|o| **o).count());
            for (i, a) in shown.iter().enumerate() {
                assert!(shown[i + 1..].iter().all(|b| a.intersection(b).is_none()), "{open:?}");
            }
            let area: f32 = shown.iter().map(|r| r.width * r.height).sum();
            let all = arrange(SIZE, open, None, NONE).workspace;
            assert!(area > 0.94 * all.width * all.height, "{open:?} {area}");
            assert!(shown.iter().all(|r| r.intersection(&p.timeline).is_none()));
            assert!(shown.iter().all(|r| r.intersection(&p.prompt).is_none()));
            assert!(shown.iter().all(|r| r.intersection(&p.usage).is_none()));
        }
    }

    #[test]
    fn nobody_changes_sides() {
        for open in all_cases() {
            let p = arrange(SIZE, open, None, NONE);
            for i in (0..4).filter(|&i| open[i]) {
                let (alone, all) = (p.corners[i], arrange(SIZE, [true; 4], None, NONE).corners[i]);
                assert!(alone.contains(all.center()), "{open:?} {i}");
            }
        }
    }

    #[test]
    fn full_hides_the_others_but_keeps_their_size() {
        let p = arrange(SIZE, [true; 4], Some(2), NONE);
        assert_eq!((0..4).filter(|&i| p.shows(i)).collect::<Vec<_>>(), [2]);
        assert_eq!(p.corners[1], arrange(SIZE, [true; 4], None, NONE).corners[1]);
        assert_eq!(arrange(SIZE, [true, false, false, false], Some(3), NONE).full, None);
    }

    #[test]
    fn a_full_screen_timeline_covers_the_agents_but_keeps_their_size() {
        for panel in [false, true] {
            let before = arrange(SIZE, [true; 4], None, Extras { panel, ..NONE });
            let p = arrange(SIZE, [true; 4], None, Extras { panel, timeline: true, ..NONE });
            assert!((0..4).all(|i| !p.shows(i)));
            assert_eq!(p.corners, before.corners);
            assert!(p.timeline.height > 2.0 * before.timeline.height);
            assert_eq!(p.timeline.y + p.timeline.height, before.timeline.y + before.timeline.height);
            for (a, b) in [(p.timeline, p.usage), (p.timeline, p.panel), (p.usage, p.panel), (p.usage, p.prompt)] {
                assert!(a.intersection(&b).is_none(), "{a:?} {b:?}");
            }
        }
        let graphs = Extras { page: Some(Page::Graphs), timeline: true, ..NONE };
        assert!(!arrange(SIZE, [true; 4], None, graphs).tall);
        assert!(!arrange(Size::new(700.0, 400.0), [true; 4], None, Extras { timeline: true, ..NONE }).tall);
    }

    #[test]
    fn graphs_cover_the_agents_and_the_panel_sits_beside_them() {
        let both = arrange(SIZE, [true; 4], None, Extras { panel: true, page: Some(Page::Graphs), ..NONE });
        assert!((0..4).all(|i| !both.shows(i)));
        let panel = arrange(SIZE, [true; 4], None, Extras { panel: true, ..NONE });
        assert_eq!(panel.corners, both.corners);
        assert!(panel.corners.iter().all(|c| c.intersection(&panel.panel).is_none() && c.width > 0.0));
        let narrow = arrange(Size::new(700.0, 800.0), [true; 4], None, Extras { panel: true, ..NONE });
        assert_eq!(narrow.panel.width, 0.0);
    }
}
