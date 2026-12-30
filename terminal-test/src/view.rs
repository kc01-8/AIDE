//! The terminal as an Iced widget: draws the screen and turns keys and the mouse into input.

use crate::colors;
use crate::keys;
use crate::measure::Stats;
use crate::paint::{Look, Painter, Piece};
use crate::session::{Grid, Session};
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line, Point as Spot, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color as Ansi, CursorShape, NamedColor};
use iced::advanced::clipboard::Kind;
use iced::advanced::image::{FilterMethod, Handle, Image, Renderer as _};
use iced::advanced::input_method::{self, InputMethod};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Renderer as _, Shell, layout, mouse, renderer};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

pub struct Terminal<'a> {
    pub session: &'a Session,
    pub stats: &'a RefCell<Stats>,
    pub font: Option<String>,
    /// In points.
    pub size: f32,
    pub dpi: f32,
}

struct State {
    painter: RefCell<Painter>,
    made_for: (f32, f32),
    mods: Modifiers,
    focused: bool,
    selecting: bool,
    /// The button held down, when the program itself is handling the mouse.
    reporting: Option<u8>,
    last_report: (usize, usize),
    last_click: Option<(Instant, Spot, u8)>,
    wheel: f32,
    composing: Option<input_method::Preedit>,
    shown: RefCell<Vec<Handle>>,
    picture: Cell<u8>,
    cursor: Cell<(usize, usize)>,
}

