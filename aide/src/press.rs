//! A button that fades from one look to the next. It asks for frames only during a fade.

use iced::advanced::renderer::Quad;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, mouse, renderer};
use iced::{Border, Color, Element, Event, Length, Padding, Rectangle, Renderer, Size, Theme, window};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Rest,
    Hovered,
    Pressed,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub back: Color,
    pub ink: Color,
    pub line: Color,
    pub thick: f32,
    pub round: f32,
}

impl Face {
    fn mix(self, to: Self, part: f32) -> Self {
        let number = |a: f32, b: f32| a + (b - a) * part;
        // By weight, so that a colour that is not there yet does not darken the way.
        let color = |a: Color, b: Color| {
            let alpha = number(a.a, b.a);
            if alpha <= 0.0 {
                return Color { a: 0.0, ..b };
            }
            let one = |x: f32, y: f32| number(x * a.a, y * b.a) / alpha;
            Color { r: one(a.r, b.r), g: one(a.g, b.g), b: one(a.b, b.b), a: alpha }
        };
        Self {
            back: color(self.back, to.back),
            ink: color(self.ink, to.ink),
            line: color(self.line, to.line),
            thick: number(self.thick, to.thick),
            round: number(self.round, to.round),
        }
    }
}

/// Coming is quicker than going, and a press shows at once.
fn length(to: Status) -> Duration {
    Duration::from_millis(match to {
        Status::Pressed => 0,
        Status::Hovered => 90,
        Status::Rest | Status::Disabled => 160,
    })
}

/// Between two frames of a fade. Not every display holds back frames that come too fast.
const FRAME: Duration = Duration::from_millis(8);

#[derive(Default)]
struct State {
    pressed: bool,
    status: Option<Status>,
    fade: Option<Fade>,
}

#[derive(Clone, Copy)]
struct Fade {
    from: Face,
    to: Face,
    shown: Face,
    since: Instant,
    length: Duration,
}

impl Fade {
    fn still(face: Face, now: Instant) -> Self {
        Self { from: face, to: face, shown: face, since: now, length: Duration::ZERO }
    }

    /// Heads for `to`, from what shows now. Says whether it is still on its way.
    fn step(&mut self, to: Face, length: Duration, now: Instant) -> bool {
        if self.to != to {
            *self = Self { from: self.shown, to, shown: self.shown, since: now, length };
        }
        let past = now.saturating_duration_since(self.since);
        if past >= self.length {
            self.shown = self.to;
            return false;
        }
        let left = 1.0 - past.as_secs_f32() / self.length.as_secs_f32();
        self.shown = self.from.mix(self.to, 1.0 - left * left);
        true
    }
}

pub struct Press<'a, M> {
    inside: Element<'a, M>,
    look: Box<dyn Fn(Status) -> Face + 'a>,
    press: Option<M>,
    width: Length,
    height: Length,
    padding: Padding,
}

impl<'a, M> Press<'a, M> {
    pub fn new(inside: impl Into<Element<'a, M>>, look: impl Fn(Status) -> Face + 'a) -> Self {
        let inside = inside.into();
        let size = inside.as_widget().size_hint();
        Self {
            inside,
            look: Box::new(look),
            press: None,
            width: size.width.fluid(),
            height: size.height.fluid(),
            padding: Padding::ZERO,
        }
    }

    pub fn width(self, width: impl Into<Length>) -> Self {
        Self { width: width.into(), ..self }
    }

    pub fn height(self, height: impl Into<Length>) -> Self {
        Self { height: height.into(), ..self }
    }

    pub fn padding(self, padding: impl Into<Padding>) -> Self {
        Self { padding: padding.into(), ..self }
    }

    pub fn on_press(self, message: M) -> Self {
        self.on_press_maybe(Some(message))
    }

    /// Without a message it cannot be pressed.
    pub fn on_press_maybe(self, press: Option<M>) -> Self {
        Self { press, ..self }
    }
}

impl<M: Clone> Widget<M, Theme, Renderer> for Press<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inside)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.inside));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::padded(limits, self.width, self.height, self.padding, |limits| {
            self.inside.as_widget_mut().layout(&mut tree.children[0], r, limits)
        })
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        op.container(None, layout.bounds());
        op.traverse(&mut |op| {
            if let Some(inside) = layout.children().next() {
                let inside = inside.with_virtual_offset(layout.virtual_offset());
                self.inside.as_widget_mut().operate(&mut tree.children[0], inside, r, op);
            }
        });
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
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if over && self.press.is_some() && !shell.is_event_captured() =>
            {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if let Some(message) = self.press.clone().filter(|_| over) {
                    shell.publish(message);
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorLeft) => state.pressed = false,
            _ => {}
        }
        let status = match (&self.press, over, state.pressed) {
            (None, ..) => Status::Disabled,
            (_, true, true) => Status::Pressed,
            (_, true, false) => Status::Hovered,
            _ => Status::Rest,
        };
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.status = Some(status);
            let to = (self.look)(status);
            let fade = state.fade.get_or_insert_with(|| Fade::still(to, *now));
            if fade.step(to, length(status), *now) {
                shell.request_redraw_at(*now + FRAME);
            }
        } else if state.status.is_some_and(|shown| shown != status) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let rest = if self.press.is_some() { Status::Rest } else { Status::Disabled };
        let face = tree.state.downcast_ref::<State>().fade.map_or_else(|| (self.look)(rest), |f| f.shown);
        if face.back.a > 0.0 || face.line.a > 0.0 && face.thick > 0.0 {
            let border = Border { color: face.line, width: face.thick, radius: face.round.into() };
            r.fill_quad(Quad { bounds, border, ..Quad::default() }, face.back);
        }
        if let Some(inside) = layout.children().next() {
            let inside = inside.with_virtual_offset(layout.virtual_offset());
            let style = renderer::Style { text_color: face.ink, ..*style };
            self.inside.as_widget().draw(&tree.children[0], r, theme, &style, inside, cursor, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        match self.press.is_some() && cursor.is_over(layout.bounds()) {
            true => mouse::Interaction::Pointer,
            false => mouse::Interaction::default(),
        }
    }
}

impl<'a, M: Clone + 'a> From<Press<'a, M>> for Element<'a, M> {
    fn from(p: Press<'a, M>) -> Self {
        Element::new(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(alpha: f32) -> Face {
        let back = Color { a: alpha, ..Color::WHITE };
        Face { back, ink: Color::WHITE, line: Color::TRANSPARENT, thick: 1.0, round: 7.0 }
    }

    #[test]
    fn fades_and_then_rests() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let long = Duration::from_millis(100);
        let mut fade = Fade::still(face(0.0), start);
        assert!(!fade.step(face(0.0), long, at(5)));
        assert!(fade.step(face(1.0), long, at(10)));
        assert!(fade.step(face(1.0), long, at(60)));
        let half = fade.shown.back.a;
        assert!(half > 0.5 && half < 1.0 && fade.shown.back.r == 1.0);
        // Turning back starts from what shows, without a jump.
        assert!(fade.step(face(0.0), long, at(60)));
        assert!((fade.shown.back.a - half).abs() < 0.001);
        assert!(!fade.step(face(0.0), long, at(160)));
        assert_eq!(fade.shown, face(0.0));
        assert!(!fade.step(face(0.3), length(Status::Pressed), at(200)));
        assert_eq!(fade.shown, face(0.3));
    }
}
