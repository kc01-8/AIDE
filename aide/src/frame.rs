//! The window's own frame: the three buttons in the bar, for a window without a title bar.
//! Resizing at the edges comes with Iced for windows like that.

use crate::style;
use crate::press::{Face, Press, Status};
use iced::widget::{canvas, row};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    Move,
    Menu,
    Minimize,
    Maximize,
    Close,
}

struct Mark(Act, bool);

impl<M> canvas::Program<M> for Mark {
    type State = ();

    fn draw(&self, _: &(), r: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(r, area.size());
        let stroke = canvas::Stroke::default().with_color(style::ink().scale_alpha(style::clear()[0])).with_width(1.2);
        let (w, h) = (area.width, area.height);
        let mut line = |a: (f32, f32), b: (f32, f32)| {
            frame.stroke(&canvas::Path::line(Point::new(a.0, a.1), Point::new(b.0, b.1)), stroke);
        };
        match self {
            Self(Act::Minimize, _) => line((0.5, h / 2.0), (w - 0.5, h / 2.0)),
            Self(Act::Maximize, maximized) => {
                // Two windows behind each other once it is maximized.
                let by = if *maximized { 2.5 } else { 0.0 };
                let size = Size::new(w - 1.0 - by, h - 1.0 - by);
                frame.stroke(&canvas::Path::rectangle(Point::new(0.5, 0.5 + by), size), stroke);
                if *maximized {
                    let back = canvas::Path::new(|p| {
                        p.move_to(Point::new(0.5 + by, 0.5 + by));
                        p.line_to(Point::new(0.5 + by, 0.5));
                        p.line_to(Point::new(w - 0.5, 0.5));
                        p.line_to(Point::new(w - 0.5, h - 0.5 - by));
                        p.line_to(Point::new(w - 0.5 - by, h - 0.5 - by));
                    });
                    frame.stroke(&back, stroke);
                }
            }
            _ => {
                line((0.5, 0.5), (w - 0.5, h - 0.5));
                line((w - 0.5, 0.5), (0.5, h - 0.5));
            }
        }
        vec![frame.into_geometry()]
    }
}

pub fn buttons<'a, M: Clone + 'a>(maximized: bool, message: fn(Act) -> M) -> Element<'a, M> {
    let one = |act| {
        let mark = canvas(Mark(act, maximized)).width(Length::Fixed(10.0)).height(Length::Fixed(10.0));
        let look = |status| {
            let tint = match status {
                Status::Pressed => 0.18,
                Status::Hovered => 0.1,
                _ => 0.0,
            };
            let back = style::ink().scale_alpha(tint);
            Face { back, ink: style::ink(), line: Color::TRANSPARENT, thick: 0.0, round: 7.0 }
        };
        Press::new(mark, look).padding([7, 11]).on_press(message(act))
    };
    row![one(Act::Minimize), one(Act::Maximize), one(Act::Close)].into()
}
