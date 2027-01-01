//! One program running in a terminal: the process, its screen, and the messages between them.

use crate::colors;
pub use alacritty_terminal::event::Event;
use alacritty_terminal::event::{EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{ClipboardType, Config, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi::Rgb;
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone)]
pub struct Proxy {
    out: UnboundedSender<Event>,
    /// Set from new output until it is drawn, so fast output asks for at most one frame at a time.
    waiting: Arc<AtomicBool>,
}

impl EventListener for Proxy {
    fn send_event(&self, event: Event) {
        if matches!(event, Event::Wakeup) && self.waiting.swap(true, Ordering::AcqRel) {
            return;
        }
        // Fails only once the window is gone, and then nobody needs the event.
        let _ = self.out.unbounded_send(event);
    }
}

fn letters(term: &Term<Proxy>) -> String {
    let grid = term.grid();
    let lines = 0..grid.screen_lines() as i32;
    lines
        .flat_map(|l| (0..grid.columns()).map(move |c| (l, c)))
        .map(|(l, c)| grid[Line(l)][Column(c)].c)
        .filter(|c| !c.is_whitespace() && *c != '\0')
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grid {
    pub columns: usize,
    pub lines: usize,
    pub cell: (u16, u16),
}

impl Dimensions for Grid {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

impl Grid {
    pub fn window_size(self) -> WindowSize {
        WindowSize {
            num_lines: self.lines as u16,
            num_cols: self.columns as u16,
            cell_width: self.cell.0,
            cell_height: self.cell.1,
        }
    }
}

/// What the app has to do about an event.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Nothing,
    Title(String),
    Copy(String),
    /// For the middle mouse button.
    CopySelected(String),
    /// The program ended, or could not start and this is why. Can arrive twice.
    Ended(Option<String>),
}

pub struct Session {
    pub term: Arc<FairMutex<Term<Proxy>>>,
    /// Set once the program runs.
    input: OnceCell<EventLoopSender>,
    options: tty::Options,
    proxy: Proxy,
    size: Cell<Grid>,
    failed: RefCell<Option<String>>,
    /// When the user last typed something that is not sent yet.
    typed: Cell<Option<std::time::Instant>>,
    /// The screen when the user last pressed a key that can answer a question, and that key.
    answered: RefCell<Option<(String, Vec<u8>)>>,
}

impl Session {
    /// Prepares the program. It starts at the first `resize`, so it never sees a wrong size: shpool
    /// restores the screen right away, and a new size halfway through that garbles it.
    pub fn new(program: String, args: Vec<String>, folder: Option<PathBuf>) -> (Self, UnboundedReceiver<Event>) {
        let size = Grid { columns: 80, lines: 24, cell: (8, 16) };
        let (out, events) = unbounded();
        let proxy = Proxy { out, waiting: Arc::new(AtomicBool::new(false)) };
        // The kitty protocol lets programs tell Shift+Enter from Enter.
        let config = Config { kitty_keyboard: true, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, proxy.clone())));
        let options = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: folder,
            drain_on_exit: true,
            ..Default::default()
        };
        (Self { term, input: OnceCell::new(), options, proxy, size: Cell::new(size), failed: RefCell::default(), typed: Cell::default(), answered: RefCell::default() }, events)
    }

    fn start(&self, size: Grid) -> std::io::Result<EventLoopSender> {
        let pty = tty::new(&self.options, size.window_size(), 0)?;
        let io = EventLoop::new(self.term.clone(), self.proxy.clone(), pty, true, false)?;
        let input = io.channel();
        io.spawn();
        Ok(input)
    }

    fn tell(&self, message: Msg) {
        // Fails only after the program has ended, which is reported separately.
        if let Some(input) = self.input.get() {
            let _ = input.send(message);
        }
    }

    /// Sends input to the program.
    pub fn send(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.tell(Msg::Input(bytes.into()));
    }

    /// What the user typed themselves.
    pub(crate) fn type_in(&self, bytes: Vec<u8>) {
        if matches!(bytes[..], [b'\r' | 27 | b'1'..=b'9'] | [27, b'[', b'2', b'7', ..]) {
            self.answered.replace(Some((self.letters(), bytes.clone())));
        }
        match bytes[..] {
            [b'\r' | 3, ..] => self.typed.set(None),
            [27, ..] | [] => {}
            _ => self.typed.set(Some(std::time::Instant::now())),
        }
        self.send(bytes);
    }

    /// Whether the user is probably in the middle of a line, which anything pasted now would get into.
    pub fn drafting(&self) -> bool {
        self.typed.get().is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(600))
    }

    pub fn size(&self) -> Grid {
        self.size.get()
    }

    /// The first call starts the program.
    pub fn resize(&self, size: Grid) {
        if self.size.replace(size) != size {
            self.term.lock().resize(size);
            self.tell(Msg::Resize(size.window_size()));
        }
        if self.input.get().is_none() && self.failed.borrow().is_none() {
            match self.start(size) {
                Ok(input) => {
                    let _ = self.input.set(input);
                }
                Err(e) => {
                    *self.failed.borrow_mut() = Some(format!("could not start the program: {e}"));
                    self.proxy.send_event(Event::Exit);
                }
            }
        }
    }

    /// Everything on the screen without its spaces, so that wrapping makes no difference.
    pub fn letters(&self) -> String {
        letters(&self.term.lock())
    }

    /// The screen when the user pressed a digit, Enter or Escape, and that key. Once for each.
    pub fn answered(&self) -> Option<(String, Vec<u8>)> {
        self.answered.take()
    }

    /// The letters for another thread. None once the session is gone.
    pub fn reader(&self) -> impl Fn() -> Option<String> + Send + 'static {
        let term = Arc::downgrade(&self.term);
        move || Some(letters(&term.upgrade()?.lock()))
    }

    /// Types `text` as one paste, so that line breaks in it do not send it early.
    pub fn paste(&self, text: &str) {
        let clean: String = text.chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        let whole = self.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
        self.send(if whole { format!("\x1b[200~{clean}\x1b[201~") } else { clean }.into_bytes());
    }

    /// Answers what the program asks of the terminal, and says what is left for the app.
    pub fn handle(&self, event: Event) -> Reply {
        match event {
            Event::PtyWrite(text) => self.send(text.into_bytes()),
            Event::Title(title) => return Reply::Title(title),
            Event::ColorRequest(i, answer) => {
                let changed = self.term.lock().colors()[i];
                let [r, g, b] = changed.map_or_else(|| colors::now().numbered(i), |c| [c.r, c.g, c.b]);
                self.send(answer(Rgb { r, g, b }).into_bytes());
            }
            Event::TextAreaSizeRequest(answer) => {
                self.send(answer(self.size().window_size()).into_bytes());
            }
            // Programs may set the clipboard but not read it: it could hold a password.
            Event::ClipboardStore(ClipboardType::Clipboard, text) => return Reply::Copy(text),
            Event::ClipboardStore(ClipboardType::Selection, text) => return Reply::CopySelected(text),
            Event::ChildExit(_) | Event::Exit => return Reply::Ended(self.failed.borrow().clone()),
            // A wake-up needs nothing: receiving any message draws a frame.
            _ => {}
        }
        Reply::Nothing
    }

    /// Call just before reading the screen to draw it: later output then asks for a new frame.
    pub fn drawing(&self) {
        self.proxy.waiting.store(false, Ordering::Release);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.tell(Msg::Shutdown);
    }
}
