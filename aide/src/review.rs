//! An agent's changes, line by line, with the user's comments on them, which go back together.

use crate::style;
use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, Ellipsize, LineHeight, Paragraph as _, Renderer as _, Shaping, Text, Wrapping};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, renderer};
use iced::alignment::Vertical;
use iced::keyboard::{self, Modifiers};
use iced::{Border, Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, mouse};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// With how many lines came and went.
    File(u32, u32),
    /// Lines are left out here.
    Gap,
    Same,
    Added,
    Removed,
    /// Something to say in place of lines.
    Note,
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    kind: Kind,
    text: String,
    /// In the new file, or for a removed line in the old one.
    number: u32,
    /// Where the heading of its file is.
    file: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct Comment {
    file: String,
    number: u32,
    removed: bool,
    code: String,
    words: String,
    /// The line it is about, if that is still there.
    at: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Review {
    pub open: bool,
    lines: Vec<Line>,
    at: usize,
    comments: Vec<Comment>,
    pub typed: String,
    /// Another one whenever something looks different.
    version: u32,
    /// Another one whenever there are other lines or comments, which takes long to lay out.
    content: u32,
    /// Another one whenever the chosen line has to be in view.
    moved: u32,
}

fn plain(line: &str) -> String {
    line.trim_end_matches('\r').replace('\t', "    ").chars().filter(|c| !c.is_control()).collect()
}

/// "@@ -3,7 +3,8 @@ fn main" : where both sides start, how many lines each has, and what it is in.
fn hunk(line: &str) -> Option<([u32; 4], &str)> {
    let (places, about) = line.strip_prefix("@@ -")?.split_once(" @@")?;
    let (old, new) = places.split_once(" +")?;
    let both = |side: &str| match side.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((side.parse().ok()?, 1)),
    };
    let ((a, b), (c, d)) = (both(old)?, both(new)?);
    Some(([a, b, c, d], about.trim()))
}

fn parse(diff: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut file = 0;
    // The next number and what is left, of the old and the new side.
    let (mut old, mut new) = ((0u32, 0u32), (0u32, 0u32));
    for text in diff.lines() {
        if old.1 > 0 || new.1 > 0 {
            let (sign, rest) = text.split_at_checked(1).unwrap_or((" ", ""));
            let (kind, number) = match sign {
                "+" => (Kind::Added, new.0),
                "-" => (Kind::Removed, old.0),
                "\\" => continue,
                _ => (Kind::Same, new.0),
            };
            if kind != Kind::Added {
                old = (old.0 + 1, old.1.saturating_sub(1));
            }
            if kind != Kind::Removed {
                new = (new.0 + 1, new.1.saturating_sub(1));
            }
            if let Kind::File(more, less) = &mut lines[file].kind {
                *more += u32::from(kind == Kind::Added);
                *less += u32::from(kind == Kind::Removed);
            }
            lines.push(Line { kind, text: plain(rest), number, file });
        } else if let Some(names) = text.strip_prefix("diff --git ") {
            file = lines.len();
            let name = names.rsplit_once(" b/").map_or(names, |(_, name)| name);
            lines.push(Line { kind: Kind::File(0, 0), text: plain(name), number: 0, file });
        } else if lines.is_empty() {
            continue;
        } else if let Some(([a, b, c, d], about)) = hunk(text) {
            (old, new) = ((a, b), (c, d));
            // The first lines of a file need no word about what is before them.
            if c > 1 && a > 1 {
                lines.push(Line { kind: Kind::Gap, text: plain(about), number: 0, file });
            }
        } else if let Some(name) = text.strip_prefix("+++ b/").or(text.strip_prefix("rename to ")) {
            lines[file].text = plain(name.trim_end_matches('\t'));
        } else if let Some(name) = text.strip_prefix("--- a/") {
            lines[file].text = plain(name.trim_end_matches('\t'));
        } else if text.starts_with("deleted file") {
            lines.push(Line { kind: Kind::Note, text: "Deleted".into(), number: 0, file });
        } else if text.starts_with("Binary files") {
            lines.push(Line { kind: Kind::Note, text: "Not a text file".into(), number: 0, file });
        } else if let Some(name) = text.strip_prefix("rename from ") {
            lines.push(Line { kind: Kind::Note, text: format!("Was {}", plain(name)), number: 0, file });
        }
    }
    lines
}

