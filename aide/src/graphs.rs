//! The page with nine graphs: puts what `charts` painted on the window, and the list to choose from.

use crate::charts::{self, Side, Words};
use crate::screen::place_picture;
use crate::style;
use iced::advanced::image::Handle;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, Ellipsize, LineHeight, Renderer as _, Shaping, Text, Wrapping};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Renderer as _, renderer};
use iced::alignment::Vertical;
use iced::widget::{Id, button, column, container, row, scrollable, space, text};
use iced::{Border, Element, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, font, mouse};
use std::cell::Cell;
use std::sync::Arc;

pub struct Sheet {
    pub page: Arc<charts::Page>,
    pub scene: Option<Handle>,
    pub dpi: f32,
    pub version: u32,
}

impl<M> Widget<M, Theme, Renderer> for Sheet {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _: &Tree,
        r: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // Everything on it changes at once, so it is repainted as one area: see the first quirk in
        // ARCHITECTURE section 7.
        let grow = 0.001 * (1 + self.version % 64) as f32;
        let layer = Rectangle { height: bounds.height + grow, ..bounds };
        r.with_layer(layer, |r| {
            let place = Rectangle::new(bounds.position(), self.page.wanted.size);
            if let Some(scene) = &self.scene {
                place_picture(r, scene, place, self.dpi, bounds);
            }
            place_picture(r, &self.page.picture, place, self.dpi, bounds);
            self.page.words.iter().for_each(|w| write(r, w, bounds));
        });
    }
}

fn write(r: &mut Renderer, w: &Words, bounds: Rectangle) {
    let words = Text {
        content: w.words.clone(),
        bounds: Size::new(bounds.width, bounds.height),
        size: Pixels(w.size),
        line_height: LineHeight::default(),
        font: Font { weight: if w.bold { font::Weight::Bold } else { font::Weight::Normal }, ..Font::DEFAULT },
        align_x: match w.side {
            Side::Left => Alignment::Left,
            Side::Middle => Alignment::Center,
            Side::Right => Alignment::Right,
        },
        align_y: Vertical::Center,
        shaping: Shaping::Advanced,
        wrapping: Wrapping::None,
        ellipsize: Ellipsize::None,
    };
    r.fill_text(words, Point::new(bounds.x + w.x, bounds.y + w.y), style::color(w.color), bounds);
}

impl<'a, M: 'a> From<Sheet> for Element<'a, M> {
    fn from(sheet: Sheet) -> Self {
        Element::new(sheet)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    pub place: usize,
    pub at: usize,
    /// How far down the list is, so that it only moves when it has to.
    pub scrolled: Cell<f32>,
}

pub const LIST: &str = "graphs";
const ROW: f32 = 28.0;
const WIDTH: f32 = 300.0;
const EDGE: f32 = 6.0;

/// Where the list goes: over its graph, and within the page.
fn list_place(page: Size, place: usize, rows: usize) -> Rectangle {
    let card = charts::place(page, place);
    let most = (page.height - 12.0).max(ROW);
    let size = Size::new(WIDTH.min(page.width), (rows as f32 * ROW + 2.0 * EDGE).min(most).min(430.0));
    let x = (card.center_x() - size.width / 2.0).clamp(0.0, (page.width - size.width).max(0.0));
    let y = (card.y + 28.0).min(page.height - size.height - 6.0).max(0.0);
    Rectangle::new(Point::new(x, y), size)
}

impl Picker {
    pub fn new(place: usize, at: usize) -> Self {
        Self { place, at, scrolled: Cell::new(0.0) }
    }

    /// How far the list must be scrolled for the chosen row to show.
    pub fn scroll(&self, page: Size, rows: usize) -> f32 {
        let height = list_place(page, self.place, rows).height - 2.0 * EDGE;
        let top = self.at as f32 * ROW;
        let to = self.scrolled.get().max(top + ROW - height).min(top);
        self.scrolled.set(to);
        to
    }

    /// `titles` are all graphs, `now` the one in this place and `usual` its default.
    pub fn view<'a, M: Clone + 'a>(
        &self,
        page: Size,
        titles: impl ExactSizeIterator<Item = &'a str>,
        now: Option<usize>,
        usual: Option<usize>,
        choose: fn(usize) -> M,
    ) -> Element<'a, M> {
        let place = list_place(page, self.place, titles.len());
        let at = self.at;
        let rows = titles.enumerate().map(|(i, title)| {
            let mut line = row![text(title).size(13).wrapping(text::Wrapping::None)].spacing(8);
            if usual == Some(i) {
                line = line.push(text("(default)").size(13).color(style::quiet()));
            }
            let showing = now == Some(i);
            button::Button::new(line)
                .width(Length::Fill)
                .height(ROW)
                .padding([5, 10])
                .on_press(choose(i))
                .style(move |_: &Theme, status| {
                    let tint = match status {
                        _ if i == at => 0.28,
                        button::Status::Hovered | button::Status::Pressed => 0.16,
                        _ => 0.0,
                    };
                    button::Style {
                        background: Some(style::accent().scale_alpha(tint).into()),
                        text_color: if showing { style::accent() } else { style::ink() },
                        border_radius: 5.0.into(),
                        border: Border { radius: 5.0.into(), ..Border::default() },
                        ..button::Style::default()
                    }
                })
                .into()
        });
        let list = scrollable(column(rows).padding(iced::Padding { right: 10.0, ..iced::Padding::ZERO }))
            .id(Id::new(LIST))
            .width(Length::Fill)
            .height(Length::Fill);
        let list = container(list).padding(EDGE).width(place.width).height(place.height).style(|_: &Theme| {
            let now = style::now();
            container::Style {
                background: Some(style::color(style::mix(now.ground, now.ink, 0.07)).into()),
                border: Border { color: style::accent().scale_alpha(0.8), width: 1.0, radius: 8.0.into() },
                ..Default::default()
            }
        });
        column![space().height(place.y), row![space().width(place.x), iced::widget::opaque(list)]].into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_stays_on_the_page_and_shows_the_chosen_row() {
        for size in [Size::new(1500.0, 640.0), Size::new(500.0, 200.0), Size::new(100.0, 20.0)] {
            for place in 0..9 {
                let r = list_place(size, place, 15);
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.width <= size.width.max(r.width), "{size:?} {r:?}");
                let mut p = Picker::new(place, 0);
                assert_eq!(p.scroll(size, 15), 0.0);
                p.at = 14;
                let shown = r.height - 2.0 * EDGE;
                assert!(p.scroll(size, 15) >= (15.0 * ROW - shown).min(14.0 * ROW) - 0.1);
            }
        }
    }
}
