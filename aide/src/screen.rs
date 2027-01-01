//! The window's contents: backgrounds, frames, and widgets at given places. It also decides who
//! gets each key: only the part of the window that has the focus.

use crate::glow::{self, Ring, Rings};
use crate::places::Places;
use crate::ui;
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::renderer::Quad;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::keyboard::{
    self, Modifiers,
    key::{Code, Physical},
};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, mouse, overlay, renderer};
use iced_tiny_skia::lens;
use iced::{Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Agent,
    /// The changes of an agent, over its terminal.
    Review,
    Prompt,
    Timeline,
    Graphs,
    Picker,
    Settings,
    /// Where a workspace asks for its project.
    Start,
    /// The settings, waiting for a key to be pressed.
    Capture,
    /// The reference images, who gets one, and another question about them.
    Images,
    Sending,
    Asking,
}

impl Spot {
    /// On the page that lies over the agents.
    fn on_page(self) -> bool {
        matches!(self, Self::Graphs | Self::Picker | Self::Settings | Self::Start | Self::Capture | Self::Images | Self::Sending | Self::Asking)
    }
}

/// Children before the agents, as `Places::fixed` has them.
const FIRST: usize = 6;

pub struct Screen<'a, M> {
    pub places: Places,
    pub dpi: f32,
    pub spot: Spot,
    pub focus: usize,
    /// From the back to the front.
    pub backdrops: [Vec<(Rectangle, Handle)>; 3],
    pub frames: Vec<Frame>,
    pub rings: Vec<Ring>,
    /// 0 or 1.
    pub workspace: usize,
    /// Those of `Places::fixed`, then the corners.
    pub children: Vec<Element<'a, M>>,
    /// Keys the app takes before anyone else sees them.
    pub on_key: fn(Spot, &Physical, Modifiers) -> Option<M>,
    /// The overlay with the keys, while it is open.
    pub overlay: Option<Handle>,
    pub on_close: fn() -> M,
    /// The mouse went down on the prompt or the timeline.
    pub on_press: fn(Spot) -> M,
}

/// A line around something, with what fills it.
pub struct Frame {
    pub place: Rectangle,
    pub line: Color,
    pub thick: f32,
    pub round: f32,
    pub fill: Color,
}

/// The real pixels `r` covers: left, top, width and height.
pub fn pixels(r: Rectangle, dpi: f32) -> (f32, f32, u32, u32) {
    let edge = |v: f32| (v * dpi).round();
    let (x, y) = (edge(r.x), edge(r.y));
    (x, y, (edge(r.x + r.width) - x) as u32, (edge(r.y + r.height) - y) as u32)
}

impl<M> Screen<'_, M> {
    fn shows(&self, child: usize) -> bool {
        match self.places.fixed().get(child) {
            Some(place) => place.width > 0.0,
            None => self.places.shows(child - FIRST),
        }
    }

    fn has_keys(&self, child: usize) -> bool {
        match self.spot {
            Spot::Agent | Spot::Review => child == FIRST + self.focus,
            Spot::Graphs | Spot::Picker | Spot::Capture | Spot::Images => false,
            Spot::Settings | Spot::Start | Spot::Sending | Spot::Asking => child == FIRST - 1,
            Spot::Prompt => child == 1,
            Spot::Timeline => child == 2,
        }
    }
}

/// Where the pointer is on the picture before the lens bends it.
fn behind_lens(cursor: mouse::Cursor, window: Rectangle) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(lens::at(p, window.size())),
        mouse::Cursor::Levitating(p) => mouse::Cursor::Levitating(lens::at(p, window.size())),
        mouse::Cursor::Unavailable => cursor,
    }
}

