//! Where everything goes in the window. Four agents have a corner each. Two or three share the
//! space the way the user chose, in the order of their names.

use iced::{Point, Rectangle, Size, Vector};
use serde::Deserialize;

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
    pub layout: Layout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Portrait,
    Landscape,
}

/// How two and three agents share the space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layout {
    pub two: Shape,
    pub three: Shape,
}

/// A place in a grid of two by two: column, row, and how many of each it takes.
pub type Slot = [u8; 4];

impl Layout {
    pub fn slots(self, agents: usize) -> &'static [Slot] {
        use Shape::{Landscape, Portrait};
        match (agents, self.two, self.three) {
            (0, ..) => &[],
            (1, ..) => &[[0, 0, 2, 2]],
            (2, Portrait, _) => &[[0, 0, 1, 2], [1, 0, 1, 2]],
            (2, Landscape, _) => &[[0, 0, 2, 1], [0, 1, 2, 1]],
            (3, _, Portrait) => &[[0, 0, 1, 2], [1, 0, 1, 1], [1, 1, 1, 1]],
            (3, _, Landscape) => &[[0, 0, 1, 1], [1, 0, 1, 1], [0, 1, 2, 1]],
            _ => &[[0, 0, 1, 1], [1, 0, 1, 1], [0, 1, 1, 1], [1, 1, 1, 1]],
        }
    }
}

/// Where a slot is in an area of this size, with `gap` between slots.
pub fn slot(size: Size, gap: f32, [column, row, columns, rows]: Slot) -> Rectangle {
    let along = |all: f32, from: u8, count: u8| {
        let half = ((all - gap) / 2.0).max(1.0);
        (f32::from(from) * (half + gap), if count == 2 { all } else { half })
    };
    let ((x, width), (y, height)) = (along(size.width, column, columns), along(size.height, row, rows));
    Rectangle { x, y, width, height }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Page {
    Graphs,
    Settings,
    /// Reference images, with the timeline's place too.
    Images,
    /// Asks for a project.
    Start,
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
    // Before there is a project it would be empty.
    let small = size.height < 2.0 * TIMELINE + BAR + PROMPT || extras.page == Some(Page::Start);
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

    let mut corners = [Rectangle::default(); 4];
    let shown = (0..4).filter(|&i| open[i]);
    for (i, &at) in shown.clone().zip(extras.layout.slots(shown.count())) {
        corners[i] = slot(Size::new(width, height), GAP, at) + Vector::new(left, top);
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
    if extras.page == Some(Page::Images) {
        let all = Rectangle::new(Point::new(left, top), Size::new(inner, (size.height - top - GAP).max(1.0)));
        let none = Rectangle::default();
        return Places { bar, prompt, timeline: none, usage: none, panel: none, page: all, workspace, corners, full, tall: false };
    }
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
    const TALL: Layout = Layout { two: Shape::Portrait, three: Shape::Portrait };
    const WIDE: Layout = Layout { two: Shape::Landscape, three: Shape::Landscape };
    const NONE: Extras = Extras { panel: false, page: None, timeline: false, layout: TALL };

    fn all_cases() -> impl Iterator<Item = [bool; 4]> {
        (0..16).map(|n| std::array::from_fn(|i| n >> i & 1 == 1))
    }

    #[test]
    fn agents_fill_the_workspace_without_overlapping() {
        let cases = all_cases().filter(|o| o.contains(&true));
        for (open, layout) in cases.flat_map(|o| [(o, TALL), (o, WIDE)]) {
            let p = arrange(SIZE, open, None, Extras { layout, ..NONE });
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
    fn two_and_three_agents_go_where_the_user_wants_them() {
        let at = |open, layout| arrange(SIZE, open, None, Extras { layout, ..NONE }).corners;
        let tall = |r: Rectangle| r.height > 400.0 && r.width < 500.0;
        let wide = |r: Rectangle| r.height < 250.0 && r.width > 900.0;

        // Any two, not only those with corners beside each other.
        let [a, _, _, d] = at([true, false, false, true], TALL);
        assert!(tall(a) && tall(d) && a.x < d.x, "{a:?} {d:?}");
        let [a, b, ..] = at([true, true, false, false], WIDE);
        assert!(wide(a) && wide(b) && a.y < b.y, "{a:?} {b:?}");

        let [_, b, c, d] = at([false, true, true, true], TALL);
        assert!(tall(b) && b.x < c.x && c.x == d.x && c.y < d.y, "{b:?} {c:?} {d:?}");
        let [_, b, c, d] = at([false, true, true, true], WIDE);
        assert!(wide(d) && b.x < c.x && b.y == c.y && c.y < d.y, "{b:?} {c:?} {d:?}");

        assert_eq!(at([true; 4], TALL), at([true; 4], WIDE));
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
