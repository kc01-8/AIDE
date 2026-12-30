//! Step 2 of AIDE: one real terminal, running Claude Code.

mod boxes;
mod colors;
mod keep;
mod keys;
mod measure;
mod paint;
mod session;
mod view;

use alacritty_terminal::event::Event;
use alacritty_terminal::term::ClipboardType;
use alacritty_terminal::vte::ansi::Rgb;
use iced::futures::channel::mpsc::UnboundedReceiver;
use iced::widget::container;
use iced::{Color, Element, Size, Task, Theme, clipboard, window};
use measure::Stats;
use session::Session;
use std::cell::RefCell;
use std::time::Duration;

const USAGE: &str = "\
terminal-test [OPTIONS] [PROGRAM [ARGUMENTS...]]

Runs PROGRAM, or claude if none is given.

  --folder PATH     where to run it
  --keep NAME       keep it running when the window closes; the same NAME opens it again
  --font NAME       a fixed-width font (default: the system's)
  --text POINTS     text size (13)
  --size WxH        window size (1200x800)
  --bench NAME      measure and exit: flood, tui or typing

Ctrl+Shift+C and Ctrl+Shift+V copy and paste. Selecting copies for the middle button.
Shift with the mouse selects even when the program uses the mouse.";

struct App {
    session: Session,
    stats: RefCell<Stats>,
    title: String,
    bench: Option<String>,
    font: Option<String>,
    text: f32,
    /// Known shortly after the window opens. The program starts only then.
    dpi: Option<f32>,
}

#[derive(Debug, Clone)]
enum Message {
    Opened(window::Id),
    Scale(f32),
    Terminal(Event),
    Type,
    Idle,
}

struct Options {
    program: Vec<String>,
    folder: Option<std::path::PathBuf>,
    font: Option<String>,
    text: f32,
    size: Size,
    bench: Option<String>,
    keep: Option<String>,
}

fn options() -> Result<Options, String> {
    let mut o = Options {
        program: Vec::new(),
        folder: None,
        font: None,
        text: 13.0,
        size: Size::new(1200.0, 800.0),
        bench: None,
        keep: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--folder" => o.folder = Some(value()?.into()),
            "--keep" => o.keep = Some(value()?),
            "--font" => o.font = Some(value()?),
            "--text" => {
                let points = value()?.parse().ok().filter(|v| (4.0..=100.0).contains(v));
                o.text = points.ok_or("--text needs a size from 4 to 100")?;
            }
            "--size" => {
                let v = value()?;
                let parsed = v
                    .split_once('x')
                    .and_then(|(w, h)| Some(Size::new(w.parse().ok()?, h.parse().ok()?)));
                o.size = parsed.ok_or("--size needs a value like 1200x800")?;
            }
            "--bench" => o.bench = Some(value()?),
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}\n\n{USAGE}")),
            _ => {
                o.program.push(arg);
                o.program.extend(args.by_ref());
            }
        }
    }
    Ok(o)
}

/// Started from inside a Claude Code session, a new one must not think it belongs to that session.
fn forget_outer_session() {
    if std::env::var_os("CLAUDECODE").is_none() {
        return;
    }
    let inherited = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| {
        ["CLAUDECODE", "CLAUDE_CODE_", "CLAUDE_PID", "CLAUDE_JOB_DIR", "CLAUDE_EFFORT"]
            .iter()
            .any(|p| k.starts_with(p))
    });
    for name in inherited.collect::<Vec<_>>() {
        // SAFETY: called first thing in `main`, before any other thread exists.
        unsafe { std::env::remove_var(name) };
    }
}

