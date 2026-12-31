//! The icon in the system tray, over D-Bus. With it, closing the window only hides the app.

use crate::agent::State;
use crate::icon;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{MenuItem, StandardItem};
use ksni::{Icon, Status, ToolTip, Tray};
use std::sync::mpsc::{Sender, channel};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// A click on the icon: brings the window up, or puts it away.
    Click,
    Show,
    /// To this agent, in the workspace with this place.
    Agent(usize, usize),
    StopAll,
    Quit,
    /// The desktop has no tray any more.
    Gone,
    /// It has one.
    There,
}

/// An agent that is open: its workspace and number, its name, and what it is doing.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub at: (usize, usize),
    pub name: String,
    pub state: State,
}

struct Item {
    lines: Vec<Line>,
    pictures: [Vec<Icon>; 2],
    tell: Box<dyn Fn(Act) + Send>,
}

/// The app's icon, or the same with a light on its corner, which says that an agent needs the user.
fn pictures(light: bool) -> Vec<Icon> {
    let picture = |side: u32| {
        let mut picture = icon::picture(side)?;
        if light {
            let radius = side as f32 * 0.2;
            let middle = side as f32 - radius - 0.5;
            for (x, y, pixel) in picture.enumerate_pixels_mut() {
                let far = (x as f32 + 0.5 - middle).hypot(y as f32 + 0.5 - middle);
                let share = (radius + 0.5 - far).clamp(0.0, 1.0);
                let color = [255.0, 214.0, 90.0, 255.0];
                for (to, from) in pixel.0.iter_mut().zip(color) {
                    *to = (*to as f32 + (from - *to as f32) * share).round() as u8;
                }
            }
        }
        let data = picture.pixels().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        Some(Icon { width: side as i32, height: side as i32, data })
    };
    [22, 32, 48, 64].into_iter().filter_map(picture).collect()
}

impl Item {
    fn button(label: impl Into<String>, act: Act) -> MenuItem<Self> {
        // An underscore would underline the next letter instead.
        let label = label.into().replace('_', "__");
        StandardItem { label, activate: Box::new(move |item: &mut Self| (item.tell)(act)), ..Default::default() }.into()
    }

    fn waits(&self) -> bool {
        self.lines.iter().any(|l| l.state == State::Waiting)
    }
}

impl Tray for Item {
    fn id(&self) -> String {
        icon::APP.into()
    }

    fn title(&self) -> String {
        "AIDE".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.pictures[usize::from(self.waits())].clone()
    }

    fn attention_icon_pixmap(&self) -> Vec<Icon> {
        self.pictures[1].clone()
    }

    fn status(&self) -> Status {
        if self.waits() { Status::NeedsAttention } else { Status::Active }
    }

    fn tool_tip(&self) -> ToolTip {
        let lines: Vec<String> = self.lines.iter().map(|l| format!("{}: {}", l.name, l.state.words())).collect();
        ToolTip { title: "AIDE".into(), description: lines.join("<br>"), ..Default::default() }
    }

    fn activate(&mut self, _: i32, _: i32) {
        (self.tell)(Act::Click);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut all = vec![Self::button("Show AIDE", Act::Show), MenuItem::Separator];
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 && self.lines[i - 1].at.0 != l.at.0 {
                all.push(MenuItem::Separator);
            }
            all.push(Self::button(format!("{}: {}", l.name, l.state.words()), Act::Agent(l.at.0, l.at.1)));
        }
        if !self.lines.is_empty() {
            all.extend([MenuItem::Separator, Self::button("Stop all agents", Act::StopAll)]);
        }
        all.push(Self::button("Quit, agents keep running", Act::Quit));
        all
    }

    fn watcher_online(&self) {
        (self.tell)(Act::There);
    }

    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        (self.tell)(Act::Gone);
        true
    }
}

/// Puts the icon there, if the desktop has a tray, until what this returns is dropped. Send it what the
/// icon should say.
pub fn start(tell: impl Fn(Act) + Send + 'static) -> Sender<Vec<Line>> {
    let (to, lines) = channel();
    std::thread::spawn(move || {
        let tell: Box<dyn Fn(Act) + Send> = Box::new(tell);
        let item = Item { lines: Vec::new(), pictures: [pictures(false), pictures(true)], tell };
        let Ok(handle): Result<Handle<Item>, _> = item.spawn() else { return };
        handle.update(|item| (item.tell)(Act::There));
        for new in lines {
            handle.update(|item| item.lines = new);
        }
        handle.shutdown().wait();
    });
    to
}