impl Terminal<'_> {
    fn painter(&self) -> Painter {
        Painter::new(self.font.clone(), self.size * self.dpi)
    }

    /// The size of a cell in points.
    fn cell(&self, s: &State) -> (f32, f32) {
        let (w, h) = s.painter.borrow().cell;
        (w as f32 / self.dpi, h as f32 / self.dpi)
    }

    fn fit(&self, s: &State, bounds: Rectangle) {
        let cell = s.painter.borrow().cell;
        let count = |space: f32, cell: usize| ((space * self.dpi) as usize / cell).max(2);
        let size = Grid {
            columns: count(bounds.width, cell.0),
            lines: count(bounds.height, cell.1),
            cell: (cell.0 as u16, cell.1 as u16),
        };
        if let Err(e) = self.session.resize(size) {
            crate::fail(&format!("could not start the program: {e}"));
        }
    }

    /// Column and line on the screen, and which half of the cell.
    fn locate(&self, s: &State, bounds: Rectangle, p: Point) -> ((usize, usize), Side) {
        let (w, h) = self.cell(s);
        let size = self.session.size();
        let x = ((p.x - bounds.x) / w).max(0.0);
        let y = ((p.y - bounds.y) / h).max(0.0);
        let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
        ((((x as usize).min(size.columns - 1)), (y as usize).min(size.lines - 1)), side)
    }

    fn mode(&self) -> TermMode {
        *self.session.term.lock().mode()
    }

    /// Sends what the user typed, and returns the view to the present.
    fn send(&self, bytes: Vec<u8>) {
        let mut term = self.session.term.lock();
        term.selection = None;
        term.scroll_display(Scroll::Bottom);
        drop(term);
        self.session.send(bytes);
    }

    fn paste(&self, text: Option<String>) {
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.send(keys::paste(&text, self.mode()));
        }
    }

    fn read_screen(&self, focused: bool) -> (Vec<Vec<Look>>, (usize, usize)) {
        self.session.drawing();
        let term = self.session.term.lock();
        let content = term.renderable_content();
        let size = self.session.size();
        let mut rows = vec![Vec::with_capacity(size.columns); size.lines];
        let offset = content.display_offset as i32;
        let cursor = content.cursor;
        let place = (cursor.point.column.0, (cursor.point.line.0 + offset).max(0) as usize);
        for cell in content.display_iter {
            let Some(row) = rows.get_mut((cell.point.line.0 + offset) as usize) else { continue };
            let flags = cell.flags;
            // Bold text in a basic colour uses the bright version, as most terminals do.
            let fg = match cell.fg {
                Ansi::Named(n) if flags.contains(Flags::BOLD) => Ansi::Named(n.to_bright()),
                other => other,
            };
            let mut fg = colors::resolve(fg, content.colors);
            if flags.contains(Flags::DIM) {
                fg = colors::dim(fg);
            }
            let mut bg = (cell.bg != Ansi::Named(NamedColor::Background))
                .then(|| colors::resolve(cell.bg, content.colors));
            if flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(colors::BACKGROUND), Some(fg));
            }
            if content.selection.is_some_and(|s| s.contains(cell.point)) {
                bg = Some(colors::SELECTION);
            }
            let mut look = Look {
                c: match cell.c {
                    _ if flags.contains(Flags::HIDDEN) => ' ',
                    c if c.is_control() => ' ',
                    // Claude Code's bullet. Most systems only have it as a colour emoji.
                    '⏺' => '●',
                    c => c,
                },
                fg,
                bg,
                under: flags.intersects(Flags::ALL_UNDERLINES).then(|| {
                    cell.underline_color().map_or(fg, |c| colors::resolve(c, content.colors))
                }),
                flags,
                cursor: None,
                marks: cell.zerowidth().unwrap_or_default().to_vec(),
            };
            if cell.point == cursor.point && cursor.shape != CursorShape::Hidden {
                look.cursor = Some(if focused { cursor.shape } else { CursorShape::HollowBlock });
                if look.cursor == Some(CursorShape::Block) {
                    (look.fg, look.bg) =
                        (look.bg.unwrap_or(colors::BACKGROUND), Some(colors::FOREGROUND));
                }
            }
            row.push(look);
        }
        (rows, place)
    }

    fn key(
        &self,
        s: &mut State,
        key: &Key,
        text: Option<&str>,
        clipboard: &mut dyn Clipboard,
    ) -> bool {
        let mods = s.mods;
        if mods == Modifiers::CTRL | Modifiers::SHIFT {
            match key.as_ref() {
                Key::Character("c" | "C") => {
                    if let Some(text) = self.session.term.lock().selection_to_string() {
                        clipboard.write(Kind::Standard, text);
                    }
                    return true;
                }
                Key::Character("v" | "V") => {
                    self.paste(clipboard.read(Kind::Standard));
                    return true;
                }
                _ => {}
            }
        }
        if mods == Modifiers::SHIFT {
            let scroll = match key.as_ref() {
                Key::Named(Named::PageUp) => Some(Scroll::PageUp),
                Key::Named(Named::PageDown) => Some(Scroll::PageDown),
                Key::Named(Named::Insert) => {
                    self.paste(clipboard.read(Kind::Primary));
                    return true;
                }
                _ => None,
            };
            let mut term = self.session.term.lock();
            if let Some(scroll) = scroll
                && !term.mode().contains(TermMode::ALT_SCREEN)
            {
                term.scroll_display(scroll);
                return true;
            }
        }
        let Some(bytes) = keys::encode(key, text, mods, self.mode()) else { return false };
        self.send(bytes);
        true
    }

    fn wheel(&self, s: &mut State, at: (usize, usize), lines: f32) {
        s.wheel += lines;
        let whole = s.wheel.trunc();
        s.wheel -= whole;
        if whole == 0.0 {
            return;
        }
        let (up, count) = (whole > 0.0, whole.abs() as usize);
        let mode = self.mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !s.mods.shift() {
            let report = keys::mouse(if up { 64 } else { 65 }, true, at, s.mods, mode);
            self.session.send(report.repeat(count));
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let key = Key::Named(if up { Named::ArrowUp } else { Named::ArrowDown });
            if let Some(bytes) = keys::encode(&key, None, Modifiers::empty(), mode) {
                self.session.send(bytes.repeat(count));
            }
        } else {
            self.session.term.lock().scroll_display(Scroll::Delta(whole as i32));
        }
    }
}