fn main() -> iced::Result {
    if let [_, flag, what] = &std::env::args().collect::<Vec<_>>()[..]
        && flag == "--play"
    {
        measure::play(what).unwrap_or_else(|e| fail(&e.to_string()));
        return Ok(());
    }
    forget_outer_session();
    alacritty_terminal::tty::setup_env();

    let o = options().unwrap_or_else(|e| fail(&e));
    let mut program = o.program;
    if let Some(name) = &o.bench {
        let me = std::env::current_exe().map(|p| p.to_string_lossy().into_owned());
        program = match name.as_str() {
            "typing" => vec!["cat".into()],
            _ => vec![me.unwrap_or_else(|e| fail(&e.to_string())), "--play".into(), name.clone()],
        };
    }
    let mut title = program.first().map_or("claude", |p| p).to_owned();
    if let Some(name) = &o.keep {
        program = keep::command(name, program, o.folder.as_deref()).unwrap_or_else(|e| fail(&e));
        title.clone_from(name);
    }
    if program.is_empty() {
        program.push("claude".into());
    }
    let name = program.remove(0);
    let (session, events) = Session::new(name, program, o.folder);
    let app = App {
        session,
        stats: RefCell::new(Stats::new(o.bench.is_some())),
        title,
        bench: o.bench,
        font: o.font,
        text: o.text,
        dpi: None,
    };
    let start = RefCell::new(Some((app, events)));

    iced::application(
        move || {
            let (app, events) = start.borrow_mut().take().expect("started once");
            let begin = begin(&app, events);
            (app, begin)
        },
        update,
        view,
    )
    .title(|app: &App| app.title.clone())
    .theme(|_: &App| Theme::Dark)
    .style(|_, _| {
        let color = |[r, g, b]: [u8; 3]| Color::from_rgb8(r, g, b);
        iced::theme::Style {
            background_color: color(colors::BACKGROUND),
            text_color: color(colors::FOREGROUND),
            icon_color: color(colors::FOREGROUND),
        }
    })
    .subscription(|_| window::open_events().map(Message::Opened))
    .window_size(o.size)
    .run()
}

fn begin(app: &App, events: UnboundedReceiver<Event>) -> Task<Message> {
    let mut tasks = vec![Task::run(events, Message::Terminal)];
    if app.bench.as_deref() == Some("typing") {
        // Keys at a quick typist's pace, then a pause to see what doing nothing costs.
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            for _ in 0..100 {
                std::thread::sleep(Duration::from_millis(53));
                let _ = tx.unbounded_send(Message::Type);
            }
            std::thread::sleep(Duration::from_millis(500));
            let _ = tx.unbounded_send(Message::Idle);
        });
        tasks.push(Task::run(rx, |m| m));
    }
    Task::batch(tasks)
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Opened(id) => return window::scale_factor(id).map(Message::Scale),
        Message::Scale(dpi) => app.dpi = Some(dpi),
        Message::Type => {
            app.stats.get_mut().typed();
            app.session.send(&b"x"[..]);
        }
        Message::Idle => {
            app.stats.get_mut().report("typing");
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(300));
                let before = measure::cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID);
                std::thread::sleep(Duration::from_secs(3));
                let used = measure::cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID) - before;
                println!("idle    {:.3}% of one core", used.as_secs_f64() / 3.0 * 100.0);
                std::process::exit(0);
            });
        }
        Message::Terminal(event) => return terminal(app, event),
    }
    Task::none()
}

fn terminal(app: &mut App, event: Event) -> Task<Message> {
    match event {
        // Nothing to do here: receiving any message draws a frame.
        Event::Wakeup => {}
        Event::PtyWrite(text) => app.session.send(text.into_bytes()),
        Event::Title(title) => app.title = title,
        Event::ColorRequest(i, answer) => {
            let changed = app.session.term.lock().colors()[i];
            let [r, g, b] = changed.map_or_else(|| colors::numbered(i), |c| [c.r, c.g, c.b]);
            app.session.send(answer(Rgb { r, g, b }).into_bytes());
        }
        Event::TextAreaSizeRequest(answer) => {
            app.session.send(answer(app.session.size().window_size()).into_bytes());
        }
        // Programs may set the clipboard but not read it: it could hold a password.
        Event::ClipboardStore(ClipboardType::Clipboard, text) => return clipboard::write(text),
        Event::ClipboardStore(ClipboardType::Selection, text) => {
            return clipboard::write_primary(text);
        }
        Event::ChildExit(_) | Event::Exit => {
            // Both events can arrive; report once.
            if let Some(name) = app.bench.take() {
                app.stats.get_mut().report(&name);
            }
            return iced::exit();
        }
        _ => {}
    }
    Task::none()
}

fn view(app: &App) -> Element<'_, Message> {
    let Some(dpi) = app.dpi else { return iced::widget::space().into() };
    let terminal = view::Terminal {
        session: &app.session,
        stats: &app.stats,
        font: app.font.clone(),
        size: app.text,
        dpi,
    };
    container(terminal).padding(6).into()
}