impl Review {
    /// Takes over new changes. Comments stay with their lines.
    pub fn load(&mut self, diff: &str) {
        let was = self.lines.get(self.at).map(|l| (self.lines[l.file].text.clone(), l.number));
        self.lines = parse(diff);
        let mut comments = std::mem::take(&mut self.comments);
        for c in &mut comments {
            let same = |l: &&(usize, &Line)| {
                let (_, l) = l;
                l.can_have() && l.text == c.code && (l.kind == Kind::Removed) == c.removed && self.lines[l.file].text == c.file
            };
            let all: Vec<_> = self.lines.iter().enumerate().collect();
            let near = all.iter().filter(same).min_by_key(|(_, l)| l.number.abs_diff(c.number));
            c.at = near.map(|(i, _)| *i);
            c.number = near.map_or(c.number, |(_, l)| l.number);
        }
        self.comments = comments;
        let there = |l: &Line| was.as_ref().is_some_and(|(file, n)| self.lines[l.file].text == *file && l.number >= *n);
        let first = self.lines.iter().position(|l| matches!(l.kind, Kind::Added | Kind::Removed));
        let now = self.lines.iter().position(|l| l.can_have() && there(l));
        self.at = now.or(first).unwrap_or(0);
        self.content += 1;
        self.changed(true);
    }

    fn changed(&mut self, moved: bool) {
        self.version += 1;
        self.moved += u32::from(moved);
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn count(&self) -> usize {
        self.comments.len()
    }

    /// Moves `by` lines, past those that cannot have a comment.
    pub fn step(&mut self, by: isize) {
        let mut left = by.unsigned_abs();
        let mut at = self.at;
        while left > 0 {
            let Some(next) = at.checked_add_signed(by.signum()).filter(|&n| n < self.lines.len()) else { break };
            at = next;
            if self.lines[at].can_have() {
                self.at = at;
                left -= 1;
            }
        }
        self.changed(true);
    }

    /// To the first change in the next file, and from the last one back to the first.
    pub fn next_file(&mut self) {
        let files: Vec<usize> = self.lines.iter().enumerate().filter(|(_, l)| matches!(l.kind, Kind::File(..))).map(|(i, _)| i).collect();
        let Some(now) = self.lines.get(self.at).map(|l| l.file) else { return };
        let after = files.iter().copied().cycle().skip_while(|&f| f != now).skip(1).take(files.len());
        let change = |f: usize| self.lines[f..].iter().position(|l| l.file == f && matches!(l.kind, Kind::Added | Kind::Removed)).map(|n| f + n);
        if let Some(at) = after.filter_map(change).next() {
            self.at = at;
            self.changed(true);
        }
    }

    /// "cart.rs:12"
    pub fn place(&self) -> Option<String> {
        let line = self.lines.get(self.at).filter(|l| l.can_have())?;
        let file = &self.lines[line.file].text;
        Some(format!("{}:{}", file.rsplit('/').next().unwrap_or(file), line.number))
    }

    /// The mouse went down on something. Says which file and line to open if Ctrl was down.
    pub fn press(&mut self, on: On, control: bool) -> Option<(PathBuf, u32)> {
        match on {
            On::Line(i) => {
                let line = self.lines.get(i)?;
                if control {
                    return Some((self.lines[line.file].text.clone().into(), line.number.max(1)));
                }
                if line.can_have() {
                    self.at = i;
                    self.changed(false);
                }
            }
            // Back to where it was typed.
            On::Comment(n) if n < self.comments.len() => {
                self.keep();
                let c = self.comments.remove(n);
                self.at = c.at.unwrap_or(self.at);
                self.typed = c.words;
                self.content += 1;
                self.changed(false);
            }
            On::Comment(_) => {}
        }
        None
    }

    /// What was typed becomes a comment on the chosen line.
    pub fn keep(&mut self) {
        let words = std::mem::take(&mut self.typed).trim().to_owned();
        let Some(line) = self.lines.get(self.at).filter(|l| l.can_have() && !words.is_empty()) else { return };
        self.comments.push(Comment {
            file: self.lines[line.file].text.clone(),
            number: line.number,
            removed: line.kind == Kind::Removed,
            code: line.text.clone(),
            words,
            at: Some(self.at),
        });
        self.content += 1;
        self.changed(true);
    }

    /// All comments as one message to the agent, in the order of the files.
    pub fn message(&self) -> String {
        let mut all: Vec<&Comment> = self.comments.iter().collect();
        all.sort_by_key(|c| c.at.unwrap_or(usize::MAX));
        let one = |c: &Comment| {
            let code = c.code.trim();
            let code: String = if code.chars().count() > 90 { code.chars().take(90).chain("...".chars()).collect() } else { code.to_owned() };
            let gone = if c.removed { ", a line you removed" } else { "" };
            let code = if code.is_empty() { String::new() } else { format!(" ({code})") };
            format!("- {}:{}{gone}{code}: {}", c.file, c.number, c.words)
        };
        format!("Comments on your changes:\n{}", all.into_iter().map(one).collect::<Vec<_>>().join("\n"))
    }

    /// The comments were sent, or their changes are gone.
    pub fn clear(&mut self) {
        *self = Self { version: self.version + 1, content: self.content + 1, moved: self.moved + 1, ..Self::default() };
    }
}

impl Line {
    fn can_have(&self) -> bool {
        matches!(self.kind, Kind::Same | Kind::Added | Kind::Removed)
    }
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum On {
    Line(usize),
    Comment(usize),
}

pub struct Sheet<'a, M> {
    pub review: &'a Review,
    pub color: Color,
    pub font: Option<String>,
    pub size: f32,
    /// With whether Ctrl was down.
    pub on_press: Box<dyn Fn(On, bool) -> M + 'a>,
}

/// The number of a line, and its sign.
const GUTTER: usize = 8;

/// Columns a text takes: twice as many for the wide letters of East Asia.
fn width(c: char) -> usize {
    if matches!(c, '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ff60}' | '\u{1f300}'..='\u{1faff}') { 2 } else { 1 }
}

/// Cuts `text` into rows of at most `most` columns, between words if `words`.
fn wrap(text: &str, most: usize, words: bool) -> Vec<&str> {
    let (mut rows, mut start, mut used, mut gap) = (Vec::new(), 0, 0, None);
    for (i, c) in text.char_indices() {
        if used + width(c) > most && i > start {
            let end = gap.filter(|&g| words && g > start).unwrap_or(i);
            rows.push(&text[start..end]);
            start = end;
            used = text[start..i].chars().map(width).sum();
            gap = None;
        }
        used += width(c);
        if c == ' ' {
            gap = Some(i + 1);
        }
    }
    rows.push(&text[start..]);
    rows
}

/// Where everything is, for one width.
#[derive(Default)]
struct Rows {
    of: (u32, usize),
    /// The first row of each line. What comes after its own text are its comments.
    starts: Vec<usize>,
    /// Comments by line, and those whose line is gone at the end.
    comments: std::collections::BTreeMap<usize, Vec<usize>>,
    all: usize,
}

#[derive(Default)]
struct State {
    top: Cell<usize>,
    moved: Cell<u32>,
    part: f32,
    control: bool,
    cell: Cell<(f32, f32)>,
    rows: RefCell<Rows>,
    drawn: Cell<((u32, usize), u32)>,
}

impl<M> Sheet<'_, M> {
    fn row(&self) -> f32 {
        (self.size * 1.5).round()
    }

