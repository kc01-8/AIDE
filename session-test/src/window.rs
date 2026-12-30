//! Stands in for AIDE's window: the same terminal library as `terminal-test`, without drawing.

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::Rgb;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Proxy(Sender<Event>);

impl EventListener for Proxy {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

#[derive(Clone, Copy)]
struct Size(usize, usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

impl Size {
    fn window(self) -> WindowSize {
        WindowSize { num_cols: self.0 as u16, num_lines: self.1 as u16, cell_width: 8, cell_height: 16 }
    }
}

pub struct Window {
    term: Arc<FairMutex<Term<Proxy>>>,
    input: EventLoopSender,
    events: Receiver<Event>,
    size: Size,
    child: i32,
    pub closed: bool,
}

/// The screen at one moment.
pub struct Screen {
    pub rows: Vec<Vec<Cell>>,
    pub cursor: (i32, usize),
    pub mode: TermMode,
    pub history: Vec<String>,
}

fn text(row: &[Cell]) -> String {
    let mut s = String::new();
    for c in row.iter().filter(|c| !c.flags.contains(Flags::WIDE_CHAR_SPACER)) {
        s.push(c.c);
        s.extend(c.zerowidth().unwrap_or_default());
    }
    s.trim_end().to_owned()
}

impl Screen {
    pub fn text(&self) -> String {
        self.rows.iter().map(|r| text(r)).collect::<Vec<_>>().join("\n")
    }

    /// What `other` shows differently, by kind.
    pub fn differences(&self, other: &Screen) -> Vec<String> {
        let mut out = Vec::new();
        let mut kind = |name: &str, same: &dyn Fn(&Cell, &Cell) -> bool| {
            let bad: Vec<usize> = (0..self.rows.len().max(other.rows.len()))
                .filter(|&y| match (self.rows.get(y), other.rows.get(y)) {
                    (Some(a), Some(b)) => a.len() != b.len() || !a.iter().zip(b).all(|(a, b)| same(a, b)),
                    _ => true,
                })
                .collect();
            if !bad.is_empty() {
                out.push(format!("{name} (rows {bad:?})"));
            }
        };
        let layout = Flags::WRAPLINE | Flags::WIDE_CHAR | Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        kind("text", &|a, b| a.c == b.c && a.zerowidth().unwrap_or_default() == b.zerowidth().unwrap_or_default());
        kind("colours", &|a, b| a.fg == b.fg && a.bg == b.bg);
        kind("styles", &|a, b| a.flags - layout == b.flags - layout);
        kind("underline colour", &|a, b| a.underline_color() == b.underline_color());
        kind("links", &|a, b| a.hyperlink().map(|h| h.uri().to_owned()) == b.hyperlink().map(|h| h.uri().to_owned()));
        if self.cursor != other.cursor {
            out.push(format!("cursor {:?} instead of {:?}", other.cursor, self.cursor));
        }
        out
    }

    pub fn missing_modes(&self, other: &Screen) -> Vec<&'static str> {
        [
            ("special keys", TermMode::DISAMBIGUATE_ESC_CODES),
            ("paste", TermMode::BRACKETED_PASTE),
            ("mouse", TermMode::MOUSE_DRAG),
            ("mouse format", TermMode::SGR_MOUSE),
            ("focus", TermMode::FOCUS_IN_OUT),
        ]
        .into_iter()
        .filter(|(_, m)| self.mode.contains(*m) && !other.mode.contains(*m))
        .map(|(n, _)| n)
        .collect()
    }
}

impl Window {
    pub fn open(command: &[String], columns: usize, lines: usize) -> Self {
        let size = Size(columns, lines);
        let (send, events) = channel();
        let proxy = Proxy(send);
        let config = Config { kitty_keyboard: true, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, proxy.clone())));
        let options = tty::Options {
            shell: Some(tty::Shell::new(command[0].clone(), command[1..].to_vec())),
            ..Default::default()
        };
        let pty = tty::new(&options, size.window(), 0).expect("start the program");
        let child = pty.child().id() as i32;
        let io = EventLoop::new(term.clone(), proxy, pty, false, false).expect("event loop");
        let input = io.channel();
        io.spawn();
        Self { term, input, events, size, child, closed: false }
    }

    pub fn send(&self, bytes: &[u8]) {
        let _ = self.input.send(Msg::Input(bytes.to_vec().into()));
    }

    pub fn resize(&mut self, columns: usize, lines: usize) {
        self.size = Size(columns, lines);
        let _ = self.input.send(Msg::Resize(self.size.window()));
        self.term.lock().resize(self.size);
    }

    /// Answers the program for up to `wait`, as a terminal must, until `done`.
    pub fn until(&mut self, wait: Duration, done: impl Fn(&Self) -> bool) -> bool {
        let end = Instant::now() + wait;
        loop {
            if done(self) {
                return true;
            }
            let Ok(event) = self.events.recv_timeout(end.saturating_duration_since(Instant::now())) else {
                return done(self);
            };
            match event {
                Event::PtyWrite(s) => self.send(s.as_bytes()),
                Event::ColorRequest(_, f) => self.send(f(Rgb { r: 20, g: 20, b: 30 }).as_bytes()),
                Event::TextAreaSizeRequest(f) => self.send(f(self.size.window()).as_bytes()),
                Event::ChildExit(_) | Event::Exit => {
                    self.closed = true;
                    return done(self);
                }
                _ => {}
            }
        }
    }

    pub fn rest(&mut self, ms: u64) {
        self.until(Duration::from_millis(ms), |_| false);
    }

    pub fn shows(&self, what: &str) -> bool {
        self.screen().text().contains(what)
    }

    pub fn row_shows(&self, line: i32, what: &str) -> bool {
        let term = self.term.lock();
        let row = &term.grid()[Line(line)];
        text(&(0..term.columns()).map(|x| row[Column(x)].clone()).collect::<Vec<_>>()).contains(what)
    }

    pub fn mode(&self) -> TermMode {
        *self.term.lock().mode()
    }

    pub fn screen(&self) -> Screen {
        let term = self.term.lock();
        let grid = term.grid();
        let row = |y: i32| (0..term.columns()).map(|x| grid[Line(y)][Column(x)].clone()).collect::<Vec<_>>();
        Screen {
            rows: (0..term.screen_lines() as i32).map(row).collect(),
            cursor: (grid.cursor.point.line.0, grid.cursor.point.column.0),
            mode: *term.mode(),
            history: (-(grid.history_size() as i32)..0).map(|y| text(&row(y))).collect(),
        }
    }

    pub fn pid(&self) -> i32 {
        self.child
    }

    /// Ends the window's side abruptly, as a crash or a lost connection would.
    pub fn kill(self) {
        unsafe { libc::kill(self.child, libc::SIGKILL) };
        let _ = self.input.send(Msg::Shutdown);
        std::thread::sleep(Duration::from_millis(200));
    }
}
