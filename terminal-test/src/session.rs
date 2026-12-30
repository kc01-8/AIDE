//! One program running in a terminal: the process, its screen, and the messages between them.

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::borrow::Cow;
use std::cell::Cell;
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

pub struct Session {
    pub term: Arc<FairMutex<Term<Proxy>>>,
    input: EventLoopSender,
    waiting: Arc<AtomicBool>,
    size: Cell<Grid>,
}

impl Session {
    pub fn start(
        program: String,
        args: Vec<String>,
        folder: Option<PathBuf>,
    ) -> std::io::Result<(Self, UnboundedReceiver<Event>)> {
        // A guess: the real size arrives with the first layout.
        let size = Grid { columns: 80, lines: 24, cell: (8, 16) };
        let (out, events) = unbounded();
        let waiting = Arc::new(AtomicBool::new(false));
        let proxy = Proxy { out, waiting: waiting.clone() };
        // The kitty protocol lets programs tell Shift+Enter from Enter.
        let config = Config { kitty_keyboard: true, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, proxy.clone())));
        let options = tty::Options {
            shell: Some(tty::Shell::new(program, args)),
            working_directory: folder,
            drain_on_exit: true,
            ..Default::default()
        };
        let pty = tty::new(&options, size.window_size(), 0)?;
        let io = EventLoop::new(term.clone(), proxy, pty, true, false)?;
        let input = io.channel();
        io.spawn();
        Ok((Self { term, input, waiting, size: Cell::new(size) }, events))
    }

    pub fn send(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        // Fails only after the program has ended, which is reported separately.
        let _ = self.input.send(Msg::Input(bytes.into()));
    }

    pub fn size(&self) -> Grid {
        self.size.get()
    }

    pub fn resize(&self, size: Grid) {
        if self.size.replace(size) != size {
            let _ = self.input.send(Msg::Resize(size.window_size()));
            self.term.lock().resize(size);
        }
    }

    /// Call just before reading the screen to draw it: later output then asks for a new frame.
    pub fn drawing(&self) {
        self.waiting.store(false, Ordering::Release);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.input.send(Msg::Shutdown);
    }
}