    fn face(&self) -> Font {
        self.font.as_deref().map_or(Font::MONOSPACE, fixed)
    }

    fn cell(&self, s: &State) -> f32 {
        let (size, wide) = s.cell.get();
        if size == self.size && wide > 0.0 {
            return wide;
        }
        let measured = <Renderer as iced::advanced::text::Renderer>::Paragraph::with_text(self.text("0000000000"));
        let wide = (measured.min_width() / 10.0).max(1.0);
        s.cell.set((self.size, wide));
        wide
    }

    fn text<T>(&self, content: T) -> Text<T, Font> {
        Text {
            content,
            bounds: Size::new(f32::INFINITY, self.row()),
            size: Pixels(self.size),
            line_height: LineHeight::Absolute(Pixels(self.row())),
            font: self.face(),
            align_x: Alignment::Left,
            align_y: Vertical::Top,
            shaping: Shaping::Advanced,
            wrapping: Wrapping::None,
            ellipsize: Ellipsize::None,
        }
    }

    /// Columns for the text itself.
    fn columns(&self, s: &State, width: f32) -> usize {
        (((width - 10.0) / self.cell(s)) as usize).saturating_sub(GUTTER).max(16)
    }

    /// Works out the rows if they are not known, and has the chosen line in view if it moved.
    fn arrange(&self, s: &State, bounds: Rectangle) {
        let columns = self.columns(s, bounds.width);
        let review = self.review;
        let mut rows = s.rows.borrow_mut();
        if rows.of != (review.content, columns) {
            *rows = Rows { of: (review.content, columns), ..Rows::default() };
            let last = review.lines.len().saturating_sub(1);
            for (n, c) in review.comments.iter().enumerate() {
                rows.comments.entry(c.at.unwrap_or(last)).or_default().push(n);
            }
            let mut at = 0;
            for (i, line) in review.lines.iter().enumerate() {
                rows.starts.push(at);
                at += wrap(&line.text, columns, false).len();
                for &n in rows.comments.get(&i).into_iter().flatten() {
                    at += wrap(&words_of(&review.comments[n]), columns, true).len();
                }
            }
            rows.all = at;
        }
        let shown = ((bounds.height / self.row()) as usize).max(4);
        if s.moved.replace(review.moved) != review.moved
            && let Some(&start) = rows.starts.get(review.at)
        {
            let end = rows.starts.get(review.at + 1).copied().unwrap_or(rows.all);
            // One row stays for the name of the file at the top, and some to see what is around.
            let top = s.top.get().min(start.saturating_sub(4)).max((end + 3).saturating_sub(shown));
            s.top.set(if review.at < 12 { top.min(start.saturating_sub(4)) } else { top });
        }
        s.top.set(s.top.get().min((rows.all + 2).saturating_sub(shown)));
    }

