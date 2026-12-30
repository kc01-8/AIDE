//! One program running in a terminal: the process, its screen, and the messages between them.

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell};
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
    /// Set once the program runs.
    input: OnceCell<EventLoopSender>,
    options: tty::Options,
    proxy: Proxy,
    size: Cell<Grid>,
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
        (Self { term, input: OnceCell::new(), options, proxy, size: Cell::new(size) }, events)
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

    pub fn send(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        self.tell(Msg::Input(bytes.into()));
    }

    pub fn size(&self) -> Grid {
        self.size.get()
    }

    /// Fails only when the program cannot be started, at the first call.
    pub fn resize(&self, size: Grid) -> std::io::Result<()> {
        if self.size.replace(size) != size {
            self.term.lock().resize(size);
            self.tell(Msg::Resize(size.window_size()));
        }
        if self.input.get().is_none() {
            let _ = self.input.set(self.start(size)?);
        }
        Ok(())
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
