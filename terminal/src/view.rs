//! The terminal as an Iced widget: draws the screen and turns keys and the mouse into input.

use crate::colors;
use crate::keys;
use crate::editor;
use crate::links::{self, Link, Target};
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
use iced::keyboard::{
    self, Key, Modifiers,
    key::{Named, Physical},
};
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, window};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Terminal<'a, M> {
    pub session: &'a Session,
    /// With several terminals, only one may measure, or each frame counts more than once.
    pub stats: Option<&'a RefCell<Stats>>,
    pub font: Option<String>,
    /// In points.
    pub size: f32,
    pub dpi: f32,
    /// Leaves out Claude Code's logo and the empty row above its mode line, which no setting
    /// switches off, and keeps the last row at the bottom.
    pub plain: bool,
    /// Whether this is the terminal that takes the keys.
    pub active: bool,
    /// Sent when the mouse is pressed on it.
    pub on_press: Option<M>,
    /// Keys the app keeps for itself.
    pub reserved: fn(&Physical, Modifiers) -> bool,
    /// Where paths on the screen start from, and what to send when one is clicked with Ctrl.
    pub files: Option<(PathBuf, fn(PathBuf, Option<u32>) -> M)>,
}

struct State {
    painter: RefCell<Painter>,
    made_for: (f32, f32, Option<String>),
    mods: Modifiers,
    /// Whether the window has the focus.
    focused: bool,
    /// What the program was last told about having it.
    told: bool,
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
    /// The row that `close_gap` moved to the top.
    gap: Cell<Option<usize>>,
    /// The link under the mouse, while Ctrl is held.
    link: Option<Link>,
}

/// Blanks the rows with Claude Code's drawing and version, wherever they have been scrolled to.
fn hide_logo(rows: &mut [Vec<Look>]) {
    let drawn = |row: &[Look]| {
        let first = row.iter().find(|l| l.c != ' ');
        first.is_some_and(|l| ('\u{2580}'..='\u{259f}').contains(&l.c))
    };
    let named = |row: &[Look]| row.iter().map(|l| l.c).collect::<String>().contains("Claude Code v");
    let Some(top) = rows.iter().position(|row| drawn(row) && named(row)) else { return };
    for row in rows[top..].iter_mut().take(3) {
        if !drawn(row) {
            break;
        }
        for look in row {
            (look.c, look.bg) = (' ', None);
            look.marks.clear();
        }
    }
}

/// Claude Code keeps a row for a status line between its typing area and its mode line, even when
/// that is empty. Moves it to the top of the screen, and returns where it was.
fn close_gap(rows: &mut [Vec<Look>]) -> Option<usize> {
    let rule = |row: &[Look]| row.len() > 10 && row.iter().take(10).all(|l| l.c == '─');
    let empty = |row: &[Look]| row.iter().all(|l| l.c == ' ' && l.cursor.is_none());
    let below = rows.iter().rposition(|row| rule(row))?;
    let above = rows[..below].iter().rposition(|row| rule(row))?;
    let gap = below + 1;
    let there = below > above + 1 && empty(rows.get(gap)?) && !empty(rows.get(gap + 1)?);
    there.then(|| {
        rows[..=gap].rotate_right(1);
        rows[0].iter_mut().for_each(|look| look.bg = None);
        gap
    })
}