    fn under(&self, s: &State, bounds: Rectangle, at: Point) -> Option<On> {
        let rows = s.rows.borrow();
        let row = s.top.get() + ((at.y - bounds.y) / self.row()) as usize;
        let line = rows.starts.partition_point(|&start| start <= row).checked_sub(1)?;
        if row >= rows.all {
            return None;
        }
        if at.y - bounds.y < self.row() {
            return Some(On::Line(self.review.lines[line].file));
        }
        let mut next = rows.starts[line] + wrap(&self.review.lines[line].text, rows.of.1, false).len();
        for &n in rows.comments.get(&line).into_iter().flatten() {
            let end = next + wrap(&words_of(&self.review.comments[n]), rows.of.1, true).len();
            if (next..end).contains(&row) {
                return Some(On::Comment(n));
            }
            next = end;
        }
        Some(On::Line(line))
    }
}

/// A comment says where it was if that is gone.
fn words_of(c: &Comment) -> String {
    if c.at.is_some() { c.words.clone() } else { format!("{}:{}, changed since: {}", c.file, c.number, c.words) }
}

impl<M> Widget<M, Theme, Renderer> for Sheet<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State { moved: Cell::new(u32::MAX), ..State::default() })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.max())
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
        let s = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(mods)) => s.control = mods.contains(Modifiers::CTRL),
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                s.part += match delta {
                    mouse::ScrollDelta::Lines { y, .. } => -y * 3.0,
                    mouse::ScrollDelta::Pixels { y, .. } => -y / self.row(),
                };
                let by = s.part.trunc();
                s.part -= by;
                s.top.set(s.top.get().saturating_add_signed(by as isize));
                shell.capture_event();
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(at) = cursor.position_over(bounds) {
                    self.arrange(s, bounds);
                    let on = self.under(s, bounds, at).unwrap_or(On::Line(self.review.at));
                    shell.publish((self.on_press)(on, s.control));
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, _: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _: &Rectangle, _: &Renderer) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::default() }
    }

    fn draw(&self, tree: &Tree, r: &mut Renderer, _: &Theme, _: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor, _: &Rectangle) {
        let s = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        self.arrange(s, bounds);
        let (row, cell, top) = (self.row(), self.cell(s), s.top.get());
        let rows = s.rows.borrow();
        let (before, picture) = s.drawn.get();
        let picture = if before == (self.review.version, top) { picture } else { picture + 1 };
        s.drawn.set(((self.review.version, top), picture));
        // One area: see the first quirk in ARCHITECTURE section 7.
        let layer = Rectangle { height: bounds.height + 0.001 * (1 + picture % 64) as f32, ..bounds };
        let (ink, quiet) = (style::ink(), style::quiet());
        r.with_layer(layer, |r| {
            let fill = |r: &mut Renderer, y: f32, rows: usize, color: Color| {
                let area = Rectangle::new(Point::new(bounds.x, y), Size::new(bounds.width - 6.0, row * rows as f32));
                if let Some(bounds) = area.intersection(&bounds) {
                    r.fill_quad(renderer::Quad { bounds, ..Default::default() }, color);
                }
            };
            let write = |r: &mut Renderer, words: &str, column: usize, y: f32, color: Color| {
                r.fill_text(self.text(words.to_owned()), Point::new(bounds.x + 4.0 + column as f32 * cell, y), color, bounds);
            };
            let heading = |r: &mut Renderer, line: &Line, y: f32| {
                fill(r, y, 1, Color { a: 1.0, ..mix(style::ground(), ink, 0.09) });
                write(r, &line.text, 1, y, self.color);
                if let Kind::File(more, less) = line.kind {
                    write(r, &format!("+{more} −{less}"), line.text.chars().map(width).sum::<usize>() + 3, y, quiet);
                }
            };
            let first = rows.starts.partition_point(|&start| start <= top).saturating_sub(1);
            let y_of = |at: usize| bounds.y + (at as f32 - top as f32) * row;
            for (i, line) in self.review.lines.iter().enumerate().skip(first) {
                let mut at = rows.starts[i];
                if y_of(at) >= bounds.y + bounds.height {
                    break;
                }
                let parts = wrap(&line.text, rows.of.1, false);
                let chosen = i == self.review.at && line.can_have();
                match line.kind {
                    Kind::File(..) => heading(r, line, y_of(at)),
                    Kind::Added => fill(r, y_of(at), parts.len(), self.color.scale_alpha(0.13)),
                    _ => {}
                }
                if chosen {
                    fill(r, y_of(at), parts.len(), ink.scale_alpha(0.1));
                    let area = Rectangle::new(Point::new(bounds.x, y_of(at)), Size::new(3.0, row * parts.len() as f32));
                    r.fill_quad(renderer::Quad { bounds: area.intersection(&bounds).unwrap_or_default(), ..Default::default() }, self.color);
                }
                let color = match line.kind {
                    Kind::Added => ink,
                    Kind::Same => ink.scale_alpha(0.75),
                    Kind::Removed => quiet.scale_alpha(0.75),
                    _ => quiet,
                };
                let sign = match line.kind {
                    Kind::Added => "+",
                    Kind::Removed => "−",
                    Kind::Gap => "···",
                    _ => "",
                };
                if line.number > 0 {
                    write(r, &format!("{:>5}", line.number), 0, y_of(at), quiet.scale_alpha(0.7));
                }
                write(r, sign, if line.kind == Kind::Gap { 2 } else { 6 }, y_of(at), if line.kind == Kind::Added { self.color } else { quiet });
                if !matches!(line.kind, Kind::File(..)) {
                    for (n, part) in parts.iter().enumerate() {
                        write(r, part, GUTTER, y_of(at + n), color);
                        if line.kind == Kind::Removed && !part.trim().is_empty() {
                            let from = part.len() - part.trim_start().len();
                            let x = bounds.x + 4.0 + (GUTTER + from) as f32 * cell;
                            let wide = part.trim().chars().map(width).sum::<usize>() as f32 * cell;
                            let area = Rectangle::new(Point::new(x, (y_of(at + n) + row * 0.52).round()), Size::new(wide, 1.0));
                            r.fill_quad(renderer::Quad { bounds: area.intersection(&bounds).unwrap_or_default(), ..Default::default() }, color.scale_alpha(0.7));
                        }
                    }
                }
                at += parts.len();
                for &n in rows.comments.get(&i).into_iter().flatten() {
                    let words = words_of(&self.review.comments[n]);
                    let parts = wrap(&words, rows.of.1, true);
                    let x = bounds.x + 4.0 + (GUTTER as f32 - 1.0) * cell;
                    let area = Rectangle::new(Point::new(x, y_of(at) + 1.0), Size::new(bounds.x + bounds.width - x - 12.0, row * parts.len() as f32 - 2.0));
                    if let Some(area) = area.intersection(&bounds) {
                        let border = Border { color: style::accent().scale_alpha(0.8), width: 1.0, radius: 5.0.into() };
                        r.fill_quad(renderer::Quad { bounds: area, border, ..Default::default() }, style::accent().scale_alpha(0.16));
                    }
                    parts.iter().enumerate().for_each(|(k, part)| write(r, part, GUTTER, y_of(at + k), ink));
                    at += parts.len();
                }
            }
            let shown = bounds.height / row;
            if rows.all as f32 > shown {
                let long = (bounds.height * shown / (rows.all as f32 + 2.0)).max(24.0);
                let y = bounds.y + (bounds.height - long) * top as f32 / (rows.all as f32 + 2.0 - shown).max(1.0);
                let area = Rectangle::new(Point::new(bounds.x + bounds.width - 4.0, y), Size::new(4.0, long));
                let border = Border { radius: 2.0.into(), ..Border::default() };
                r.fill_quad(renderer::Quad { bounds: area.intersection(&bounds).unwrap_or_default(), border, ..Default::default() }, ink.scale_alpha(0.25));
            }
        });
        // The file these lines are in stays at the top.
        let first = rows.starts.partition_point(|&start| start <= top).checked_sub(1);
        if let Some(line) = first.map(|i| &self.review.lines[self.review.lines[i].file]).filter(|_| rows.all > 0) {
            r.with_layer(Rectangle { height: row, ..bounds }, |r| {
                let area = Rectangle::new(bounds.position(), Size::new(bounds.width - 6.0, row));
                r.fill_quad(renderer::Quad { bounds: area, ..Default::default() }, mix(style::ground(), ink, 0.09));
                let at = |column: usize| Point::new(bounds.x + 4.0 + column as f32 * cell, bounds.y);
                r.fill_text(self.text(line.text.clone()), at(1), self.color, bounds);
                if let Kind::File(more, less) = line.kind {
                    let column = line.text.chars().map(width).sum::<usize>() + 3;
                    r.fill_text(self.text(format!("+{more} −{less}")), at(column), quiet, bounds);
                }
            });
        }
    }
}

