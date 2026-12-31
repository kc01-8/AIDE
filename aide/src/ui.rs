//! The controls everything is built from, so that a button looks and answers the same everywhere.

use crate::press::{Face, Press, Status};
use crate::style::{self, Rgb8};
use crate::{MIDDLE, Message};
use iced::widget::{canvas, container, row, scrollable, space, text, text_input, toggler};
use iced::{Background, Border, Color, Element, Font, Length, Point, Rectangle, Renderer, Theme, font, mouse};

/// How much a button asks to be pressed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// No shape of its own until the mouse is on it, for bars and lists.
    Bare,
    Plain,
    /// The one that is chosen.
    On,
    /// The one thing to do next.
    Main,
}

/// The corners of panels, and those of what is inside them.
pub const ROUND: f32 = 8.0;

/// A page or list with a slim scrollbar, which is only as clear as it needs to be.
pub fn scroll<'a>(inside: impl Into<Element<'a, Message>>) -> scrollable::Scrollable<'a, Message> {
    let bar = scrollable::Scrollbar::new().width(6).scroller_width(6).margin(3);
    let look = |theme: &Theme, status| {
        let mut all = scrollable::default(theme, status);
        let clear = match status {
            scrollable::Status::Active { .. } => 0.14,
            scrollable::Status::Hovered { is_vertical_scrollbar_hovered: true, .. } => 0.4,
            scrollable::Status::Hovered { .. } => 0.24,
            scrollable::Status::Dragged { .. } => 0.55,
        };
        let border = Border { radius: 3.0.into(), ..Border::default() };
        let scroller = scrollable::Scroller { background: style::ink().scale_alpha(clear).into(), border };
        all.vertical_rail = scrollable::Rail { background: None, border, scroller };
        all
    };
    scrollable(inside).direction(scrollable::Direction::Vertical(bar)).width(Length::Fill).height(Length::Fill).style(look)
}

pub fn filled(color: Color, radius: f32) -> container::Style {
    let border = Border { radius: radius.into(), ..Border::default() };
    container::Style { background: Some(color.into()), border, ..Default::default() }
}

/// Dark or light, whichever reads better on `back`.
fn readable(back: Color) -> Color {
    let (dark, light) = (style::color(style::now().ground), Color::WHITE);
    if 0.299 * back.r + 0.587 * back.g + 0.114 * back.b > 0.45 { dark } else { light }
}

pub fn button_in<'a>(inside: impl Into<Element<'a, Message>>, color: Color, kind: Kind) -> Press<'a, Message> {
    let look = move |status| {
        use Status::{Disabled, Hovered, Pressed};
        let face = |back, ink, line| Face { back, ink, line, thick: 1.0, round: 7.0 };
        let ink = style::ink();
        if status == Disabled {
            let shape = if kind == Kind::Bare { 0.0 } else { 0.04 };
            return face(ink.scale_alpha(shape), ink.scale_alpha(0.35), Color::TRANSPARENT);
        }
        let pick = |rest: f32, hovered: f32, pressed: f32| match status {
            Hovered => hovered,
            Pressed => pressed,
            _ => rest,
        };
        match kind {
            Kind::Bare => face(color.scale_alpha(pick(0.0, 0.1, 0.18)), ink, Color::TRANSPARENT),
            Kind::Plain => face(color.scale_alpha(pick(0.08, 0.15, 0.22)), ink, color.scale_alpha(pick(0.07, 0.14, 0.2))),
            Kind::On => face(color.scale_alpha(pick(0.18, 0.25, 0.32)), ink, color.scale_alpha(pick(0.6, 0.75, 0.9))),
            Kind::Main => {
                let share = pick(0.0, 0.14, 0.0);
                let bright = |v: f32| v + (1.0 - v) * share;
                let alpha = pick(0.92, 1.0, 0.75);
                let back = Color { r: bright(color.r), g: bright(color.g), b: bright(color.b), a: alpha };
                face(back, readable(color), Color::TRANSPARENT)
            }
        }
    };
    Press::new(inside, look).padding([5, 12])
}

pub fn words<'a>(words: impl Into<String>) -> iced::widget::Text<'a> {
    text(words.into()).size(13).wrapping(text::Wrapping::None)
}

pub fn bold() -> Font {
    Font { weight: font::Weight::Semibold, ..Font::DEFAULT }
}

pub fn push<'a>(label: impl Into<String>, kind: Kind, press: Message) -> Element<'a, Message> {
    let color = if matches!(kind, Kind::On | Kind::Main) { style::accent() } else { style::ink() };
    button_in(words(label), color, kind).on_press(press).into()
}

/// A number between its two buttons, in one piece.
pub fn stepper<'a>(value: String, less: Option<Message>, more: Option<Message>) -> Element<'a, Message> {
    let end = |sign: &'static str, press: Option<Message>| {
        let sign = container(words(sign).size(15)).center_x(Length::Fill).center_y(Length::Fill);
        button_in(sign, style::ink(), Kind::Bare).width(28).height(26).padding(0).on_press_maybe(press)
    };
    let all = row![end("−", less), container(words(value)).center_x(46), end("+", more)].align_y(MIDDLE);
    let look = |_: &Theme| container::Style {
        border: Border { color: style::ink().scale_alpha(0.07), width: 1.0, radius: 7.0.into() },
        ..filled(style::ink().scale_alpha(0.08), 7.0)
    };
    container(all).padding(1).style(look).into()
}

