//! Step 1 of AIDE: can Iced draw the timeline smoothly without a graphics card?

mod bench;
mod camera;
mod history;
mod paint;
mod scene;
mod timeline;

use iced::widget::{column, container, row, text};
use iced::{Border, Color, Element, Fill, Font, Size, Task, Theme, window};
use timeline::{Method, Timeline};

const USAGE: &str = "\
timeline-test [REPO] [--bench] [--tiles] [--size WIDTHxHEIGHT] [--look ALONG,SCALE]

  REPO      a Git repository (default: the current folder)
  --bench   run the scripted measurement, print the results and exit
  --tiles   reuse finished pieces instead of drawing every shape on every frame
  --size    window size, 1920x1080 by default
  --look    where to start: 0 to 1 along the history, and pixels per step (1,12)

Drag to move, up or down to change branch, wheel to zoom. Arrow keys, + and - also work.";

struct App {
    history: history::History,
    method: Method,
    bench: bool,
    dpi: f32,
    look: (f64, f64),
}

#[derive(Debug, Clone)]
enum Message {
    Opened(window::Id),
    Scale(f32),
}

fn main() -> iced::Result {
    let (mut repo, mut size) = (String::from("."), Size::new(1920.0, 1080.0));
    let (mut method, mut bench) = (Method::Canvas, false);
    let mut look = (1.0, 12.0);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bench" => bench = true,
            "--tiles" => method = Method::Tiles,
            "--size" => {
                let parsed = args.next().and_then(|v| {
                    let (w, h) = v.split_once('x')?;
                    Some(Size::new(w.parse().ok()?, h.parse().ok()?))
                });
                size = parsed.unwrap_or_else(|| fail("--size needs a value like 1920x1080"));
            }
            "--look" => {
                let parsed = args.next().and_then(|v| {
                    let (along, scale) = v.split_once(',')?;
                    Some((along.parse().ok()?, scale.parse().ok()?))
                });
                look = parsed.unwrap_or_else(|| fail("--look needs a value like 0.5,12"));
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other if other.starts_with('-') => fail(&format!("unknown option {other}\n\n{USAGE}")),
            other => repo = other.to_owned(),
        }
    }
    let history = history::load(&repo).unwrap_or_else(|e| fail(&format!("{repo}: {e}")));
    let start = std::cell::RefCell::new(Some(App { history, method, bench, dpi: 1.0, look }));

    iced::application(
        move || (start.borrow_mut().take().expect("started once"), Task::none()),
        update,
        view,
    )
    .title("Timeline test")
    .theme(|_: &App| Theme::Dark)
    .style(|_, _| iced::theme::Style {
        background_color: Color::from_rgb8(8, 9, 15),
        text_color: Color::from_rgb8(214, 218, 234),
        icon_color: Color::from_rgb8(214, 218, 234),
    })
    .subscription(|_| window::open_events().map(Message::Opened))
    .window_size(size)
    .run()
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Opened(id) => window::scale_factor(id).map(Message::Scale),
        Message::Scale(dpi) => {
            app.dpi = dpi;
            Task::none()
        }
    }
}

/// Still stand-ins for the agents, so the timeline is measured inside a realistic window.
fn view(app: &App) -> Element<'_, Message> {
    let pane = |name| {
        let lines = "  reading src/main.rs, then running the tests again\n".repeat(16);
        container(text(format!("{name}\n\n{lines}")).font(Font::MONOSPACE).size(13))
            .padding(12)
            .width(Fill)
            .height(Fill)
            .clip(true)
            .style(|_| container::Style {
                border: Border {
                    color: Color::from_rgb8(44, 52, 84),
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            })
    };
    let timeline = Timeline {
        history: &app.history,
        method: app.method,
        bench: app.bench,
        dpi: app.dpi,
        look: app.look,
    };
    column![
        row![pane("1 Alpha"), pane("2 Bravo")].spacing(6),
        row![pane("3 Charlie"), pane("4 Delta")].spacing(6),
        Element::from(timeline),
    ]
    .spacing(6)
    .padding(6)
    .into()
}