impl<M> Widget<M, Theme, Renderer> for Screen<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Rings>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Rings::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.children);
        let window = Size::new(self.places.bar.width, self.places.timeline.y + self.places.timeline.height);
        tree.state.downcast_mut::<Rings>().aim(&self.rings, window, self.workspace);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, r: &Renderer, limits: &layout::Limits) -> layout::Node {
        let places = self.places.fixed().into_iter().chain(self.places.corners);
        let children = self.children.iter_mut().zip(&mut tree.children).zip(places);
        let nodes = children.map(|((child, tree), place)| {
            let limits = layout::Limits::new(place.size(), place.size());
            child.as_widget_mut().layout(tree, r, &limits).move_to(place.position())
        });
        layout::Node::with_children(limits.max(), nodes.collect())
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, r: &Renderer, op: &mut dyn Operation) {
        op.container(None, layout.bounds());
        op.traverse(&mut |op| {
            let children = self.children.iter_mut().zip(&mut tree.children).zip(layout.children());
            for ((child, tree), layout) in children {
                child.as_widget_mut().operate(tree, layout, r, op);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let cursor = behind_lens(cursor, layout.bounds());
        let moved = match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                Some(Event::Mouse(mouse::Event::CursorMoved { position: lens::at(*position, layout.bounds().size()) }))
            }
            _ => None,
        };
        let event = moved.as_ref().unwrap_or(event);
        let overlay = self.overlay.is_some();
        match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                if tree.state.downcast_mut::<Rings>().step(*now) {
                    shell.request_redraw_at(*now + glow::FRAME);
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { physical_key, modifiers, repeat, .. }) => {
                if overlay && *physical_key == Physical::Code(Code::Escape) && modifiers.is_empty() {
                    // Not for the agent, which would stop working.
                    shell.publish((self.on_close)());
                    shell.capture_event();
                    return;
                }
                if let Some(message) = (self.on_key)(self.spot, physical_key, *modifiers) {
                    // Held down, only these go on.
                    let moves = Physical::Code(Code::ArrowUp) == *physical_key || Physical::Code(Code::ArrowDown) == *physical_key;
                    let pages = Physical::Code(Code::PageUp) == *physical_key || Physical::Code(Code::PageDown) == *physical_key;
                    let on = match self.spot {
                        Spot::Picker | Spot::Start => moves,
                        Spot::Review => moves || pages,
                        Spot::Images => moves || matches!(physical_key, Physical::Code(Code::ArrowLeft | Code::ArrowRight)),
                        _ => false,
                    };
                    if !repeat || on && modifiers.is_empty() {
                        shell.publish(message);
                    }
                    shell.capture_event();
                    return;
                }
                // Typing closes it, but Alt alone is the start of one of its keys.
                if overlay && !is_modifier(physical_key) {
                    shell.publish((self.on_close)());
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if overlay {
                    shell.publish((self.on_close)());
                }
                for (spot, place) in [
                    (Spot::Prompt, self.places.prompt),
                    (Spot::Timeline, self.places.timeline),
                    (Spot::Graphs, self.places.page),
                ] {
                    let there = self.spot == spot || spot == Spot::Graphs && self.spot.on_page();
                    if !there && cursor.is_over(place) {
                        shell.publish((self.on_press)(spot));
                    }
                }
            }
            _ => {}
        }
        // Letting go of a key and changing modifiers is news for everyone.
        let typed = matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed { .. }) | Event::InputMethod(_)
        );
        let allowed: Vec<bool> = (0..self.children.len())
            .map(|i| match event {
                // The mouse cannot reach what is behind a full-screen agent.
                Event::Mouse(_) => self.shows(i),
                _ => !typed || self.has_keys(i),
            })
            .collect();
        let children = self.children.iter_mut().zip(&mut tree.children).zip(layout.children());
        for (((child, tree), layout), _) in children.zip(allowed).filter(|(_, allowed)| *allowed) {
            child.as_widget_mut().update(tree, event, layout, cursor, r, clipboard, shell, viewport);
        }
    }

    /// Menus that open over the page.
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        r: &Renderer,
        viewport: &Rectangle,
        by: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, r, viewport, by)
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        let cursor = behind_lens(cursor, layout.bounds());
        let children = self.children.iter().zip(&tree.children).zip(layout.children()).enumerate();
        children
            .filter(|(i, _)| self.shows(*i))
            .map(|(_, ((c, tree), l))| c.as_widget().mouse_interaction(tree, l, cursor, viewport, r))
            .max()
            .unwrap_or_default()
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
        let cursor = behind_lens(cursor, bounds);
        for level in self.backdrops.iter().filter(|l| !l.is_empty()) {
            // Each level needs its own layer, or the renderer may put it above the next one.
            r.with_layer(bounds, |r| {
                for (place, picture) in level {
                    place_picture(r, picture, *place, self.dpi, bounds);
                }
            });
        }
        r.with_layer(bounds, |r| {
            for f in &self.frames {
                let border = Border { color: f.line, width: f.thick, radius: f.round.into() };
                r.fill_quad(Quad { bounds: f.place, border, ..Quad::default() }, f.fill);
            }
            let children = self.children.iter().zip(&tree.children).zip(layout.children());
            for (i, ((child, tree), layout)) in children.enumerate() {
                if self.shows(i) {
                    child.as_widget().draw(tree, r, theme, style, layout, cursor, viewport);
                }
            }
        });
        r.with_layer(bounds, |r| tree.state.downcast_ref::<Rings>().draw(r, self.dpi, ui::ROUND, bounds));
        if let Some(picture) = &self.overlay {
            r.with_layer(bounds, |r| place_picture(r, picture, bounds, self.dpi, bounds));
        }
    }
}

/// Draws a picture made for exactly the pixels of `place`.
pub fn place_picture(r: &mut Renderer, picture: &Handle, place: Rectangle, dpi: f32, bounds: Rectangle) {
    let (x, y, w, h) = pixels(place, dpi);
    // Just inside the right pixel, because positions get cut down to whole ones.
    let at = Point::new((x + 0.1) / dpi, (y + 0.1) / dpi);
    let size = Size::new(w as f32 / dpi, h as f32 / dpi);
    let image = Image::new(picture.clone()).filter_method(FilterMethod::Nearest);
    r.draw_image(image, Rectangle::new(at, size), bounds);
}

pub fn is_modifier(key: &Physical) -> bool {
    use Code::*;
    let all = [AltLeft, AltRight, ShiftLeft, ShiftRight, ControlLeft, ControlRight, SuperLeft, SuperRight];
    all.iter().any(|m| *key == Physical::Code(*m))
}

impl<'a, M: 'a> From<Screen<'a, M>> for Element<'a, M> {
    fn from(s: Screen<'a, M>) -> Self {
        Element::new(s)
    }
}