/// Iced wants names of fonts that stay, and there are only ever a few.
fn fixed(name: &str) -> Font {
    static KNOWN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let found = known.iter().find(|n| **n == name).copied();
    Font::with_name(found.unwrap_or_else(|| {
        let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
        known.push(name);
        name
    }))
}

fn mix(a: Color, b: Color, part: f32) -> Color {
    let one = |a: f32, b: f32| a + (b - a) * part;
    Color { r: one(a.r, b.r), g: one(a.g, b.g), b: one(a.b, b.b), a: 1.0 }
}

impl<'a, M: 'a> From<Sheet<'a, M>> for Element<'a, M> {
    fn from(sheet: Sheet<'a, M>) -> Self {
        Element::new(sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs\nindex 1..2 100644\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -3,3 +3,4 @@ fn main() {\n one\n-- two\n+\tnew\n+more\n three\n\
        diff --git a/old name b/new name\nsimilarity index 100%\nrename from old name\nrename to new name\n\
        diff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ\n";

    #[test]
    fn reads_a_diff() {
        let lines = parse(DIFF);
        let all: Vec<_> = lines.iter().map(|l| (l.kind.clone(), l.text.as_str(), l.number)).collect();
        assert_eq!(
            all,
            [
                (Kind::File(2, 1), "src/a.rs", 0),
                (Kind::Gap, "fn main() {", 0),
                (Kind::Same, "one", 3),
                (Kind::Removed, "- two", 4),
                (Kind::Added, "    new", 4),
                (Kind::Added, "more", 5),
                (Kind::Same, "three", 6),
                (Kind::File(0, 0), "new name", 0),
                (Kind::Note, "Was old name", 0),
                (Kind::File(0, 0), "x.png", 0),
                (Kind::Note, "Not a text file", 0),
            ]
        );
    }

    #[test]
    fn comments_go_back_together() {
        let mut review = Review::default();
        review.load(DIFF);
        assert_eq!(review.place().as_deref(), Some("a.rs:4"));
        review.typed = "why?".into();
        review.keep();
        review.step(2);
        review.typed = " use less ".into();
        review.keep();
        assert_eq!(
            review.message(),
            "Comments on your changes:\n- src/a.rs:4, a line you removed (- two): why?\n- src/a.rs:5 (more): use less"
        );
        // The agent went on, and the second line moved down.
        review.load(&DIFF.replace("+more", "+other\n+more").replace("+3,4", "+3,5"));
        assert!(review.message().contains("src/a.rs:6 (more): use less"));
        review.load(&DIFF.replace("+more", "+gone"));
        assert!(review.message().ends_with("src/a.rs:6 (more): use less"));
        assert_eq!(review.press(On::Comment(1), false), None);
        assert_eq!((review.count(), review.typed.as_str()), (1, "use less"));
        assert_eq!(review.press(On::Line(5), true), Some(("src/a.rs".into(), 5)));
    }

    #[test]
    fn long_lines_go_on_below() {
        assert_eq!(wrap("abcdef", 4, false), ["abcd", "ef"]);
        assert_eq!(wrap("one two three", 8, true), ["one two ", "three"]);
        assert_eq!(wrap("", 4, true), [""]);
        assert_eq!(wrap("漢字漢", 4, false), ["漢字", "漢"]);
    }
}