impl<M: Clone> Terminal<'_, M> {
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
        self.session.resize(size);
    }

    /// Where the first row starts. What is left of a row goes above it.
    fn top(&self, s: &State, bounds: Rectangle) -> f32 {
        let used = self.session.size().lines as f32 * self.cell(s).1;
        if self.plain { bounds.y + (bounds.height - used).max(0.0) } else { bounds.y }
    }

    /// Column and line on the screen, and which half of the cell.
    fn locate(&self, s: &State, bounds: Rectangle, p: Point) -> ((usize, usize), Side) {
        let (w, h) = self.cell(s);
        let size = self.session.size();
        let x = ((p.x - bounds.x) / w).max(0.0);
        let y = ((p.y - self.top(s, bounds)) / h).max(0.0) as usize;
        let y = match s.gap.get() {
            Some(gap) if y <= gap => y.saturating_sub(1),
            _ => y,
        };
        let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
        ((((x as usize).min(size.columns - 1)), y.min(size.lines - 1)), side)
    }

    /// Looks whether the mouse is on a link that a click would open.
    fn find_link(&self, s: &mut State, bounds: Rectangle, cursor: mouse::Cursor) -> bool {
        let over = cursor.position_over(bounds).filter(|_| s.mods.control() && s.focused);
        let link = over.and_then(|p| {
            let (at, _) = self.locate(s, bounds, p);
            let term = self.session.term.lock();
            links::at(&term, Spot::new(Line(at.1 as i32 - term.grid().display_offset() as i32), Column(at.0)), self.files.as_ref().map(|f| f.0.as_path()))
        });
        let changed = s.link != link;
        s.link = link;
        changed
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
        self.session.type_in(bytes);
    }

    fn paste(&self, text: Option<String>) {
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.send(keys::paste(&text, self.mode()));
        }
    }

    fn read_screen(&self, s: &State, focused: bool) -> Vec<Vec<Look>> {
        self.session.drawing();
        let palette = colors::now();
        let term = self.session.term.lock();
        let content = term.renderable_content();
        let size = self.session.size();
        let mut rows = vec![Vec::with_capacity(size.columns); size.lines];
        let offset = content.display_offset as i32;
        let cursor = content.cursor;
        let mut place = (cursor.point.column.0, (cursor.point.line.0 + offset).max(0) as usize);
        for cell in content.display_iter {
            let Some(row) = rows.get_mut((cell.point.line.0 + offset) as usize) else { continue };
            let flags = cell.flags;
            // Bold text in a basic colour uses the bright version, as most terminals do.
            let fg = match cell.fg {
                Ansi::Named(n) if flags.contains(Flags::BOLD) => Ansi::Named(n.to_bright()),
                other => other,
            };
            let mut fg = palette.resolve(fg, content.colors);
            if flags.contains(Flags::DIM) {
                fg = palette.dim(fg);
            }
            let mut bg = (cell.bg != Ansi::Named(NamedColor::Background))
                .then(|| palette.resolve(cell.bg, content.colors));
            if flags.contains(Flags::INVERSE) {
                (fg, bg) = (bg.unwrap_or(palette.background), Some(fg));
            }
            if content.selection.is_some_and(|s| s.contains(cell.point)) {
                bg = Some(palette.selection);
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
                    cell.underline_color().map_or(fg, |c| palette.resolve(c, content.colors))
                }),
                flags,
                cursor: None,
                marks: cell.zerowidth().unwrap_or_default().to_vec(),
            };
            if s.link.as_ref().is_some_and(|l| l.contains(cell.point)) {
                look.under = Some(fg);
                look.flags |= Flags::UNDERLINE;
            }
            if cell.point == cursor.point && cursor.shape != CursorShape::Hidden {
                look.cursor = Some(if focused { cursor.shape } else { CursorShape::HollowBlock });
                if look.cursor == Some(CursorShape::Block) {
                    (look.fg, look.bg) =
                        (look.bg.unwrap_or(palette.background), Some(palette.foreground));
                }
            }
            row.push(look);
        }
        if self.plain {
            hide_logo(&mut rows);
            s.gap.set(close_gap(&mut rows));
            if s.gap.get().is_some_and(|gap| place.1 < gap) {
                place.1 += 1;
            }
        }
        s.cursor.set(place);
        rows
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