/// A part of 100, with its number. Shows at once, and is kept when it is let go.
pub fn percent<'a>(least: f32, now: f32, slide: impl Fn(f32) -> Message + 'a, kept: Message) -> Element<'a, Message> {
    use iced::widget::slider::{self, Status};
    let look = |_: &Theme, status| {
        let (accent, ink) = (style::accent(), style::ink());
        let held = matches!(status, Status::Dragged | Status::Hovered);
        slider::Style {
            rail: slider::Rail {
                backgrounds: (accent.scale_alpha(0.85).into(), ink.scale_alpha(0.16).into()),
                width: 4.0,
                border: Border { radius: 2.0.into(), ..Border::default() },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: if held { ink } else { accent }.into(),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
            breakpoint: slider::Breakpoint { color: Color::TRANSPARENT },
        }
    };
    let bar = iced::widget::slider(least..=100.0, now, slide).on_release(kept).step(1.0f32).width(220).height(22).style(look);
    row![bar, words(format!("{now:.0}%"))].spacing(12).align_y(MIDDLE).into()
}

pub fn switch<'a>(on: bool, press: impl Fn(bool) -> Message + 'a) -> Element<'a, Message> {
    let look = move |_: &Theme, status| {
        let hovered = matches!(status, toggler::Status::Hovered { .. });
        let (back, knob) = match on {
            true => (style::accent().scale_alpha(if hovered { 1.0 } else { 0.88 }), readable(style::accent())),
            false => (style::ink().scale_alpha(if hovered { 0.28 } else { 0.2 }), style::ink()),
        };
        toggler::Style {
            background: back.into(),
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: knob.into(),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            border_radius: 11.0.into(),
            handle_radius: 8.0.into(),
            handle_margin: 3.0,
            padding_ratio: 0.1,
            text_color: None,
        }
    };
    toggler(on).size(22).spacing(0).on_toggle(press).style(look).into()
}

/// A key as it looks on a keyboard, or several of them.
pub fn caps<'a>(combo: &str) -> Element<'a, Message> {
    let mut parts: Vec<&str> = combo.split('+').filter(|p| !p.is_empty()).collect();
    if combo.ends_with("++") {
        parts.push("+");
    }
    let cap = |label: &str| {
        let look = |_: &Theme| container::Style {
            border: Border { color: style::ink().scale_alpha(0.2), width: 1.0, radius: 5.0.into() },
            ..filled(style::ink().scale_alpha(0.08), 5.0)
        };
        container(words(label).size(12).color(style::ink())).padding([2, 7]).style(look).into()
    };
    row(parts.into_iter().map(cap)).spacing(4).into()
}

/// A colour to pick, with a ring around the one in use. `usual` is what it is without a choice, and
/// has an outline.
pub fn swatch<'a>(color: Rgb8, on: bool, usual: bool, press: Message) -> Element<'a, Message> {
    let color = style::color(color);
    let look = move |status| {
        let back = if matches!(status, Status::Hovered | Status::Pressed) { color } else { color.scale_alpha(0.88) };
        let (line, thick) = if usual { (style::ink(), 2.0) } else { (Color::TRANSPARENT, 0.0) };
        Face { back, ink: color, line, thick, round: 8.0 }
    };
    let dot = Press::new(space(), look).width(16).height(16).padding(0).on_press(press);
    let ring = move |_: &Theme| container::Style {
        border: Border { color: if on { style::ink() } else { Color::TRANSPARENT }, width: 1.5, radius: 12.0.into() },
        ..Default::default()
    };
    container(dot).padding(4).style(ring).into()
}

struct Undo;

impl<M> canvas::Program<M> for Undo {
    type State = ();

    fn draw(&self, _: &(), r: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(r, area.size());
        let stroke = canvas::Stroke::default().with_color(style::ink().scale_alpha(style::clear()[0])).with_width(1.5);
        // Back to the left, and around.
        let turn = canvas::Path::new(|p| {
            p.move_to(Point::new(2.0, 5.0));
            p.line_to(Point::new(8.5, 5.0));
            p.bezier_curve_to(Point::new(13.2, 5.0), Point::new(13.2, 12.0), Point::new(8.5, 12.0));
            p.line_to(Point::new(4.5, 12.0));
        });
        let head = canvas::Path::new(|p| {
            p.move_to(Point::new(5.0, 1.8));
            p.line_to(Point::new(1.8, 5.0));
            p.line_to(Point::new(5.0, 8.2));
        });
        frame.stroke(&turn, stroke);
        frame.stroke(&head, stroke);
        vec![frame.into_geometry()]
    }
}

/// Goes back to what was saved, or to the usual.
pub fn undo<'a>(press: Message) -> Element<'a, Message> {
    button_in(canvas(Undo).width(14).height(14), style::ink(), Kind::Plain).padding([6, 8]).on_press(press).into()
}

pub fn field<'a>(value: &str, hint: &str, width: f32, change: impl Fn(String) -> Message + 'a) -> iced::widget::TextInput<'a, Message> {
    let look = |_: &Theme, status| {
        let (line, color) = match status {
            text_input::Status::Focused { .. } => (0.9, style::accent()),
            text_input::Status::Hovered => (0.3, style::ink()),
            _ => (0.15, style::ink()),
        };
        text_input::Style {
            background: Background::Color(style::ink().scale_alpha(0.05)),
            border: Border { color: color.scale_alpha(line), width: 1.0, radius: 7.0.into() },
            icon: style::quiet(),
            placeholder: style::quiet().scale_alpha(0.8),
            value: style::ink(),
            selection: style::accent().scale_alpha(0.4),
        }
    };
    text_input(hint, value).on_input(change).size(13).padding([5, 10]).width(width).style(look)
}