impl<M> Widget<M, Theme, Renderer> for Terminal<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            painter: RefCell::new(self.painter()),
            made_for: (self.size, self.dpi),
            mods: Modifiers::empty(),
            focused: true,
            selecting: false,
            reporting: None,
            last_report: (0, 0),
            last_click: None,
            wheel: 0.0,
            composing: None,
            shown: RefCell::default(),
            picture: Cell::new(0),
            cursor: Cell::new((0, 0)),
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if s.made_for != (self.size, self.dpi) {
            s.painter = RefCell::new(self.painter());
            s.made_for = (self.size, self.dpi);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let node = layout::atomic(limits, Length::Fill, Length::Fill);
        self.fit(tree.state.downcast_ref::<State>(), node.bounds());
        node
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let s = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                if s.focused {
                    let (w, h) = self.cell(s);
                    let (column, line) = s.cursor.get();
                    let at = Point::new(bounds.x + column as f32 * w, bounds.y + line as f32 * h);
                    shell.request_input_method(&InputMethod::Enabled {
                        cursor: Rectangle::new(at, Size::new(w, h)),
                        purpose: input_method::Purpose::Terminal,
                        preedit: s.composing.as_ref().map(input_method::Preedit::as_ref),
                    });
                }
            }
            Event::Window(e @ (window::Event::Focused | window::Event::Unfocused)) => {
                s.focused = matches!(e, window::Event::Focused);
                if self.mode().contains(TermMode::FOCUS_IN_OUT) {
                    self.session.send(if s.focused { &b"\x1b[I"[..] } else { b"\x1b[O" });
                }
                shell.request_redraw();
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => s.mods = *mods,
            Event::Keyboard(keyboard::Event::KeyPressed { key, text, modifiers, .. }) => {
                s.mods = *modifiers;
                if self.key(s, key, text.as_deref(), clipboard) {
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::InputMethod(event) => {
                match event {
                    input_method::Event::Commit(text) => self.send(text.clone().into_bytes()),
                    input_method::Event::Preedit(text, selection) => {
                        s.composing = (!text.is_empty()).then(|| input_method::Preedit {
                            content: text.clone(),
                            selection: selection.clone(),
                            text_size: Some(self.size.into()),
                        });
                    }
                    _ => s.composing = None,
                }
                shell.request_redraw();
            }
            Event::Mouse(event) => self.mouse(s, event, bounds, cursor, clipboard, shell),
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
        let bounds = layout.bounds();
        self.stats.borrow_mut().frame();

        let (rows, place) = self.read_screen(s.focused);
        s.cursor.set(place);
        let mut painter = s.painter.borrow_mut();
        painter.next_frame();
        let pieces: Vec<Piece> = rows.iter().map(|row| painter.row(row)).collect();

        let mut shown = s.shown.borrow_mut();
        let now: Vec<Handle> = pieces.iter().map(|p| p.handle.clone()).collect();
        let changed = now.iter().zip(shown.iter()).filter(|(a, b)| a != b).count()
            + now.len().abs_diff(shown.len());
        *shown = now;
        // One changed row is repainted on its own. For more, repaint once as a whole: see the
        // first quirk in ARCHITECTURE section 7.
        if changed > 3 {
            s.picture.set(s.picture.get().wrapping_add(1));
        }
        if changed > 0 {
            self.stats.borrow_mut().changed();
        }

        let grow = 0.001 * (1 + s.picture.get() % 64) as f32;
        let layer = Rectangle { height: bounds.height + grow, ..bounds };
        r.with_layer(layer, |r| {
            for (line, p) in pieces.into_iter().enumerate() {
                // Aim just inside the right pixel, because positions get cut down to whole ones.
                let snap = |origin: f32, offset: usize| {
                    ((origin * self.dpi).round() + offset as f32 + 0.1) / self.dpi
                };
                let at = Point::new(
                    snap(bounds.x, p.x),
                    snap(bounds.y, line * painter.cell.1 + p.y),
                );
                let size = Size::new(p.w as f32 / self.dpi, p.h as f32 / self.dpi);
                let image = Image::new(p.handle).filter_method(FilterMethod::Nearest);
                r.draw_image(image, Rectangle::new(at, size), bounds);
            }
        });
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}

impl Terminal<'_> {
    fn mouse<M>(
        &self,
        s: &mut State,
        event: &mouse::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        let Some(position) = cursor.position() else { return };
        let (at, side) = self.locate(s, bounds, position);
        let mode = self.mode();
        // Holding Shift selects text even in programs that use the mouse themselves.
        let theirs = mode.intersects(TermMode::MOUSE_MODE) && !s.mods.shift();
        let spot = |offset: usize| Spot::new(Line(at.1 as i32 - offset as i32), Column(at.0));
        let number = |button: &mouse::Button| match button {
            mouse::Button::Left => Some(0),
            mouse::Button::Middle => Some(1),
            mouse::Button::Right => Some(2),
            _ => None,
        };
        match event {
            mouse::Event::ButtonPressed(button) if cursor.is_over(bounds) => {
                shell.capture_event();
                if theirs {
                    if let Some(n) = number(button) {
                        self.session.send(keys::mouse(n, true, at, s.mods, mode));
                        (s.reporting, s.last_report) = (Some(n), at);
                    }
                    return;
                }
                match button {
                    mouse::Button::Left => {
                        let mut term = self.session.term.lock();
                        let spot = spot(term.grid().display_offset());
                        let clicks = match s.last_click {
                            Some((when, before, n))
                                if before == spot && when.elapsed() < Duration::from_millis(400) =>
                            {
                                n % 3 + 1
                            }
                            _ => 1,
                        };
                        s.last_click = Some((Instant::now(), spot, clicks));
                        let kind = match clicks {
                            1 => SelectionType::Simple,
                            2 => SelectionType::Semantic,
                            _ => SelectionType::Lines,
                        };
                        term.selection = Some(Selection::new(kind, spot, side));
                        s.selecting = true;
                        shell.request_redraw();
                    }
                    mouse::Button::Middle => self.paste(clipboard.read(Kind::Primary)),
                    _ => {}
                }
            }
            mouse::Event::CursorMoved { .. } => {
                if s.selecting {
                    let mut term = self.session.term.lock();
                    // Pulling past the top or bottom scrolls.
                    if position.y < bounds.y {
                        term.scroll_display(Scroll::Delta(1));
                    } else if position.y > bounds.y + bounds.height {
                        term.scroll_display(Scroll::Delta(-1));
                    }
                    let spot = spot(term.grid().display_offset());
                    if let Some(selection) = &mut term.selection {
                        selection.update(spot, side);
                    }
                    shell.request_redraw();
                } else if theirs && at != s.last_report {
                    s.last_report = at;
                    let wanted = match s.reporting {
                        Some(_) => TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION,
                        None => TermMode::MOUSE_MOTION,
                    };
                    if mode.intersects(wanted) {
                        let n = s.reporting.unwrap_or(3) + 32;
                        self.session.send(keys::mouse(n, true, at, s.mods, mode));
                    }
                }
            }
            mouse::Event::ButtonReleased(button) => {
                if let Some(n) = s.reporting.take_if(|n| Some(*n) == number(button)) {
                    self.session.send(keys::mouse(n, false, at, s.mods, mode));
                }
                if *button == mouse::Button::Left && std::mem::take(&mut s.selecting) {
                    let text = self.session.term.lock().selection_to_string();
                    if let Some(text) = text.filter(|t| !t.is_empty()) {
                        clipboard.write(Kind::Primary, text);
                    }
                }
            }
            mouse::Event::WheelScrolled { delta } if cursor.is_over(bounds) => {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => y * 3.0,
                    mouse::ScrollDelta::Pixels { y, .. } => y / self.cell(s).1,
                };
                self.wheel(s, at, lines);
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {}
        }
    }
}

impl<'a, M: 'a> From<Terminal<'a>> for Element<'a, M> {
    fn from(t: Terminal<'a>) -> Self {
        Element::new(t)
    }
}