impl<M: Clone> Widget<M, Theme, Renderer> for Terminal<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            painter: RefCell::new(self.painter()),
            made_for: (self.size, self.dpi, self.font.clone()),
            mods: Modifiers::empty(),
            focused: true,
            told: true,
            selecting: false,
            reporting: None,
            last_report: (0, 0),
            last_click: None,
            wheel: 0.0,
            composing: None,
            shown: RefCell::default(),
            picture: Cell::new(0),
            cursor: Cell::new((0, 0)),
            gap: Cell::new(None),
            link: None,
        })
    }

    fn diff(&mut self, tree: &mut Tree) {
        let s = tree.state.downcast_mut::<State>();
        if (s.made_for.0, s.made_for.1, &s.made_for.2) != (self.size, self.dpi, &self.font) {
            s.painter = RefCell::new(self.painter());
            s.made_for = (self.size, self.dpi, self.font.clone());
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
        if let Event::Window(e @ (window::Event::Focused | window::Event::Unfocused)) = event {
            s.focused = matches!(e, window::Event::Focused);
        }
        let focused = s.focused && self.active;
        if s.told != focused {
            s.told = focused;
            if self.mode().contains(TermMode::FOCUS_IN_OUT) {
                self.session.send(if focused { &b"\x1b[I"[..] } else { b"\x1b[O" });
            }
            shell.request_redraw();
        }
        // What is under the mouse also changes when the program writes.
        let look = match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => {
                s.mods = *mods;
                true
            }
            Event::Mouse(_) => s.mods.control() || s.link.is_some(),
            Event::Window(window::Event::RedrawRequested(_) | window::Event::Unfocused) => s.link.is_some(),
            _ => false,
        };
        if look && self.find_link(s, bounds, cursor) {
            shell.request_redraw();
        }
        match event {
            Event::Window(window::Event::RedrawRequested(_)) => {
                if focused {
                    let (w, h) = self.cell(s);
                    let (column, line) = s.cursor.get();
                    let at = Point::new(bounds.x + column as f32 * w, self.top(s, bounds) + line as f32 * h);
                    shell.request_input_method(&InputMethod::Enabled {
                        cursor: Rectangle::new(at, Size::new(w, h)),
                        purpose: input_method::Purpose::Terminal,
                        preedit: s.composing.as_ref().map(input_method::Preedit::as_ref),
                    });
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, text, modifiers, .. }) => {
                s.mods = *modifiers;
                if self.active
                    && !(self.reserved)(physical_key, *modifiers)
                    && self.key(s, key, text.as_deref(), clipboard)
                {
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::InputMethod(event) if self.active => {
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
        if let Some(stats) = self.stats {
            stats.borrow_mut().frame();
        }

        let rows = self.read_screen(s, s.focused && self.active);
        let top = self.top(s, bounds);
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
        if changed > 0 && let Some(stats) = self.stats {
            stats.borrow_mut().changed();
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
                    snap(top, line * painter.cell.1 + p.y),
                );
                let size = Size::new(p.w as f32 / self.dpi, p.h as f32 / self.dpi);
                let image = Image::new(p.handle).filter_method(FilterMethod::Nearest);
                r.draw_image(image, Rectangle::new(at, size), bounds);
            }
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().link.is_some() {
            mouse::Interaction::Pointer
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}

impl<M: Clone> Terminal<'_, M> {
    fn mouse(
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
                if let Some(message) = &self.on_press {
                    shell.publish(message.clone());
                }
                if *button == mouse::Button::Left && let Some(link) = &s.link {
                    match (&link.to, &self.files) {
                        (Target::Web(url), _) => editor::browse(url.clone()),
                        (Target::File(path, line), Some((_, message))) => shell.publish(message(path.clone(), *line)),
                        _ => {}
                    }
                    return;
                }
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
                } else if theirs
                    && at != s.last_report
                    && (s.reporting.is_some() || cursor.is_over(bounds))
                {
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

impl<'a, M: Clone + 'a> From<Terminal<'a, M>> for Element<'a, M> {
    fn from(t: Terminal<'a, M>) -> Self {
        Element::new(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(rows: &[&str]) -> Vec<Vec<Look>> {
        let look = |c| Look {
            c,
            fg: colors::PLAIN.foreground,
            bg: None,
            under: None,
            flags: Flags::empty(),
            cursor: None,
            marks: Vec::new(),
        };
        rows.iter().map(|row| format!("{row:<14}").chars().map(look).collect()).collect()
    }

    fn words(rows: &[Vec<Look>]) -> Vec<String> {
        rows.iter().map(|r| r.iter().map(|l| l.c).collect::<String>().trim().to_owned()).collect()
    }

    #[test]
    fn the_mode_line_moves_up_to_the_typing_area() {
        let rule = "──────────────";
        let mut rows = screen(&["old", rule, "> hi", rule, "", "auto mode on"]);
        assert_eq!(close_gap(&mut rows), Some(4));
        assert_eq!(words(&rows), ["", "old", rule, "> hi", rule, "auto mode on"]);
        // A menu there, no mode line, or no typing area: nothing moves.
        for other in [
            [rule, "> /", rule, "/help", "/clear", ""],
            ["", rule, "> hi", rule, "", ""],
            ["", "", "", rule, "", "text"],
        ] {
            let mut rows = screen(&other);
            assert_eq!(close_gap(&mut rows), None, "{other:?}");
            assert_eq!(words(&rows), other);
        }
    }
}
