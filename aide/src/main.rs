//! AIDE: directs up to four Claude Code agents, each in its own copy of a Git project.

mod agent;
mod board;
mod charts;
mod claim;
mod code_rain;
mod commands;
mod crew;
mod dialog;
mod docs;
mod facts;
mod fonts;
mod frame;
mod github;
mod graphs;
mod hotkeys;
mod glow;
mod icon;
mod images;
mod images_page;
mod in_use;
mod instance;
mod keys;
mod look;
mod master;
mod merge;
mod notify;
mod order;
mod places;
mod press;
mod project;
mod review;
mod says;
mod scene;
mod screen;
mod settings_page;
mod workspace;

use glow::Ring;
use images_page::Gallery;
mod steps;
mod style;
mod team;
mod timeline;
mod tray;
mod trust;
mod ui;
mod usage;

use iced::advanced::image::Handle;
use iced::keyboard::{
    Modifiers,
    key::{Code, Physical},
};
use iced::widget::{Id, column, container, mouse_area, operation, row, scrollable, space, stack, text, text_input};
use iced::{Background, Border, Color, Element, Length, Rectangle, Size, Subscription, Task, Theme};
use iced::{clipboard, event, window};
use agent::{State, Work};
use board::Board;
use facts::{Graph, Specs};
use graphs::Picker;
use keys::{Act, Combo};
use scene::Weather;
use look::{Area, Backdrop, Change, Settings};
use order::{Order, To};
use master::{About, Job, News, Said, Seen};
use places::{Extras, Page, Places};
use project::Project;
use screen::Spot;
use settings_page::{Draft, Slide};
use workspace::Space;
use steps::{Coming, Follower, Step, Tested};
use team::Team;
use style::Look;
use ui::Kind;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use terminal::editor;
use terminal::measure::{self, Stats};
use terminal::session::Event;
use terminal::{Reply, Session, Terminal};
use timeline::history::{self, History};
use usage::{Meter, Plan, Usage};

const USAGE: &str = "\
aide [OPTIONS] [FOLDER] [-- PROGRAM [ARGUMENTS...]]

Opens the Git project in FOLDER (default: here) with four agents, or the ones that were open last time.
Agents run claude, or PROGRAM, and keep running when the window closes. Each works in its own copy
of the project, on its own branch, which has your name and the agent's, such as sam/alpha.

  --agents N        open the first N agents, and any still running
  --settings FILE   default: ~/.config/aide/settings.toml. Next to it, graphs.toml describes the
                    graphs, and the folder styles has styles of your own
  --font NAME       a fixed-width font (default: as in the settings, or the system's)
  --text POINTS     text size (default: as in the settings, or 13)
  --size WxH        window size, like 1600x1000. Else it is as it was last time
  --version         print the version and exit
  --install-icon    give the app its icon in the taskbar, for this user, and exit
  --bench NAME      measure four terminals and exit: agent, tui, flood or typing

Alt+1 to Alt+4      go to an agent, or open it. Again: full screen, and back
Alt+Plus, Alt+Minus add or remove an agent, from 1 to 4. A removed one keeps its conversation
Alt+G               the graphs, and back. 1 to 9 choose one, 0 brings the first ones back
Alt+Up              go to the master prompt
Alt+Backspace       stop all agents. Their work is kept
Ctrl+~              every key, written over the part it belongs to
Alt+R               show or hide the roadmap and changelog
Alt+Left, Alt+Right the first workspace, and a second one for another project or four more agents.
                    It asks for its project, and is gone again if you leave it without an agent
Alt+Down            go to the timeline. Again: full screen, and back. Arrows move, + and - zoom,
                    End goes back to Now
Escape              from the prompt, timeline or graphs back to the agent

In the prompt, \"Bravo: use CSV instead\" or \"tell bravo to use CSV\" goes to Bravo, and \"all: ...\" to
everyone, just as you wrote it. Tab picks an agent without a name. These commands also run at once:
stop, open, full, changes, accept, discard, clear, compact, run all tests, fix tests, build, commit,
review, update docs, status, continue, graphs, settings, roadmap, keys. Add a name or \"all\", such as
\"compact all\".

Everything else is read by Claude, which decides who gets what. That counts toward your Claude plan. The
settings can change its model or turn it off. Then such lines go to a free agent.";

const STRIP: f32 = 30.0;
const PROMPT: &str = "prompt";
/// How often, and how many times, a new agent is looked at for a question about resuming: about a minute.
const LOOK: Duration = Duration::from_millis(800);
const LOOKS: u8 = 75;
const NOTHING: &str = "Nothing to stop";

enum Corner {
    Empty,
    Opening,
    Open {
        session: Box<Session>,
        title: String,
        run: u32,
    },
}

/// How a message to an agent gets there. Enter follows only once the text shows up on its screen:
/// if it is asking something instead, Enter would answer that.
#[derive(Debug, Clone)]
struct Delivery {
    to: usize,
    run: u32,
    /// The start of the message and its end, and how often each was on the screen before.
    look_for: [String; 2],
    before: [usize; 2],
    tries: u32,
}

/// A background at one size, in real pixels.
type Wanted = (Backdrop, (u32, u32));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Hint {
    Compact,
    Test,
    Changes,
}

/// "Bravo's work", or "your work" to agent 1.
fn theirs(i: usize) -> String {
    if i == crew::LEAD { "your work".into() } else { format!("{}'s work", agent::name(i)) }
}

type TrayIcon = (std::sync::mpsc::Sender<Vec<tray::Line>>, Vec<tray::Line>);

/// How many rows of the roadmap the timeline shows as still to come.
const NEXT: usize = 4;

struct App {
    /// Its agents are being ended.
    quitting: bool,
    /// The workspace on show, and the other one if it was used.
    here: Space,
    other: Option<Box<Space>>,
    serials: u32,
    /// Handling news for the one that is not on show, so nothing is painted or focused.
    behind: bool,
    program: Vec<String>,
    /// How many agents to open once a project is chosen, if the command line said so.
    wanted: Option<usize>,
    /// Counts openings, so that late news about an ended agent is not taken for the next one's.
    runs: u32,
    spot: Spot,
    plan: Plan,
    extras: Extras,
    gallery: Gallery,
    specs: Arc<Specs>,
    sheet: Option<Arc<charts::Page>>,
    /// What is behind the graphs, and whether the next one is on its way.
    scenery: Option<(scene::Wanted, Handle)>,
    painting_scene: bool,
    weather: Weather,
    /// Pictures of the scene so far, and whether the wait for the next one runs.
    breeze: (u32, bool),
    sheets: u32,
    painting_sheet: bool,
    picker: Option<Picker>,
    keys: bool,
    overlay: RefCell<Option<(Size, f32, Vec<hotkeys::Label>, Handle)>>,
    /// The names of those chosen for places 1 to 9, where that is not the default.
    picks: [Option<String>; 9],
    /// None if Claude Code is not installed.
    master: Option<std::sync::mpsc::Sender<Job>>,
    version: u32,
    size: Size,
    /// It was made to fit the screen, or its size was asked for.
    fits: bool,
    /// Known shortly after the window opens. Nothing is shown or started before.
    dpi: Option<f32>,
    /// From the command line, which goes before the settings.
    font: Option<String>,
    text: Option<f32>,
    settings_file: PathBuf,
    settings: Settings,
    /// Takes what is changed on the settings page, once there is a project.
    changes: Option<std::sync::mpsc::Sender<Vec<Change>>>,
    draft: Draft,
    teams: Vec<Team>,
    /// The agent style in use.
    /// The agent style of each workspace.
    teams_on: [Team; 2],
    /// The context shows in tokens instead of percent, and whether it is being switched.
    in_tokens: bool,
    switching: bool,
    looks: Vec<Look>,
    look: Look,
    theme: Theme,
    painted: HashMap<Area, (Wanted, Option<Handle>)>,
    painting: HashSet<Area>,
    /// None while it is only in the tray.
    window: Option<window::Id>,
    focused: bool,
    /// What the tray icon says, and where to send what it should say next.
    tray: Option<TrayIcon>,
    /// The desktop shows it, so the window may go.
    in_tray: bool,
    /// Where to send what the desktop should tell the user.
    notes: Option<std::sync::mpsc::Sender<notify::Note>>,
    maximized: bool,
    /// The size it has when it is not maximized.
    normal: Size,
    /// A new size waits to be written down.
    settling: Option<Size>,
    /// It opens like this again. Not if its size was asked for.
    shape: Option<frame::Shape>,
    /// The window has no title bar of the desktop's.
    own_frame: bool,
    stats: RefCell<Stats>,
    bench: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    /// News for one workspace, by its serial number.
    In(u32, Box<Message>),
    Tray(tray::Act),
    Visit(usize),
    /// Typed on the page that asks for a project.
    Folder(String),
    /// Opens a project from the list there. Without a number, the one that is marked.
    Open(Option<usize>),
    Chosen(Result<Project, String>, Option<usize>),
    /// Whether a pasted line names a folder, and its project.
    Offered(String, Option<Result<Project, String>>),
    Moving(Result<Project, String>),
    Window(window::Id, window::Event),
    Scale(f32),
    Frame(frame::Act),
    Maximized(bool),
    /// The size did not change for a moment, or did.
    Settled,
    Shaped(bool),
    /// Which agents to open, and which only once the project is trusted.
    Found(Result<(Vec<usize>, Vec<usize>), String>),
    Trusted,
    Ready(usize, Result<Vec<String>, String>),
    Terminal(usize, u32, Event),
    Focus(usize),
    Key(Physical),
    Act(Act),
    Spot(Spot),
    Prompt(String),
    Submit,
    Master(News),
    Heard(News),
    Crew(crew::Call),
    Give(Order),
    Full(usize),
    ReallyDiscard(usize),
    Keep,
    Accepted(usize, Result<(), String>),
    Discarded(usize, Result<String, String>),
    /// A diff to look at.
    Changes(usize, Result<String, String>),
    /// The same after the agent did more.
    Fresh(usize, Result<String, String>),
    GitHub(github::News),
    Pulled(usize, Result<String, String>),
    Browse(String),
    Review(usize, review::On, bool),
    Comment(usize, String),
    KeepComment,
    SendComments(Option<usize>),
    Deliver(Delivery),
    /// Agent, run and how often it was answered.
    Resume(usize, u32, u8),
    /// Agent, run and key: what the user chose at the usage limit in another agent.
    Limit(usize, u32, String),
    States([State; 4]),
    Usage(Box<Usage>),
    Plan(Plan),
    Board(Board),
    Steps([Vec<Step>; 4], [Coming; 4], [String; 4]),
    Using([Vec<String>; 4]),
    Says([Option<says::Says>; 4]),
    /// A file on an agent's screen was clicked.
    ShowFile(PathBuf, Option<u32>),
    Setup(String),
    Editor(String),
    /// Every agent was ended, so that AIDE can go too.
    Ended(Result<(), String>),
    Counted(HashMap<String, Graph>, usize),
    Scenery(scene::Wanted, Handle),
    Breeze,
    /// The list for this place, or the first nine again for 0.
    Pick(usize),
    ClosePicker,
    Choose(usize),
    Sheet(Arc<charts::Page>),
    CloseKeys,
    Remembered(Extras, [Option<String>; 9]),
    Moved,
    History(Result<Arc<History>, String>),
    Look(usize),
    Work(usize, Result<Work, String>),
    Loaded(Box<Loaded>),
    Change(Vec<Change>),
    Name(usize, String),
    Hex(usize, String),
    /// Shows the background of this part on the settings page.
    Ground(Area),
    /// A path, and whether it is all of it.
    GroundImage(String, bool),
    GroundHex(String),
    PickFolder,
    FolderPicked(Result<Option<PathBuf>, String>),
    /// The screen's size, if it is known yet, and how often that was asked.
    Screen(Option<Size>, u32),
    Images(images_page::Act),
    PickImage,
    ImagePicked(Area, Result<Option<PathBuf>, String>),
    /// A slider moves, and is let go.
    Slide(Slide, f32),
    Slid(Slide),
    Capture(Act),
    Captured(Physical, Modifiers),
    /// Back to the agent style's name and color.
    UndoAgent(usize),
    /// Shows the agents of this workspace on the settings page.
    AgentsOf(usize),
    TeamName(String),
    SaveTeam,
    TeamSaved(Result<String, String>),
    Switch,
    OwnStyle,
    OwnStyleMade(Result<String, String>),
    OpenFile(&'static str),
    Said(String),
    Painted(Area, Wanted, Result<Handle, String>),
    Type,
    Idle,
}

/// The window's size where there is room for it.
const USUAL: Size = Size::new(1600.0, 1000.0);

struct Options {
    /// None for the one it is started in.
    folder: Option<PathBuf>,
    program: Vec<String>,
    agents: Option<usize>,
    settings: Option<PathBuf>,
    font: Option<String>,
    text: Option<f32>,
    size: Option<Size>,
    bench: Option<String>,
}

fn options() -> Result<Options, String> {
    let mut o = Options {
        folder: None,
        program: Vec::new(),
        agents: None,
        settings: None,
        font: None,
        text: None,
        size: None,
        bench: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--agents" => {
                let n = value()?.parse().ok().filter(|n| (1..=4).contains(n));
                o.agents = Some(n.ok_or("--agents needs a number from 1 to 4")?);
            }
            "--settings" => o.settings = Some(value()?.into()),
            "--font" => o.font = Some(value()?),
            "--text" => {
                let points = value()?.parse().ok().filter(|v| (4.0..=100.0).contains(v));
                o.text = Some(points.ok_or("--text needs a size from 4 to 100")?);
            }
            "--size" => {
                let v = value()?;
                let parsed = v
                    .split_once('x')
                    .and_then(|(w, h)| Some(Size::new(w.parse().ok()?, h.parse().ok()?)));
                o.size = Some(parsed.ok_or("--size needs a value like 1600x1000")?);
            }
            "--bench" => o.bench = Some(value()?),
            "--version" => {
                println!("aide {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--install-icon" => {
                icon::install()?.iter().for_each(|file| println!("{}", file.display()));
                std::process::exit(0);
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "--" => o.program = args.by_ref().collect(),
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}\n\n{USAGE}")),
            _ => o.folder = Some(arg.into()),
        }
    }
    Ok(o)
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

/// Where the usual settings file is.
fn settings_path() -> Result<PathBuf, String> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let config = config.or_else(|| Some(std::env::home_dir()?.join(".config")));
    Ok(config.ok_or("could not find your home folder")?.join("aide/settings.toml"))
}

/// The same, made with everything in it switched off if there is none.
fn settings_file() -> Result<PathBuf, String> {
    let file = settings_path()?;
    let folder = file.parent().unwrap_or(Path::new("")).to_owned();
    if !file.exists() {
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&file, look::EXAMPLE))
            .map_err(|e| format!("could not write {}: {e}", file.display()))?;
    }
    write_graphs(&folder)?;
    Ok(file)
}

/// Puts the file that describes the graphs in the folder with the settings, if it has none.
fn write_graphs(folder: &Path) -> Result<(), String> {
    let file = folder.join("graphs.toml");
    if file.exists() {
        return Ok(());
    }
    std::fs::write(&file, facts::FILE).map_err(|e| format!("could not write {}: {e}", file.display()))
}

fn main() -> iced::Result {
    let args: Vec<_> = std::env::args().collect();
    // Git runs this while work is accepted: see `Project::accept`.
    if let [_, flag, base, ours, theirs] = &args[..]
        && flag == merge::FLAG
    {
        std::process::exit(if merge::files(base, ours, theirs) { 0 } else { 1 });
    }
    if let Some(code) = claim::run(&args[1..]) {
        std::process::exit(code);
    }
    if let Some(code) = crew::run(&args[1..]).or_else(|| in_use::run(&args[1..])) {
        std::process::exit(code);
    }
    if let [_, flag, what] = &args[..]
        && flag == "--play"
    {
        measure::play(what).unwrap_or_else(|e| fail(&e.to_string()));
        return Ok(());
    }
    terminal::prepare();
    fonts::load();
    let o = options().unwrap_or_else(|e| fail(&e));
    let folder = o.folder.clone().unwrap_or(".".into());
    let mut project = match &o.bench {
        Some(_) => None,
        None if o.folder.is_none() => Project::find(&folder).ok(),
        None => Some(Project::find(&folder).unwrap_or_else(|e| fail(&e)).continued()),
    };
    // Measuring shows a history too, if there is one.
    let history = o.bench.as_ref().and_then(|_| {
        let project = Project::find(&folder).ok()?;
        history::load(&project, [true; 4]).ok().map(Arc::new)
    });
    let file = o.settings.map_or_else(settings_file, Ok).unwrap_or_else(|e| fail(&e));
    let loaded = Loaded::from(&file);
    let settings = loaded.settings.clone().unwrap_or_default();

    let own_frame = !settings.system_frame;
    let agents = o.agents;
    let mut here = Space::new(0, 0);
    if o.folder.is_none()
        && let Some(project) = project.take()
    {
        // Started from a menu, it is in the home folder, which nobody means.
        let meant = !std::env::home_dir().is_some_and(|home| home.starts_with(project.root()));
        here.start.current = Some(project.root().to_owned()).filter(|_| meant);
    }
    if let Some(project) = &project
        && instance::show(project)
    {
        println!("{} is open already", project.name);
        return Ok(());
    }
    // From a menu, that is what is already open, also in the tray.
    if o.folder.is_none() && o.bench.is_none() {
        let there = match here.start.current.as_ref().and_then(|f| Project::find(f).ok()) {
            Some(project) => instance::show(&project),
            None => instance::show_any(),
        };
        if there {
            println!("AIDE is open already");
            return Ok(());
        }
    }

    if project.is_none() {
        here.start = workspace::Start::new(here.start.current.take(), None);
    }
    let asks = project.is_none() && o.bench.is_none();
    (here.project, here.commits, here.history) = (project, history.clone(), history);
    let own_size = o.size.is_none() && o.bench.is_none();
    let shape = own_size.then(|| frame::Shape::load().unwrap_or(frame::Shape { size: USUAL, maximized: false }));
    let size = o.size.or(shape.map(|s| s.size)).unwrap_or(USUAL);
    let mut app = App {
        quitting: false,
        here,
        other: None,
        serials: 0,
        behind: false,
        program: o.program,
        wanted: agents.filter(|_| asks),
        runs: 0,
        spot: if asks { Spot::Start } else { Spot::Agent },
        plan: Plan::default(),
        extras: Extras::default(),
        gallery: Gallery::default(),
        specs: Arc::default(),
        sheet: None,
        sheets: 0,
        painting_sheet: false,
        picker: None,
        keys: false,
        overlay: RefCell::new(None),
        picks: Default::default(),
        master: None,
        version: 0,
        size,
        fits: o.size.is_some() || o.bench.is_some(),
        dpi: None,
        font: o.font,
        text: o.text,
        settings_file: file,
        settings,
        changes: None,
        draft: Draft::default(),
        teams: Vec::new(),
        teams_on: [Team::usual(), Team::usual()],
        in_tokens: false,
        switching: false,
        look: loaded.looks[0].clone(),
        looks: Vec::new(),
        theme: Theme::Dark,
        painted: HashMap::new(),
        painting: HashSet::new(),
        window: None,
        focused: false,
        scenery: None,
        painting_scene: false,
        weather: Weather::default(),
        breeze: (0, false),
        tray: None,
        notes: None,
        in_tray: false,
        maximized: shape.is_some_and(|s| s.maximized),
        normal: size,
        settling: None,
        shape,
        own_frame,
        stats: RefCell::new(Stats::new(o.bench.is_some())),
        bench: o.bench,
    };
    // The window is not there yet, so it has nothing to do for it.
    let _ = app.wear(loaded);
    let start = RefCell::new(Some(app));
    // One that goes on without a window.
    iced::daemon(
        move || {
            let mut app = start.borrow_mut().take().expect("started once");
            let begin = app.begin(agents);
            (app, begin)
        },
        App::update,
        App::view_window,
    )
    .title(|app: &App, _: window::Id| match &app.here.project {
        Some(p) => format!("{} – AIDE", p.name),
        None => "AIDE".into(),
    })
    .theme(|app: &App, _: window::Id| app.theme.clone())
    .style(|app: &App, _| {
        iced::theme::Style {
            background_color: app.settings.clear(),
            text_color: style::ink(),
            icon_color: style::ink(),
        }
    })
    .subscription(|_| App::events())
    .run()
}

/// Whether the desktop runs on Wayland, not X11. This is how the window library picks between the two.
fn wayland() -> bool {
    ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
}

/// Why the desktop cannot blur what is behind the window.
fn no_blur() -> Option<&'static str> {
    match std::env::var("XDG_CURRENT_DESKTOP") {
        Ok(desktop) if desktop.to_uppercase().contains("GNOME") => Some("Not supported by GNOME"),
        _ if !wayland() => Some("Not supported on X11"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct Loaded {
    settings: Result<Settings, String>,
    looks: Vec<Look>,
    teams: Vec<Team>,
    specs: Result<Specs, String>,
    wrong: Vec<String>,
}

impl Loaded {
    fn from(file: &Path) -> Self {
        let folder = file.parent().unwrap_or(Path::new(""));
        let settings = Settings::load(file);
        let (looks, mut wrong) = style::load(&folder.join("styles"));
        let (teams, bad) = team::load(&folder.join("agents"));
        wrong.extend(bad);
        let specs = match std::fs::read_to_string(folder.join("graphs.toml")) {
            Ok(text) => Specs::parse(&text),
            Err(_) => Ok(Specs::default()),
        };
        Self { settings, looks, teams, specs, wrong }
    }

    fn stamp(file: &Path) -> Vec<(PathBuf, Option<std::time::SystemTime>)> {
        let folder = file.parent().unwrap_or(Path::new(""));
        let styles = ["styles", "agents"].into_iter().flat_map(|f| std::fs::read_dir(folder.join(f))).flatten().flatten().map(|e| e.path());
        let mut files: Vec<_> = styles.chain([file.to_owned(), folder.join("graphs.toml")]).collect();
        files.sort();
        let time = |f: &PathBuf| std::fs::metadata(f).and_then(|m| m.modified()).ok();
        files.into_iter().map(|f| (f.clone(), time(&f))).collect()
    }
}

/// Watches a project's agents, documents and branches for as long as `on`. Nothing is said, and so
/// nothing drawn, until one of them changes.
fn watch(project: &Project, on: impl Fn() -> bool, tell: impl Fn(Message)) {
    let (mut states, mut usage, mut branches) = (Default::default(), Usage::default(), 0);
    let mut documents = None;
    let mut using = Default::default();
    let mut followers: [Follower; 4] = Default::default();
    let mut records: [Option<String>; 4] = Default::default();
    let mut says = Default::default();
    while on() {
        // Before the states, because what an agent says goes with its stopping.
        let now = std::array::from_fn(|i| says::of(project, &project.agent(i)));
        if now != says {
            says = now.clone();
            tell(Message::Says(now));
        }
        let now = project.states();
        if now != states {
            states = now;
            tell(Message::States(now));
        }
        let now = in_use::all(project);
        if now != using {
            using = now.clone();
            tell(Message::Using(now));
        }
        let now = project.usage();
        if now != usage {
            usage = now.clone();
            tell(Message::Usage(now.into()));
        }
        let mut moved = false;
        for (i, (follower, session)) in followers.iter_mut().zip(&usage.sessions).enumerate() {
            if records[i].as_ref() != Some(&session.record) {
                // Those read before have nothing new, which is quickly seen.
                for old in project.records(i, &session.record) {
                    moved |= follower.follow(&old);
                }
                records[i] = Some(session.record.clone());
            }
            moved |= follower.follow(&session.record);
        }
        if moved {
            tell(Message::Steps(std::array::from_fn(|i| followers[i].steps.clone()), std::array::from_fn(|i| followers[i].coming()), std::array::from_fn(|i| followers[i].said.clone())));
        }
        let (now, refs) = (project.documents(), project.stamp());
        // Claims are refs too.
        if documents != Some(now) || refs != branches {
            documents = Some(now);
            tell(Message::Board(Board::load(project)));
        }
        if refs != branches {
            branches = refs;
            tell(Message::Moved);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Compares the claims with the Git server now and then, for as long as `tell` is heard. A server that
/// cannot be reached is left alone for a while, and mentioned once.
fn keep_shared(project: &Project, asked: &std::sync::mpsc::Receiver<()>, tell: impl Fn(String) -> bool) {
    let mut last = None;
    loop {
        let mode = claim::mode();
        claim::settle(project, mode);
        let result = if mode == claim::Mode::Shared { claim::sync(project) } else { Ok(None) };
        let wait = if result.is_ok() { 60 } else { 600 };
        let news = result.unwrap_or_else(|why| Some(format!("Roadmap claims are not shared: {why}")));
        if news != last && news.as_ref().is_some_and(|words| !tell(words.clone())) {
            return;
        }
        last = news;
        if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = asked.recv_timeout(Duration::from_secs(wait)) {
            return;
        }
        // One time is enough for several at once.
        while asked.try_recv().is_ok() {}
    }
}

impl Message {
    /// Marks what is only for the workspace with this serial number.
    fn within(self, serial: u32) -> Self {
        use Message::*;
        match self {
            Found(..) | Trusted | Ready(..) | Terminal(..) | Resume(..) | Limit(..) | Accepted(..) | Discarded(..) | Changes(..) | Fresh(..) | Using(..) | Says(..) | GitHub(..) | Pulled(..) | Deliver(..) | States(..) | Usage(..)
            | Board(..) | Steps(..) | Counted(..) | Moved | History(..) | Look(..) | Work(..) | Chosen(..) | Crew(..) | Offered(..) | Moving(..) => In(serial, Box::new(self)),
            other => other,
        }
    }
}

/// Runs slow work off the drawing thread.
fn away<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(T) -> Message + Send + Sync + 'static,
) -> Task<Message> {
    Task::perform(async move { work() }, done)
}

/// A smaller size for a window that has no room on the screen beside the desktop's panels.
fn fitting(size: Size, screen: Size) -> Option<Size> {
    let most = Size::new(screen.width * 0.95, screen.height - 80.0);
    (size.width > most.width || size.height > most.height).then(|| Size::new(size.width.min(most.width), size.height.min(most.height)))
}

/// Waits without holding up one of the few threads that slow work shares.
fn later(wait: Duration, message: Message) -> Task<Message> {
    let (tx, rx) = iced::futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        std::thread::sleep(wait);
        let _ = tx.unbounded_send(message);
    });
    Task::run(rx, |m| m)
}

const ESCAPE: Physical = Physical::Code(Code::Escape);
const UP: Physical = Physical::Code(Code::ArrowUp);
const DOWN: Physical = Physical::Code(Code::ArrowDown);
const ENTER: Physical = Physical::Code(Code::Enter);
const PAGE_UP: Physical = Physical::Code(Code::PageUp);
const PAGE_DOWN: Physical = Physical::Code(Code::PageDown);
const TAB: Physical = Physical::Code(Code::Tab);
const LEFT: Physical = Physical::Code(Code::ArrowLeft);

fn digit(key: &Physical) -> Option<usize> {
    use Code::*;
    let digits = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    digits.iter().position(|d| *key == Physical::Code(*d))
}

fn view_file() -> Result<PathBuf, String> {
    Ok(terminal::keep::account_file()?.with_file_name("view"))
}

/// The keys that work everywhere, also while typing in an agent.
fn reserved(key: &Physical, mods: Modifiers) -> bool {
    keys::now().act(key, mods).is_some()
}

/// The keys the app takes, given what has the focus.
fn app_key(spot: Spot, key: &Physical, mods: Modifiers) -> Option<Message> {
    if spot == Spot::Capture {
        return (!screen::is_modifier(key)).then_some(Message::Captured(*key, mods));
    }
    if let Some(act) = keys::now().act(key, mods) {
        return Some(Message::Act(act));
    }
    if spot == Spot::Review && *key == ENTER && mods == Modifiers::CTRL {
        return Some(Message::SendComments(None));
    }
    if spot == Spot::Images && *key == Physical::Code(Code::KeyV) && mods == Modifiers::CTRL {
        return Some(Message::Images(images_page::Act::Paste));
    }
    if !mods.is_empty() {
        return None;
    }
    if let Some(n) = digit(key).filter(|_| matches!(spot, Spot::Graphs | Spot::Picker)) {
        return Some(Message::Pick(n));
    }
    let takes = match spot {
        Spot::Agent | Spot::Capture => false,
        Spot::Graphs => matches!(*key, ESCAPE | LEFT),
        Spot::Picker => matches!(*key, ESCAPE | UP | DOWN | ENTER),
        Spot::Review => matches!(*key, ESCAPE | UP | DOWN | TAB | PAGE_UP | PAGE_DOWN),
        Spot::Start => matches!(*key, ESCAPE | UP | DOWN),
        Spot::Prompt => matches!(*key, ESCAPE | TAB | UP),
        Spot::Timeline | Spot::Settings => *key == ESCAPE,
        Spot::Images => matches!(*key, ESCAPE | UP | DOWN | LEFT | ENTER | Physical::Code(Code::ArrowRight | Code::Delete | Code::Backspace | Code::NumpadEnter)),
        Spot::Sending => matches!(*key, ESCAPE | UP | DOWN | LEFT | ENTER | Physical::Code(Code::ArrowRight | Code::NumpadEnter)),
        Spot::Asking => matches!(*key, ESCAPE | TAB | ENTER | Physical::Code(Code::NumpadEnter)),
    };
    takes.then_some(Message::Key(*key))
}

impl App {
    fn begin(&mut self, agents: Option<usize>) -> Task<Message> {
        let window = self.open_window();
        Task::batch([window, self.begin_work(agents)])
    }

    /// Claude Code may be installed only after the first start.
    fn start_master(&mut self) -> Task<Message> {
        if self.master.is_some() || !master::installed() {
            return Task::none();
        }
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        self.master = Some(master::start(move |news| drop(tx.unbounded_send(Message::Master(news)))));
        Task::run(rx, |m| m)
    }

    fn open_window(&mut self) -> Task<Message> {
        self.own_frame = !self.settings.system_frame;
        let (id, open) = window::open(window::Settings {
            size: self.normal,
            maximized: self.maximized,
            decorations: !self.own_frame,
            // Always, so that opacity can be changed while it is open.
            transparent: true,
            blur: self.settings.blur,
            icon: icon::icon(),
            platform_specific: window::settings::PlatformSpecific {
                application_id: icon::APP.into(),
                ..Default::default()
            },
            exit_on_close_request: false,
            ..Default::default()
        });
        self.window = Some(id);
        open.discard()
    }

    fn settle_size(&mut self) -> Task<Message> {
        self.settling = Some(self.size);
        later(Duration::from_millis(500), Message::Settled)
    }

    /// Writes down the size for the next start, if it is another one.
    fn keep_shape(&mut self) -> Option<std::thread::JoinHandle<()>> {
        if !self.maximized {
            self.normal = self.size;
        }
        let now = frame::Shape { size: self.normal, maximized: self.maximized };
        let before = self.shape.as_mut().filter(|s| **s != now)?;
        *before = now;
        Some(std::thread::spawn(move || now.save()))
    }

    /// The window goes, maybe right after it got another size.
    fn keep_shape_now(&mut self) {
        if self.settling.take().is_some()
            && let Some(saving) = self.keep_shape()
        {
            let _ = saving.join();
        }
    }

    /// Into the tray, or away if there is none. Agents keep running either way.
    fn close_window(&mut self) -> Task<Message> {
        if !self.in_tray || !self.settings.tray {
            self.keep_shape_now();
            return iced::exit();
        }
        self.hide()
    }

    fn hide(&mut self) -> Task<Message> {
        self.keep_shape_now();
        // Nothing is painted without it.
        self.dpi = None;
        (self.painted, self.sheet, self.scenery, self.focused) = (HashMap::new(), None, None, false);
        self.overlay.take();
        self.window.take().map_or_else(Task::none, window::close)
    }

    fn show_window(&mut self) -> Task<Message> {
        match self.window {
            None => self.open_window(),
            Some(_) if self.focused => Task::none(),
            // Wayland lets no window put itself on top, except a new one.
            Some(_) if wayland() => {
                self.keep_shape_now();
                let old = self.window.take().map_or_else(Task::none, window::close);
                self.dpi = None;
                Task::batch([self.open_window(), old])
            }
            Some(id) => Task::batch([window::minimize(id, false), window::gain_focus(id)]),
        }
    }

    /// Puts the icon in the tray or takes it out, and has it say what the agents are doing now.
    fn update_tray(&mut self) -> Task<Message> {
        // Without a project nothing runs, so there is nothing to come back to.
        let empty = self.here.project.is_none() && self.other.as_ref().is_none_or(|s| s.project.is_none());
        if !self.settings.tray || self.bench.is_some() || empty {
            self.tray = None;
            self.in_tray = false;
            return if self.window.is_none() { self.open_window() } else { Task::none() };
        }
        let mut lines = Vec::new();
        let mut spaces: Vec<&Space> = std::iter::once(&self.here).chain(self.other.as_deref()).collect();
        spaces.sort_by_key(|s| s.place);
        for s in spaces {
            let open = (0..4).filter(|&i| matches!(s.corners[i], Corner::Open { .. }));
            lines.extend(open.map(|i| tray::Line { at: (s.place, i), name: agent::name_in(s.place, i).into(), state: s.states[i] }));
        }
        let mut task = Task::none();
        let (to, last) = self.tray.get_or_insert_with(|| {
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            task = Task::run(rx, Message::Tray);
            (tray::start(move |act| drop(tx.unbounded_send(act))), Vec::new())
        });
        if *last != lines {
            last.clone_from(&lines);
            let _ = to.send(lines);
        }
        task
    }

    /// Has the desktop say that agent `i` needs the user or is done, unless they are looking at AIDE.
    fn notify(&mut self, i: usize, before: State) -> Task<Message> {
        let (state, at) = (self.here.states[i], (self.here.place, i));
        let words = match state {
            State::Waiting if before != State::Unknown => "needs you",
            // Agent 1 hears about those it gave work, and is done itself later.
            State::Finished if before.busy() && !self.here.led[i] => match &self.here.says[i] {
                Some(waits @ says::Says::Waits(..)) => &waits.words(),
                _ => "has finished",
            },
            _ => {
                self.close_note(at);
                return Task::none();
            }
        };
        self.show_note(at, format!("{} {words}", agent::name(i)), state == State::Waiting)
    }

    /// On the desktop, unless they are looking at AIDE.
    fn show_note(&mut self, at: notify::At, title: String, urgent: bool) -> Task<Message> {
        if self.focused || self.quitting || !self.settings.notifications || self.bench.is_some() {
            return Task::none();
        }
        let mut task = Task::none();
        let to = self.notes.get_or_insert_with(|| {
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            task = Task::run(rx, Message::Tray);
            notify::start(move |(place, i)| drop(tx.unbounded_send(tray::Act::Agent(place, i))))
        });
        let about = self.here.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let _ = to.send(notify::Note::Show { at, title, about, urgent });
        task
    }

    fn close_note(&self, at: notify::At) {
        if let Some(to) = &self.notes {
            let _ = to.send(notify::Note::Close(at));
        }
    }

    /// Has GitHub looked at soon.
    fn look_up(&self) {
        if let Some(ask) = &self.here.look_up {
            let _ = ask.send(());
        }
    }

    /// Takes over what GitHub says, and tells the user what changed.
    fn checked(&mut self, news: github::News) -> Task<Message> {
        use github::Checks;
        let old = std::mem::replace(&mut self.here.github, news);
        let mut said = Vec::new();
        for i in 0..4 {
            let (Some(now), Some(before)) = (&self.here.github.pulls[i], &old.pulls[i]) else { continue };
            let done = now.checks != before.checks && matches!(now.checks, Checks::Passed | Checks::Failed);
            if now.number == before.number && (done || now.merged && !before.merged) {
                said.push((i, format!("{}'s pull request {}", agent::name(i), now.words())));
            }
        }
        let newest = |n: &github::News| n.commits.iter().find(|c| c.checks != Checks::None).map(|c| (c.id.clone(), c.checks));
        if let (Some((id, Checks::Failed)), Some(before)) = (newest(&self.here.github), newest(&old))
            && before != (id, Checks::Failed)
        {
            said.push((4, "GitHub's checks failed on your branch".into()));
        }
        self.show_steps();
        let mut tasks = Vec::new();
        for (i, words) in said {
            self.here.notice = Some(words.clone());
            tasks.push(self.show_note((self.here.place, i), words, false));
        }
        Task::batch(tasks)
    }

    /// What was typed stays for the next time.
    fn close_review(&mut self, i: usize) -> Task<Message> {
        self.here.reviews[i].keep();
        self.here.reviews[i].open = false;
        if i == self.here.focus && matches!(self.spot, Spot::Agent | Spot::Review) { self.go(Spot::Agent) } else { Task::none() }
    }

    /// Opens a file from the copy of an agent, or the project's own if that agent has none. Without a name, the folder.
    fn show_file(&self, i: usize, name: String) -> Task<Message> {
        let Some(project) = self.here.project.clone() else { return Task::none() };
        let open = move || {
            let copy = project.place(i).ok().filter(|p| p.is_dir()).unwrap_or(project.root().to_owned());
            let (file, line) = if name.is_empty() { (copy, None) } else { in_use::find(&copy, &name)? };
            editor::open(&file, line)
        };
        away(open, |r| Message::Said(r.err().unwrap_or_default()))
    }

    fn tray_act(&mut self, act: tray::Act) -> Task<Message> {
        if self.quitting {
            return Task::none();
        }
        match act {
            tray::Act::There => self.in_tray = true,
            tray::Act::Gone => {
                self.in_tray = false;
                // There would be no way back to it.
                if self.window.is_none() {
                    return self.open_window();
                }
            }
            tray::Act::Click if self.window.is_some() && self.focused => return self.close_window(),
            tray::Act::Click | tray::Act::Show => return self.show_window(),
            tray::Act::Agent(place, i) => {
                let there = self.visit(place);
                // 4 for none of them.
                let focus = if i < 4 && self.is_open(i) { self.handle(Message::Focus(i)) } else { Task::none() };
                return Task::batch([there, focus, self.show_window()]);
            }
            tray::Act::StopAll => return self.stop_all(),
            tray::Act::Quit => return self.quit(),
        }
        Task::none()
    }

    fn begin_work(&mut self, agents: Option<usize>) -> Task<Message> {
        if let Some(name) = self.bench.clone() {
            return self.begin_bench(&name);
        }
        let mut tasks = Vec::new();
        if self.here.project.is_some() {
            tasks.push(self.enter(agents, self.agents_at_first(), None));
        }
        if self.program.is_empty() {
            tasks.push(away(Plan::ask, Message::Plan));
        }
        let remembered = || {
            let text = view_file().and_then(|f| std::fs::read_to_string(f).map_err(|e| e.to_string()));
            let text = text.unwrap_or_default();
            let mut words = text.split_whitespace();
            let extras = Extras { panel: words.next() != Some("-"), ..Extras::default() };
            let mut names = words.map(|w| Some(w.to_owned()).filter(|w| w != "-"));
            let picks: [Option<String>; 9] = std::array::from_fn(|_| names.next().flatten());
            (extras, picks)
        };
        tasks.push(self.start_master());
        tasks.push(away(remembered, |(extras, picks)| Message::Remembered(extras, picks)));
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            let Some(door) = instance::open_own() else { return };
            while !tx.is_closed() {
                door.listen(|said| {
                    (said == instance::SHOW).then(|| {
                        let _ = tx.unbounded_send(Message::Tray(tray::Act::Show));
                        "ok".into()
                    })
                });
            }
        });
        tasks.push(Task::run(rx, |m| m));

        // Watches the settings, and writes what is changed on their page.
        let file = self.settings_file.clone();
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let (changes, wanted) = std::sync::mpsc::channel::<Vec<Change>>();
        self.changes = Some(changes);
        std::thread::spawn(move || {
            let mut last = Loaded::stamp(&file);
            loop {
                // One after another, and they show at once.
                match wanted.recv_timeout(Duration::from_millis(500)) {
                    Ok(mut changes) => {
                        changes.extend(wanted.try_iter().flatten());
                        if let Err(why) = look::change(&file, &changes) {
                            let _ = tx.unbounded_send(Message::Said(why));
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => return,
                }
                let now = Loaded::stamp(&file);
                if now != last {
                    last = now;
                    if tx.unbounded_send(Message::Loaded(Loaded::from(&file).into())).is_err() {
                        return;
                    }
                }
            }
        });
        tasks.push(Task::run(rx, |m| m));
        Task::batch(tasks)
    }

    /// Opens the project of the workspace on show: `agents` of them and any still running, or else
    /// those that were open last time, or `usual` of them. And `also` this one.
    fn enter(&mut self, agents: Option<usize>, usual: usize, also: Option<usize>) -> Task<Message> {
        let (Some(project), place) = (self.here.project.clone(), self.here.place) else { return Task::none() };
        let mut tasks = Vec::new();
        in_use::note_place(&project);
        let (opened, asks) = (project.clone(), self.program.is_empty());
        let find = move || {
            let _ = workspace::used(place, opened.root());
            // Also starts shpool, so it comes first.
            let running = opened.running()?;
            let mut found = running.clone();
            match opened.remembered().filter(|_| agents.is_none()) {
                Some(open) => found = open,
                None => found.extend((0..agents.unwrap_or(usual)).filter(|i| !found.contains(i)).collect::<Vec<_>>()),
            }
            found.extend(also.filter(|i| !found.contains(i)));
            if !asks || trust::given(opened.root()) {
                return Ok((found, Vec::new()));
            }
            let alone = trust::is_home(opened.root());
            let (mut now, mut held): (Vec<_>, Vec<_>) = found.into_iter().partition(|i| running.contains(i));
            if now.is_empty() && !held.is_empty() {
                let first = also.and_then(|a| held.iter().position(|&i| i == a)).unwrap_or(0);
                now.push(held.remove(first));
            }
            Ok((now, if alone { Vec::new() } else { held }))
        };
        tasks.push(away(find, Message::Found));
        if self.program.is_empty() && trust::is_home(project.root()) {
            self.here.notice = Some("Only one agent opens in the home folder. Choose a project folder for more.".into());
        }

        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let (ask, asked) = std::sync::mpsc::channel();
        self.here.sync = Some(ask);
        let shares = project.clone();
        std::thread::spawn(move || keep_shared(&shares, &asked, |words| tx.unbounded_send(Message::Said(words)).is_ok()));
        tasks.push(Task::run(rx, |m| m));

        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let (ask, asked) = std::sync::mpsc::channel();
        self.here.look_up = Some(ask);
        let (looks, serial) = (project.clone(), self.here.serial);
        std::thread::spawn(move || github::follow(&looks, &asked, |news| tx.unbounded_send(Message::GitHub(news).within(serial)).is_ok()));
        tasks.push(Task::run(rx, |m| m));

        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let (alive, shown, news) = (Arc::downgrade(&self.here.alive), project.clone(), self.here.news.clone());
        std::thread::spawn(move || {
            let Some(door) = instance::open(&shown) else { return };
            while alive.strong_count() > 0 {
                door.listen(|said| {
                    if said == instance::SHOW {
                        let _ = tx.unbounded_send(Message::Tray(tray::Act::Agent(place, 4)));
                        return Some("ok".into());
                    }
                    let (answer, answered) = std::sync::mpsc::channel();
                    let call = crew::call(said, answer)?;
                    // Asked every second, so the window has nothing to do with it.
                    if call.ask == crew::Ask::News {
                        let news = std::mem::take(&mut *news.lock().unwrap_or_else(|e| e.into_inner()));
                        return Some(crew::answered(Ok(news.join("\n"))));
                    }
                    let _ = tx.unbounded_send(Message::Crew(call));
                    let done = answered.recv_timeout(Duration::from_secs(5));
                    Some(crew::answered(done.unwrap_or_else(|_| Err("AIDE did not answer in time.".into()))))
                });
            }
        });
        tasks.push(Task::run(rx, |m| m));

        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let alive = Arc::downgrade(&self.here.alive);
        std::thread::spawn(move || watch(&project, || alive.strong_count() > 0, |news| drop(tx.unbounded_send(news))));
        tasks.push(Task::run(rx, |m| m));
        Task::batch(tasks)
    }

    fn begin_bench(&mut self, name: &str) -> Task<Message> {
        let me = std::env::current_exe().unwrap_or_else(|e| fail(&e.to_string()));
        let program = match name {
            "typing" => vec!["cat".into()],
            _ => vec![me.to_string_lossy().into_owned(), "--play".into(), name.into()],
        };
        let mut tasks: Vec<_> = (0..4).map(|i| self.start(i, program.clone())).collect();
        if name == "typing" {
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

    fn events() -> Subscription<Message> {
        event::listen_with(|event, _, id| match event {
            iced::Event::Window(
                e @ (window::Event::Opened { .. }
                | window::Event::Resized(_)
                | window::Event::CloseRequested
                | window::Event::Closed
                | window::Event::Focused
                | window::Event::Unfocused
                | window::Event::Rescaled(_)),
            ) => Some(Message::Window(id, e)),
            _ => None,
        })
    }

    fn places(&self) -> Places {
        let open = std::array::from_fn(|i| matches!(self.here.corners[i], Corner::Open { .. }));
        let extras = match self.asks_project() && self.extras.page.is_none() {
            true => Extras { page: Some(Page::Start), panel: false, timeline: false, ..self.extras },
            false => self.extras,
        };
        places::arrange(self.size, open, self.here.full.then_some(self.here.focus), extras)
    }

    /// How many agents a new project starts with.
    fn agents_at_first(&self) -> usize {
        self.settings.agents.clamp(1, 4)
    }

    /// Whether this workspace has no project yet.
    fn asks_project(&self) -> bool {
        self.here.project.is_none() && self.bench.is_none()
    }

    fn is_open(&self, i: usize) -> bool {
        matches!(self.here.corners[i], Corner::Open { .. })
    }

    fn wait_for_trust(&self) -> Task<Message> {
        let Some(root) = self.here.project.as_ref().map(|p| p.root().to_owned()) else { return Task::none() };
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        let alive = Arc::downgrade(&self.here.alive);
        std::thread::spawn(move || {
            while alive.strong_count() > 0 {
                if trust::given(&root) {
                    let _ = tx.unbounded_send(Message::Trusted);
                    return;
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        });
        Task::run(rx, |m| m)
    }

    fn open(&mut self, i: usize) -> Task<Message> {
        let Some(project) = self.here.project.clone() else { return Task::none() };
        if !matches!(self.here.corners[i], Corner::Empty) {
            return Task::none();
        }
        self.here.corners[i] = Corner::Opening;
        let (program, resume) = (self.program.clone(), self.settings.resume);
        let setup = self.settings.setup.get(&project.root().display().to_string()).cloned();
        away(move || project.open(i, program, setup.as_deref(), resume), move |command| Message::Ready(i, command))
    }

    fn start(&mut self, i: usize, mut command: Vec<String>) -> Task<Message> {
        let name = command.remove(0);
        let (session, events) = Session::new(name, command, None);
        self.runs += 1;
        let run = self.runs;
        self.here.corners[i] = Corner::Open { session: session.into(), title: String::new(), run };
        let events = Task::run(events, move |e| Message::Terminal(i, run, e));
        if self.settings.resume { Task::batch([events, self.watch(i, run, LOOKS)]) } else { events }
    }

    /// News goes to the workspace it is about, and what comes of it goes back there.
    fn update(&mut self, message: Message) -> Task<Message> {
        let (serial, message) = match message {
            Message::In(serial, message) => (serial, *message),
            message => (self.here.serial, message),
        };
        // What was done can have put another workspace in its place.
        let (task, serial) = if serial == self.here.serial {
            (self.handle(message), self.here.serial)
        } else if let Some(mut other) = self.other.take_if(|o| o.serial == serial) {
            std::mem::swap(&mut self.here, &mut other);
            self.behind = true;
            let done = (agent::within(self.here.place, || self.handle(message)), self.here.serial);
            self.behind = false;
            std::mem::swap(&mut self.here, &mut other);
            // Its last agent may just have ended.
            self.other = Some(other).filter(|o| o.place == 0 || !o.is_unused());
            done
        } else {
            // It is not there any more.
            return Task::none();
        };
        let task = task.map(move |m| m.within(serial));
        Task::batch([task, self.update_tray()])
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::In(..) => return self.update(message),
            Message::Tray(act) => return self.tray_act(act),
            Message::Visit(place) => return self.visit(place),
            Message::Folder(typed) => {
                self.here.start = workspace::Start { typed, at: 0, wrong: None, twice: None, ..std::mem::take(&mut self.here.start) };
            }
            Message::Open(None) if self.here.start.twice.is_some() => {
                let Some((project, agent)) = self.here.start.twice.take() else { return Task::none() };
                return self.open_project(project, agent);
            }
            Message::Open(None) if self.here.start.choices().is_empty() => {
                self.here.start.wrong = Some("Choose a project folder first.".into());
                return operation::focus(workspace::FOLDER);
            }
            Message::Open(at) => return self.choose_project(at.unwrap_or(self.here.start.at), None),
            Message::PickFolder => return away(dialog::folder, Message::FolderPicked),
            Message::FolderPicked(Ok(None)) => {}
            Message::FolderPicked(Ok(Some(folder))) => {
                let choose = self.handle(Message::Folder(folder.to_string_lossy().into_owned()));
                return Task::batch([choose, self.handle(Message::Open(None))]);
            }
            Message::FolderPicked(Err(why)) => self.here.start.wrong = Some(why),
            Message::Chosen(Ok(project), agent) if self.here.project.is_none() && project.second => self.here.start.twice = Some((project, agent)),
            Message::Chosen(Ok(project), agent) if self.here.project.is_none() => return self.open_project(project, agent),
            Message::Chosen(Ok(_), _) => {}
            Message::Offered(line, Some(found)) if self.here.prompt == line => {
                let same = |p: &Project| self.here.project.as_ref().is_some_and(|here| here.root() == p.root());
                let found = found.and_then(|p| if same(&p) { Err(format!("{} is open here already", p.name)) } else { Ok(p) });
                self.here.offer = Some((line, found));
            }
            Message::Offered(..) => {}
            Message::Moving(Ok(project)) => return self.open_project(project, None),
            Message::Moving(Err(why)) => self.here.notice = Some(why),
            Message::Chosen(Err(why), _) => self.here.start.wrong = Some(why),
            // One that was closed can still have news.
            Message::Window(id, _) if self.window != Some(id) => return Task::none(),
            Message::Window(id, event) => {
                match event {
                    window::Event::CloseRequested => return self.close_window(),
                    // By force, or `window` would be empty.
                    window::Event::Closed => return iced::exit(),
                    window::Event::Focused => {
                        self.focused = true;
                        for at in (0..2).flat_map(|place| (0..5).map(move |i| (place, i))) {
                            self.close_note(at);
                        }
                        return self.blow();
                    }
                    window::Event::Unfocused => self.focused = false,
                    window::Event::Opened { size, .. } => {
                        self.size = size;
                        let fit = if self.fits { Task::none() } else { window::monitor_size(id).map(|s| Message::Screen(s, 0)) };
                        return Task::batch([window::scale_factor(id).map(Message::Scale), fit]);
                    }
                    window::Event::Resized(size) => {
                        self.size = size;
                        let ask = window::is_maximized(id).map(Message::Maximized);
                        let settle = if self.shape.is_some() && self.settling.is_none() { self.settle_size() } else { Task::none() };
                        return Task::batch([ask, settle, self.paint()]);
                    }
                    window::Event::Rescaled(dpi) => self.dpi = Some(dpi),
                    _ => {}
                }
            }
            // On Wayland it is known only once the window is on a screen.
            Message::Screen(None, tries) => {
                let Some(id) = self.window.filter(|_| tries < 20) else { return Task::none() };
                let wait = later(Duration::from_millis(100), Message::Idle);
                return wait.then(move |_| window::monitor_size(id)).map(move |s| Message::Screen(s, tries + 1));
            }
            Message::Screen(Some(screen), _) => {
                self.fits = true;
                // A size the user gave it may be as large as the screen.
                let chosen = self.shape.is_some_and(|s| s.size == self.normal && s.size != USUAL) && self.normal.width <= screen.width && self.normal.height <= screen.height;
                if let (Some(id), Some(size)) = (self.window, fitting(self.normal, screen).filter(|_| !chosen)) {
                    self.normal = size;
                    // Smaller first, for when it is taken out of full size.
                    return Task::batch([window::resize(id, size), window::maximize(id, true)]);
                }
            }
            Message::Scale(dpi) => {
                self.dpi = Some(dpi);
                // A new window has no cursor yet.
                return match self.spot {
                    Spot::Start => operation::focus(workspace::FOLDER),
                    Spot::Prompt => operation::focus(PROMPT),
                    _ => Task::none(),
                };
            }
            Message::Maximized(yes) => self.maximized = yes,
            Message::Settled => {
                let before = self.settling.take();
                let Some(id) = self.window else { return Task::none() };
                // While it is being dragged, this waits on.
                return if before == Some(self.size) { window::is_maximized(id).map(Message::Shaped) } else { self.settle_size() };
            }
            Message::Shaped(maximized) => {
                self.maximized = maximized;
                let _ = self.keep_shape();
            }
            Message::Frame(act) => {
                let Some(id) = self.window else { return Task::none() };
                return match act {
                    frame::Act::Move => window::drag(id),
                    frame::Act::Menu => window::show_system_menu(id),
                    frame::Act::Minimize => window::minimize(id, true),
                    frame::Act::Maximize => window::toggle_maximize(id),
                    frame::Act::Close => self.close_window(),
                };
            }
            Message::Found(Ok((agents, held))) => {
                if !agents.contains(&self.here.focus) {
                    self.here.focus = agents.iter().copied().min().unwrap_or(0);
                }
                if agents.is_empty() {
                    self.here.notice = Some("No agents open".into());
                }
                let mut tasks: Vec<_> = agents.into_iter().map(|i| self.open(i)).collect();
                if !held.is_empty() {
                    held.iter().for_each(|&i| self.here.corners[i] = Corner::Opening);
                    self.here.held = held;
                    tasks.push(self.wait_for_trust());
                }
                return Task::batch(tasks);
            }
            Message::Trusted => {
                let held = std::mem::take(&mut self.here.held);
                held.iter().for_each(|&i| self.here.corners[i] = Corner::Empty);
                return Task::batch(held.into_iter().map(|i| self.open(i)).collect::<Vec<_>>());
            }
            Message::Found(Err(why)) => self.here.notice = Some(why),
            Message::Ready(i, Ok(command)) => {
                let started = self.start(i, command);
                return Task::batch([started, self.paint(), self.reload(), self.look(i)]);
            }
            Message::Ready(i, Err(why)) => {
                self.here.corners[i] = Corner::Empty;
                self.here.notice = Some(format!("{}: {why}", agent::name(i)));
                self.settle();
            }
            Message::Terminal(i, run, event) => return self.terminal(i, run, event),
            Message::Resume(i, run, left) => return self.resume(i, run, left),
            Message::Limit(i, run, key) => {
                if let Corner::Open { session, run: now, .. } = &self.here.corners[i] && *now == run {
                    session.send(key.into_bytes());
                }
            }
            Message::Focus(i) => {
                self.here.focus = i;
                return self.go(Spot::Agent);
            }
            Message::Key(key) => return self.key(&key),
            Message::Act(act) => return self.act(act),
            Message::Spot(spot) => return self.go(spot),
            Message::Prompt(line) => {
                return self.type_in(line);
            }
            Message::Submit => return self.submit(),
            Message::Crew(call) => return self.crew(call),
            Message::Master(news) => {
                if let Some(serial) = news.0.strip_prefix(master::IDEA) {
                    return match serial.parse() {
                        Ok(serial) if serial != self.here.serial => self.update(Message::In(serial, Box::new(Message::Heard(news)))),
                        _ => self.heard(news),
                    };
                }
                let asked = |s: &Space| s.asked.contains(&news.0);
                let serial = self.other.as_ref().filter(|o| asked(o) && !asked(&self.here)).map(|o| o.serial);
                return match serial {
                    Some(serial) => self.update(Message::In(serial, Box::new(Message::Heard(news)))),
                    None => self.heard(news),
                };
            }
            Message::Heard(news) => return self.heard(news),
            Message::Give(order) => return self.give(order),
            Message::Full(i) => {
                self.here.full = !(self.here.full && self.here.focus == i);
                self.here.focus = i;
                return Task::batch([self.go(Spot::Agent), self.paint()]);
            }
            Message::Keep => self.here.confirm = None,
            Message::ReallyDiscard(i) => {
                self.here.confirm = None;
                if let Some(project) = self.here.project.clone().filter(|_| self.may_move(i)) {
                    self.here.moving[i] = true;
                    let claims = self.settings.claims;
                    return away(move || project.discard(i, claims), move |r| Message::Discarded(i, r));
                }
            }
            Message::Accepted(i, result) => {
                self.here.moving[i] = false;
                self.share();
                if result.is_ok() {
                    self.here.github.pulls[i] = None;
                    self.look_up();
                    self.tell_lead(format!("The person accepted {}. It is in the project now.", theirs(i)));
                }
                self.here.outcome[i] = Some(match result {
                    Ok(()) => (format!("Merged into your project: {}", self.here.work[i].words()), true),
                    Err(why) => (format!("Not merged: {why}"), false),
                });
                self.here.notice = None;
                return self.look(i);
            }
            Message::Discarded(i, result) => {
                self.here.moving[i] = false;
                self.share();
                if result.is_ok() {
                    self.here.github.pulls[i] = None;
                    self.look_up();
                    self.tell_lead(format!("The person discarded {}.", theirs(i)));
                }
                self.here.notice = Some(match result {
                    Ok(kept) => format!("{} discarded, kept as {kept}", agent::name(i)),
                    Err(why) => format!("{} not discarded: {why}", agent::name(i)),
                });
                return self.look(i);
            }
            Message::Changes(i, Ok(diff)) => {
                self.here.reviews[i].load(&diff);
                if self.here.reviews[i].is_empty() {
                    self.here.notice = Some(format!("{} has no changes", agent::name(i)));
                    return Task::none();
                }
                self.here.reviews[i].open = true;
                self.here.focus = i;
                return Task::batch([self.go(Spot::Agent), self.paint()]);
            }
            Message::Fresh(i, diff) => {
                if let Ok(diff) = diff
                    && self.here.reviews[i].open
                {
                    self.here.reviews[i].load(&diff);
                }
            }
            Message::Review(i, on, control) => {
                if let Some((file, line)) = self.here.reviews[i].press(on, control) {
                    return self.show_file(i, format!("./{}:{line}", file.display()));
                }
                return self.handle(Message::Focus(i));
            }
            Message::Comment(i, words) => {
                self.here.reviews[i].typed = words;
                if self.here.focus != i || self.spot != Spot::Review {
                    return self.handle(Message::Focus(i));
                }
            }
            Message::KeepComment => self.here.reviews[self.here.focus].keep(),
            Message::SendComments(i) => {
                let i = i.unwrap_or(self.here.focus);
                self.here.reviews[i].keep();
                if self.here.reviews[i].count() == 0 {
                    return Task::none();
                }
                let sent = self.tell(i, &self.here.reviews[i].message());
                if self.here.states[i] == State::Waiting {
                    return sent;
                }
                self.here.reviews[i].clear();
                self.here.focus = i;
                return Task::batch([sent, self.go(Spot::Agent)]);
            }
            Message::Changes(i, Err(why)) => self.here.notice = Some(format!("{}: {why}", agent::name(i))),
            Message::Deliver(d) => return self.deliver(d),
            Message::States(new) => {
                let changed: Vec<_> = (0..4).filter(|&i| new[i] != self.here.states[i]).collect();
                for &i in changed.iter().filter(|&&i| new[i] == State::Finished) {
                    self.here.finished[i] += 1;
                }
                for &i in changed.iter().filter(|&&i| new[i] == State::Working) {
                    self.here.outcome[i] = None;
                }
                let before = std::mem::replace(&mut self.here.states, new);
                let mut tasks: Vec<_> = changed.iter().map(|&i| self.look(i)).collect();
                for &i in &changed {
                    tasks.push(self.notify(i, before[i]));
                }
                let led = self.here.led;
                for &i in changed.iter().filter(|&&i| led[i]) {
                    match new[i] {
                        State::Finished => {
                            self.here.led[i] = false;
                            let how = match &self.here.says[i] {
                                Some(waits @ says::Says::Waits(..)) => waits.whole(),
                                _ => "is done".into(),
                            };
                            self.tell_lead(format!("{0} {how}. Its answer: {1} read {0}", agent::name(i), crew::script()));
                        }
                        State::Waiting => self.tell_lead(format!("{} needs the person.", agent::name(i))),
                        _ => {}
                    }
                }
                if new[crew::LEAD] != State::Unknown && let Some(line) = self.here.waits.take() {
                    tasks.push(self.tell(crew::LEAD, &line));
                }
                if self.spot == Spot::Prompt && changed.iter().any(|&i| new[i] == State::Finished) {
                    self.wonder();
                }
                // Claude Code says nothing before it is trusted.
                if !self.here.held.is_empty() && changed.iter().any(|&i| self.is_open(i) && new[i] != State::Unknown) {
                    tasks.push(self.handle(Message::Trusted));
                }
                return Task::batch(tasks);
            }
            Message::Using(new) => self.here.using = new,
            Message::Says(new) => self.here.says = new,
            Message::GitHub(news) => return self.checked(news),
            Message::Pulled(i, result) => {
                self.here.moving[i] = false;
                self.look_up();
                self.here.notice = Some(result.map_or_else(|why| format!("{}: {why}", agent::name(i)), |done| format!("{}: {done}", agent::name(i))));
                return self.look(i);
            }
            Message::Browse(url) => editor::browse(url),
            Message::ShowFile(file, line) => return away(move || editor::open(&file, line), |r| Message::Said(r.err().unwrap_or_default())),
            Message::Setup(command) => {
                self.end_capture();
                if let Some(root) = self.here.project.as_ref().map(|p| p.root().display().to_string()) {
                    let path = ["setup", root.as_str()];
                    self.change(vec![if command.trim().is_empty() { Change::none(&path) } else { Change::new(&path, command.as_str()) }]);
                }
                self.draft.setup = Some(command);
            }
            Message::Editor(command) => {
                self.end_capture();
                self.change(vec![if command.trim().is_empty() { Change::none(&["editor"]) } else { Change::new(&["editor"], command.as_str()) }]);
                self.draft.editor = Some(command);
            }
            Message::Usage(new) => {
                self.here.usage = *new;
                return self.switch();
            }
            Message::Plan(plan) => self.plan = plan,
            Message::Ended(Ok(())) => return iced::exit(),
            Message::Ended(Err(why)) => {
                self.quitting = false;
                self.here.notice = Some(format!("Agents are still running: {why}"));
                return self.show_window();
            }
            Message::Steps(steps, coming, said) => {
                (self.here.steps, self.here.coming, self.here.said) = (steps, coming, said);
                self.show_steps();
                if !self.behind && scene::weather(&self.here.steps) != self.weather {
                    self.dress();
                    return self.paint();
                }
            }
            Message::Board(board) => {
                self.here.board = board;
                return Task::batch([self.count(), self.renew_images()]);
            }
            Message::Remembered(extras, picks) => {
                self.extras = Extras { layout: self.settings.layout, ..extras };
                self.picks = picks;
            }
            Message::CloseKeys => self.keys = false,
            Message::Pick(0) => {
                self.picks = Default::default();
                self.remember();
                return Task::batch([self.go(Spot::Graphs), self.paint()]);
            }
            Message::Pick(n) => {
                self.picker = Some(Picker::new(n - 1, self.nine()[n - 1].unwrap_or(0)));
                return Task::batch([self.go(Spot::Picker), self.scroll()]);
            }
            Message::ClosePicker => return self.go(Spot::Graphs),
            Message::Choose(i) => {
                self.choose(i);
                return Task::batch([self.go(Spot::Graphs), self.paint()]);
            }
            Message::Sheet(page) => {
                self.painting_sheet = false;
                self.sheet = Some(page);
                self.sheets += 1;
                return self.blow();
            }
            Message::Scenery(wanted, picture) => {
                self.painting_scene = false;
                self.scenery = Some((wanted, picture));
                self.sheets += 1;
                return self.blow();
            }
            Message::Breeze => {
                self.breeze = (self.breeze.0.wrapping_add(1), false);
                return self.paint();
            }
            Message::Counted(graphs, commits) => {
                self.here.counting = false;
                (self.here.graphs, self.here.commits_made) = (graphs, commits);
                if self.here.stale {
                    return Task::batch([self.count(), self.paint()]);
                }
            }
            Message::Moved => {
                let mut tasks = vec![self.reload(), self.count()];
                tasks.extend((0..4).map(|i| self.look(i)));
                return Task::batch(tasks);
            }
            Message::History(Ok(history)) => {
                self.here.commits = Some(history);
                self.show_steps();
            }
            Message::History(Err(why)) => self.here.notice = Some(format!("timeline: {why}")),
            Message::Look(i) => {
                self.here.looking[i] = false;
                if let Some(project) = self.here.project.clone().filter(|_| self.is_open(i)) {
                    return away(move || project.work(i), move |r| Message::Work(i, r));
                }
            }
            Message::Work(i, Ok(work)) => {
                let before = std::mem::replace(&mut self.here.work[i], work);
                if (before.files > 0) != (work.files > 0) {
                    self.show_steps();
                }
                if !work.any() {
                    let shown = self.here.reviews[i].open;
                    self.here.reviews[i].clear();
                    if shown && i == self.here.focus && self.spot == Spot::Review {
                        return self.go(Spot::Agent);
                    }
                } else if let Some(project) = self.here.project.clone().filter(|_| self.here.reviews[i].open) {
                    return away(move || project.changes(i), move |r| Message::Fresh(i, r));
                }
            }
            Message::Work(i, Err(why)) => self.here.notice = Some(format!("{}: {why}", agent::name(i))),
            Message::Loaded(loaded) => return Task::batch([self.wear(*loaded), self.paint()]),
            Message::Said(why) => self.here.notice = Some(why).filter(|w| !w.is_empty()),
            Message::Change(changes) => {
                self.end_capture();
                if changes.iter().any(|c| c.path.iter().any(|p| p == "colors" || p == "actions")) {
                    self.draft.hex = Default::default();
                }
                if changes.iter().any(|c| c.path.last().is_some_and(|p| p == "color" || p == "image")) {
                    (self.draft.image, self.draft.ground) = (None, String::new());
                }
                if changes.iter().any(|c| c.path.last().is_some_and(|p| p == "team")) {
                    self.draft.names = Default::default();
                    self.draft.bad_name = None;
                }
                self.change(changes);
            }
            Message::Name(i, name) => {
                self.end_capture();
                self.draft.names[i] = name.trim().to_owned();
                self.name(i);
            }
            Message::Hex(i, hex) => {
                self.end_capture();
                self.draft.hex[i] = hex.trim().to_owned();
                if let Ok(color) = style::Rgb::try_from(self.draft.hex[i].clone()) {
                    self.change(vec![Change::new(&settings_page::color_of(self.draft.place, i), style::hex(color.0))]);
                }
            }
            Message::Ground(area) => {
                self.end_capture();
                self.draft.area = area;
                (self.draft.image, self.draft.ground) = (None, String::new());
            }
            Message::GroundImage(typed, done) => {
                let path = [self.ground(), vec!["image"]].concat();
                if done {
                    self.draft.image = None;
                    let typed = typed.trim();
                    self.change(vec![if typed.is_empty() { Change::none(&path) } else { Change::new(&path, typed) }]);
                } else {
                    self.draft.image = Some(typed);
                }
            }
            Message::GroundHex(hex) => {
                self.end_capture();
                self.draft.ground = hex.trim().to_owned();
                if let Ok(color) = style::Rgb::try_from(self.draft.ground.clone()) {
                    self.change(vec![Change::new(&[self.ground(), vec!["color"]].concat(), style::hex(color.0))]);
                }
            }
            Message::Images(what) => return self.images(what),
            Message::PickImage => {
                self.end_capture();
                let area = self.draft.area;
                return away(dialog::image, move |found| Message::ImagePicked(area, found));
            }
            Message::ImagePicked(_, Ok(None)) => {}
            Message::ImagePicked(area, Ok(Some(file))) => {
                self.draft.image = None;
                let path = [area.table(self.here.place), vec!["image"]].concat();
                self.change(vec![Change::new(&path, file.to_string_lossy().into_owned())]);
            }
            Message::ImagePicked(_, Err(why)) => self.here.notice = Some(why),
            Message::Slide(what, to) => {
                let (area, place) = (self.draft.area, self.here.place);
                match what {
                    Slide::Window => self.settings.background.opacity = to,
                    Slide::Shapes => self.settings.ui_opacity = to,
                    Slide::Text => self.settings.text_opacity = to,
                    Slide::Opacity => self.settings.own(area, place).opacity = to,
                    Slide::Dim => self.settings.own(area, place).dim = to,
                    Slide::Fisheye => self.settings.fisheye = to,
                    Slide::Scanlines => self.settings.scanlines = to,
                }
                self.settings.show_lens();
                style::see_through(self.settings.ui_opacity, self.settings.text_opacity);
                return self.paint();
            }
            Message::Slid(what) => {
                let (area, place) = (self.draft.area, self.here.place);
                let ground = |key| [self.ground(), vec![key]].concat();
                let own = if area == Area::App { Some(&self.settings.background) } else { self.settings.at(area, place) };
                let (path, now) = match what {
                    Slide::Window => (vec!["background", "opacity"], self.settings.background.opacity),
                    Slide::Shapes => (vec!["ui_opacity"], self.settings.ui_opacity),
                    Slide::Text => (vec!["text_opacity"], self.settings.text_opacity),
                    Slide::Opacity => (ground("opacity"), own.map_or(1.0, |b| b.opacity)),
                    Slide::Dim => (ground("dim"), own.map_or(1.0, |b| b.dim)),
                    Slide::Fisheye => (vec!["fisheye"], self.settings.fisheye),
                    Slide::Scanlines => (vec!["scanlines"], self.settings.scanlines),
                };
                self.change(vec![Change::new(&path, (f64::from(now) * 100.0).round() / 100.0)]);
            }
            Message::Capture(act) => {
                self.draft.bad_key = None;
                self.draft.capture = Some(act);
                return self.go(Spot::Capture);
            }
            Message::Captured(key, mods) => {
                let act = self.draft.capture;
                self.end_capture();
                if let Some(act) = act.filter(|_| key != ESCAPE || !mods.is_empty()) {
                    match new_key(act, &key, mods) {
                        Ok(combo) => self.change(vec![Change::new(&["keys", act.key()], combo.words())]),
                        Err(why) => self.draft.bad_key = Some((act, why)),
                    }
                }
            }
            Message::UndoAgent(i) => {
                self.end_capture();
                self.draft.names[i].clear();
                self.draft.hex[i].clear();
                self.draft.bad_name = None;
                self.change(["names", "colors"].map(|t| Change::none(&settings_page::about(self.draft.place, t, i))).to_vec());
            }
            Message::AgentsOf(place) => {
                self.end_capture();
                self.draft.bad_name = None;
                self.draft.hex = Default::default();
                self.draft_agents(place);
            }
            Message::TeamName(name) => {
                self.end_capture();
                self.draft.team = name;
            }
            Message::SaveTeam => {
                let (folder, name) = (self.folder().join("agents"), self.draft.team.trim().to_owned());
                let place = self.draft.place;
                let (names, own) = (std::array::from_fn(|i| agent::name_in(place, i)), self.settings.agents_of(place).2.all());
                let colors = std::array::from_fn(|i| own[i].or(self.teams_on[place].colors[i]));
                return away(move || team::save(&folder, &name, names, colors), Message::TeamSaved);
            }
            // From there on they come from the file.
            Message::TeamSaved(Ok(key)) => {
                let load = settings_page::put_on(self.draft.place, &key);
                return self.handle(Message::Change(load));
            }
            Message::TeamSaved(Err(why)) => self.here.notice = Some(why),
            Message::Switch => {
                self.in_tokens = !self.in_tokens;
                self.switching = false;
                return self.switch();
            }
            Message::OwnStyle => {
                self.end_capture();
                let (folder, look) = (self.folder().join("styles"), self.look.clone());
                let make = move || {
                    let free = |n: &usize| !folder.join(format!("my-style-{n}.toml")).exists();
                    let n = (1..).find(free).expect("there are enough numbers");
                    let file = folder.join(format!("my-style-{n}.toml"));
                    std::fs::create_dir_all(&folder)
                        .and_then(|()| std::fs::write(&file, settings_page::own_style(&look, &format!("My style {n}"))))
                        .map_err(|e| format!("could not write {}: {e}", file.display()))?;
                    open_file(&file)?;
                    Ok(format!("my-style-{n}"))
                };
                return away(make, Message::OwnStyleMade);
            }
            Message::OwnStyleMade(Ok(key)) => self.change(vec![Change::new(&["style"], key)]),
            Message::OwnStyleMade(Err(why)) => self.here.notice = Some(why),
            Message::OpenFile(name) => {
                self.end_capture();
                let (folder, settings) = (self.folder(), self.settings_file.clone());
                let open = move || match name {
                    "settings.toml" => open_file(&settings),
                    "graphs.toml" => write_graphs(&folder).and_then(|()| open_file(&folder.join(name))),
                    _ => {
                        let folder = folder.join(name);
                        std::fs::create_dir_all(&folder).map_err(|e| format!("could not make {}: {e}", folder.display()))?;
                        open_file(&folder)
                    }
                };
                return away(open, |r| Message::Said(r.err().unwrap_or_default()));
            }
            Message::Painted(area, wanted, result) => {
                self.painting.remove(&area);
                let picture = result.map_err(|why| self.here.notice = Some(why)).ok();
                self.painted.insert(area, (wanted, picture));
            }
            Message::Type => {
                self.stats.get_mut().typed();
                if let Corner::Open { session, .. } = &self.here.corners[0] {
                    session.send(&b"x"[..]);
                }
                return Task::none();
            }
            Message::Idle => {
                self.stats.get_mut().report("typing");
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(300));
                    let before = measure::cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID);
                    std::thread::sleep(Duration::from_secs(3));
                    let used = measure::cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID) - before;
                    println!("idle    {:.3}% of one core", used.as_secs_f64() / 3.0 * 100.0);
                    std::process::exit(0);
                });
            }
        }
        self.paint()
    }

    fn key(&mut self, key: &Physical) -> Task<Message> {
        self.here.notice = None;
        match (self.spot, *key) {
            (Spot::Prompt, TAB) => match self.suggestion() {
                Some((_, words)) if self.here.prompt.is_empty() => self.put(words),
                _ => {
                    // Nobody is shown before the first Tab, so that one shows the likeliest.
                    let next = if self.here.chosen || !self.asks() { self.next_aim() } else { self.guess() };
                    (self.here.aim, self.here.chosen) = (Some(next), true);
                    Task::none()
                }
            },
            (Spot::Prompt, UP) if self.here.replaced.as_ref().is_some_and(|(exact, _)| *exact == self.here.prompt) => {
                let (_, typed) = self.here.replaced.take().unwrap_or_default();
                let back = self.put(typed);
                // It did not mean that, so it is a message.
                self.here.chosen = true;
                back
            }
            (Spot::Prompt, UP) if self.here.prompt.is_empty() => self.put(self.here.sent.clone()),
            (Spot::Prompt, UP) => Task::none(),
            (Spot::Picker, ENTER) => {
                let at = self.picker.as_ref().map_or(0, |p| p.at);
                self.handle(Message::Choose(at))
            }
            (Spot::Picker, UP | DOWN) => {
                let last = self.specs.all.len().saturating_sub(1);
                if let Some(picker) = &mut self.picker {
                    picker.at = if *key == UP { picker.at.saturating_sub(1) } else { (picker.at + 1).min(last) };
                }
                self.scroll()
            }
            (Spot::Picker, _) => self.go(Spot::Graphs),
            (Spot::Review, ESCAPE) => self.close_review(self.here.focus),
            (Spot::Review, key) => {
                let review = &mut self.here.reviews[self.here.focus];
                review.keep();
                match key {
                    UP => review.step(-1),
                    DOWN => review.step(1),
                    PAGE_UP => review.step(-20),
                    PAGE_DOWN => review.step(20),
                    _ => review.next_file(),
                }
                Task::none()
            }
            (Spot::Start, UP | DOWN) => {
                let start = &mut self.here.start;
                start.twice = None;
                let last = start.choices().len().saturating_sub(1);
                start.at = if *key == UP { start.at.saturating_sub(1) } else { (start.at + 1).min(last) };
                Task::none()
            }
            (Spot::Start, _) => self.visit(0),
            (Spot::Images | Spot::Sending | Spot::Asking, key) => self.image_key(&key),
            _ => Task::batch([self.go(Spot::Agent), self.paint()]),
        }
    }

    fn act(&mut self, act: Act) -> Task<Message> {
        self.here.notice = None;
        if self.asks_project() {
            let agent = match act {
                Act::Agent(i) => Some(i),
                Act::More => Some(0),
                Act::Workspace(_) | Act::Keys | Act::StopAll | Act::Prompt => None,
                _ => return Task::none(),
            };
            if agent.is_some() {
                return self.choose_project(self.here.start.at, agent);
            }
        }
        let there = match act {
            Act::Graphs => return self.give(Order::Graphs),
            Act::Images => return self.give(Order::Images),
            Act::Roadmap => return self.give(Order::Roadmap),
            Act::Keys => return self.give(Order::Keys),
            Act::StopAll => return self.stop_all(),
            Act::Workspace(place) => return self.visit(place),
            Act::More => {
                let Some(i) = (0..4).find(|&i| matches!(self.here.corners[i], Corner::Empty)) else { return Task::none() };
                self.here.full = false;
                self.extras.timeline = false;
                let opening = self.open(i);
                self.remember_open();
                return Task::batch([opening, self.paint()]);
            }
            Act::Fewer => return self.remove(),
            Act::File => {
                let i = self.here.focus;
                let Some(file) = self.here.using[i].last().cloned() else {
                    self.here.notice = Some(format!("{} has no changed files", agent::name(i)));
                    return Task::none();
                };
                return self.show_file(i, format!("./{file}"));
            }
            Act::Folder => return self.show_file(self.here.focus, String::new()),
            Act::Agent(i) if i == self.here.focus && matches!(self.spot, Spot::Agent | Spot::Review) && self.is_open(i) => {
                self.here.full = !self.here.full;
                Spot::Agent
            }
            Act::Agent(i) => {
                self.here.focus = i;
                if !self.is_open(i) {
                    self.here.full = false;
                    let opening = self.open(i);
                    self.remember_open();
                    return Task::batch([opening, self.go(Spot::Agent)]);
                }
                Spot::Agent
            }
            Act::Prompt => Spot::Prompt,
            Act::Timeline if self.places().timeline.width > 0.0 => {
                if self.spot == Spot::Timeline {
                    self.extras.timeline = !self.extras.timeline;
                }
                Spot::Timeline
            }
            Act::Timeline => Spot::Agent,
        };
        Task::batch([self.go(there), self.paint()])
    }

    /// Takes over what the settings, styles and graphs say now. What cannot be read stays as it was.
    fn wear(&mut self, loaded: Loaded) -> Task<Message> {
        let mut wrong = loaded.wrong;
        let blur = self.settings.blur;
        match loaded.settings {
            Ok(new) => self.settings = new,
            Err(why) => wrong.insert(0, why),
        }
        glow::set(self.settings.glow, self.settings.motion);
        editor::choose(self.settings.editor.clone());
        github::set(self.settings.github);
        self.looks = loaded.looks;
        let key = &self.settings.style;
        match self.looks.iter().find(|l| l.key == *key) {
            Some(look) => self.look = look.clone(),
            // Its file has a mistake in it, which is among what is wrong.
            None if self.look.key == *key => {}
            None => {
                wrong.push(format!("settings: there is no style \"{key}\""));
                self.look = self.looks[0].clone();
            }
        }
        self.teams = loaded.teams;
        let mut renamed = false;
        for place in 0..2 {
            let (key, own, _) = self.settings.agents_of(place);
            match self.teams.iter().find(|t| t.key == key) {
                Some(team) => self.teams_on[place] = team.clone(),
                None if self.teams_on[place].key == key => {}
                None => {
                    wrong.push(format!("settings: there is no agent style \"{key}\""));
                    self.teams_on[place] = Team::usual();
                }
            }
            let (team, own) = (&self.teams_on[place], own.all());
            let names = std::array::from_fn(|i| own[i].unwrap_or(&team.names[i]));
            match team::twice(&names) {
                None => renamed |= agent::rename(place, names),
                Some(name) => {
                    wrong.push(format!("settings: two agents are called \"{name}\""));
                    renamed |= agent::rename(place, team.names.each_ref().map(String::as_str));
                }
            }
        }
        self.dress();
        self.settings.show_lens();
        style::see_through(self.settings.ui_opacity, self.settings.text_opacity);
        self.extras.layout = self.settings.layout;
        match keys::Keys::new(&self.settings.keys) {
            Ok(keys) => keys::set(keys),
            Err(why) => wrong.push(why),
        }
        // The timeline keeps what it drew for as long as this stays the same.
        self.version += 1;
        self.painted.retain(|_, (_, picture)| picture.is_some());
        let count = match loaded.specs {
            Ok(specs) if specs != *self.specs => {
                self.specs = specs.into();
                if let Some(other) = &mut self.other {
                    other.stale = true;
                }
                self.picker = None;
                if self.spot == Spot::Picker {
                    self.spot = Spot::Graphs;
                }
                self.count()
            }
            Ok(_) => Task::none(),
            Err(why) => {
                wrong.push(why);
                Task::none()
            }
        };
        self.here.notice = wrong.into_iter().next();
        let blur = match self.window.filter(|_| blur != self.settings.blur) {
            Some(id) if self.settings.blur => window::enable_blur(id),
            Some(id) => window::disable_blur(id),
            None => Task::none(),
        };
        let again = if renamed { self.reload() } else { Task::none() };
        Task::batch([blur, count, again])
    }

    /// Puts the style on, with the agents' colours of the workspace on show.
    fn dress(&mut self) {
        let place = self.here.place;
        let own = self.settings.agents_of(place).2.all();
        let colors = std::array::from_fn(|i| own[i].or(self.teams_on[place].colors[i]));
        let weather = scene::weather(&self.here.steps);
        self.weather = weather;
        style::wear(&scene::lit(&self.look, weather), colors, self.settings.actions.all());
        self.theme = theme();
    }

    /// What the scene behind the graphs should be now, if the style has one.
    fn scene(&self, size: Size, dpi: f32) -> Option<scene::Wanted> {
        let look = scene::lit(&self.look, self.weather);
        let (_, _, w, h) = screen::pixels(Rectangle::with_size(size), dpi);
        Some(scene::Wanted {
            scene: look.scene?,
            size: (w, h),
            dpi,
            clear: self.settings.ui_opacity,
            ground: look.background,
            ink: look.text,
            hues: look.hues,
            growth: self.here.commits_made + 3 * self.here.board.done,
            weather: self.weather,
            step: self.breeze.0,
        })
    }

    /// Has the falling code or the scene move on in a moment, for as long as the graphs are open.
    fn blow(&mut self) -> Task<Message> {
        let alive = self.look.alive() || self.scenery.is_some();
        let shown = self.extras.page == Some(Page::Graphs) && alive && self.dpi.is_some();
        if !shown || !glow::moves() || self.breeze.1 {
            return Task::none();
        }
        self.breeze.1 = true;
        later(scene::FRAME, Message::Breeze)
    }

    /// Has the settings page show the agents of a workspace.
    fn draft_agents(&mut self, place: usize) {
        let team = &self.teams_on[place];
        self.draft.team = if team.own { team.name.clone() } else { String::new() };
        self.draft.names = self.settings.agents_of(place).1.all().map(|n| n.unwrap_or_default().to_owned());
        self.draft.place = place;
    }

    fn folder(&self) -> PathBuf {
        self.settings_file.parent().unwrap_or(Path::new("")).to_owned()
    }

    /// Has the context switch between tokens and percent, for as long as there is any.
    fn switch(&mut self) -> Task<Message> {
        if self.switching || self.here.usage.sessions.iter().all(|s| s.tokens.is_none()) {
            return Task::none();
        }
        self.switching = true;
        later(Duration::from_secs(7), Message::Switch)
    }

    fn font_name(&self) -> Option<String> {
        self.font.clone().or_else(|| self.settings.font.clone())
    }

    fn text_size(&self) -> f32 {
        self.text.or(self.settings.text).unwrap_or(13.0)
    }

    /// Has settings written to the file, from where they come back as `Message::Loaded`.
    fn change(&self, changes: Vec<Change>) {
        if let Some(to) = &self.changes {
            let _ = to.send(changes);
        }
    }

    /// The settings of the part whose background is on show.
    fn ground(&self) -> Vec<&'static str> {
        self.draft.area.table(self.here.place)
    }

    fn end_capture(&mut self) {
        (self.draft.capture, self.draft.bad_key) = (None, None);
        if self.spot == Spot::Capture {
            self.spot = Spot::Settings;
        }
    }

    /// Takes the name typed for agent `i`, if it is one.
    fn name(&mut self, i: usize) {
        let name = &self.draft.names[i];
        let called = |k: usize| match self.draft.names[k].as_str() {
            "" => self.teams_on[self.draft.place].names[k].to_lowercase(),
            name => name.to_lowercase(),
        };
        self.draft.bad_name = match agent::bad_name(name).filter(|_| !name.is_empty()) {
            Some(why) => Some((i, format!("A name {why}."))),
            None if (0..4).any(|k| k != i && called(k) == called(i)) => {
                Some((i, "Two agents would have this name.".into()))
            }
            None => None,
        };
        if self.draft.bad_name.is_none() {
            let path = settings_page::about(self.draft.place, "names", i);
            let change = if name.is_empty() { Change::none(&path) } else { Change::new(&path, name.as_str()) };
            self.change(vec![change]);
        }
    }

    fn scroll(&self) -> Task<Message> {
        let Some(picker) = &self.picker else { return Task::none() };
        let y = picker.scroll(self.places().page.size(), self.specs.all.len());
        operation::scroll_to(graphs::LIST, scrollable::AbsoluteOffset { x: 0.0, y })
    }

    /// The agent a new task fits best: one that is free, and rather one that has not begun anything.
    fn guess(&self) -> usize {
        let rank = |i: usize| {
            let fresh = !self.here.told[i] && self.here.usage.sessions[i].context.unwrap_or(0.0) == 0.0;
            match self.here.states[i] {
                _ if self.here.work[i].any() => 3,
                State::Working => 4,
                State::Waiting => 5,
                _ if fresh => 0,
                State::Finished => 1,
                _ => 2,
            }
        };
        let open = (0..4).filter(|&i| self.is_open(i));
        open.min_by_key(|&i| (rank(i), i != self.here.focus)).unwrap_or(self.here.focus)
    }

    fn aimed(&self) -> To {
        let free = match self.here.aim.unwrap_or_else(|| self.guess()) {
            4 => (0..4).collect(),
            i => vec![i],
        };
        match self.here.chosen {
            true => To { here: free.clone(), free },
            false => To { here: vec![self.here.focus], free },
        }
    }

    fn put(&mut self, line: String) -> Task<Message> {
        let typed = self.type_in(line);
        if self.behind { typed } else { Task::batch([typed, operation::move_cursor_to_end(PROMPT)]) }
    }

    fn type_in(&mut self, line: String) -> Task<Message> {
        if let Some((folder, found)) = &self.here.offer {
            // The answer to the question about it.
            match line.strip_prefix(folder.as_str()) {
                Some("y" | "Y") if found.is_ok() => return self.take_offer(),
                Some("n" | "N") if found.is_ok() => {
                    let folder = folder.clone();
                    self.here.offer = None;
                    return Task::batch([self.take_line(folder), operation::move_cursor_to_end(PROMPT)]);
                }
                _ => self.here.offer = None,
            }
        }
        // More than a key adds, so it was pasted.
        let pasted = workspace::added(&self.here.prompt, &line) > 1;
        let look = if pasted { self.look_for_folder(line.clone()) } else { Task::none() };
        Task::batch([look, self.take_line(line)])
    }

    fn take_line(&mut self, line: String) -> Task<Message> {
        self.here.prompt = line;
        self.here.notice = None;
        if self.here.prompt.trim().is_empty() {
            (self.here.aim, self.here.chosen) = (None, false);
            return Task::none();
        }
        // Chosen once, so that it cannot change just before Enter.
        self.here.aim = self.here.aim.or_else(|| Some(self.guess()));
        Task::none()
    }

    /// Whether Claude reads what is not exact, rather than a free agent or the one that was picked.
    fn asks(&self) -> bool {
        self.master.is_some() && self.settings.master != master::OFF && !self.here.chosen
    }

    fn known(&self) -> Option<About> {
        Some(About { project: self.here.project.clone()?, model: self.settings.master.clone(), workspace: workspace::NAMES[self.here.place] })
    }

    /// What Enter does now, unless that is for Claude to say.
    fn order(&self) -> Option<Order> {
        let (line, to) = (self.here.prompt.trim(), self.aimed());
        let order = order::read(line, &to).filter(|_| !self.asks() || order::exact(line, &to).is_some())?;
        Some(match order {
            // Tab picked somebody.
            Order::Lead(line) if self.here.chosen => Order::Tell(to.free, line),
            order => order,
        })
    }

    fn submit(&mut self) -> Task<Message> {
        match &self.here.offer {
            Some((_, Ok(_))) => return self.take_offer(),
            // It says why not. A folder alone is nothing to tell an agent.
            Some(_) => return Task::none(),
            None => {}
        }
        if self.asks_project() {
            let line = self.here.prompt.trim().to_owned();
            if let Some(folder) = workspace::folder(&line) {
                self.here.prompt.clear();
                self.here.notice = None;
                let choose = self.handle(Message::Folder(folder.to_string_lossy().into_owned()));
                return Task::batch([choose, self.handle(Message::Open(None))]);
            }
            let path = line.starts_with(['/', '~']);
            self.here.notice = Some(if path { format!("There is no folder {line}") } else { "Choose a project folder first.".into() });
            return Task::none();
        }
        let line = self.here.prompt.trim().to_owned();
        let order = self.order();
        if order.is_none() && order::read(&line, &self.aimed()).is_none() {
            return Task::none();
        }
        match self.suggestion() {
            Some((Some(hint), _)) => drop(self.here.passed.insert(hint)),
            Some((None, _)) => self.here.idea = self.here.idea.take().map(|(at, _)| (at, String::new())),
            None => {}
        }
        self.here.sent = std::mem::take(&mut self.here.prompt);
        (self.here.aim, self.here.chosen, self.here.replaced) = (None, false, None);
        let done = match order {
            Some(order) => self.give(order),
            None => {
                self.here.notice = None;
                if let (Some(master), Some(about)) = (&self.master, self.known()) {
                    let _ = master.send(Job::Ask(about, Box::new(std::array::from_fn(|i| self.seen(i))), line.clone()));
                    self.here.asked.push(line);
                }
                Task::none()
            }
        };
        Task::batch([done, self.next_check()])
    }

    fn seen(&self, i: usize) -> Seen {
        Seen {
            open: self.is_open(i),
            in_use: self.here.focus == i,
            state: self.here.states[i],
            work: self.here.work[i],
            task: self.here.steps[i].iter().rev().find(|s| s.act == steps::Act::Task).map(|s| s.words.clone()),
            context: self.here.usage.sessions[i].context,
            said: self.here.said[i].clone(),
        }
    }

    /// Does what Claude made of a line.
    fn heard(&mut self, (line, said): News) -> Task<Message> {
        if line.starts_with(master::IDEA) {
            let now: u32 = self.here.finished.iter().sum();
            if let (Ok(said), Some((at, idea))) = (said, &mut self.here.idea)
                && *at == now
                && let Some(words) = said.into_iter().find_map(|s| if let Said::Suggest(words) = s { Some(words) } else { None })
                && order::suggests(&words)
            {
                *idea = words;
            }
            return Task::none();
        }
        if let Some(at) = self.here.asked.iter().position(|l| *l == line) {
            self.here.asked.remove(at);
        }
        let mut tasks = Vec::new();
        let mut notices = Vec::new();
        match said {
            Ok(said) => {
                for said in said {
                    let order = match said {
                        Said::Say(words) => {
                            notices.push(words);
                            continue;
                        }
                        Said::Suggest(_) => continue,
                        Said::Do(order) => order,
                    };
                    if let Some(exact) = order.check() {
                        self.here.checks.push_back((exact, line.clone()));
                        continue;
                    }
                    // It asks for a page to be there, not to be gone.
                    let shown = match order {
                        Order::Graphs => self.extras.page == Some(Page::Graphs),
                        Order::Settings => self.extras.page == Some(Page::Settings),
                        Order::Images => self.extras.page == Some(Page::Images),
                        Order::Roadmap => self.extras.panel,
                        Order::Keys => self.keys,
                        _ => false,
                    };
                    if shown {
                        continue;
                    }
                    let names = order.who().iter().map(|&i| agent::name(i)).collect::<Vec<_>>().join(", ");
                    let sent = match &order {
                        Order::Tell(_, words) => Some(format!("{names}: {}", master::short(words, 90))),
                        Order::Run(_, command) => Some(format!("{names}: {}", master::short(&command.send, 90))),
                        _ => None,
                    };
                    tasks.push(self.give(order));
                    notices.extend(self.here.notice.take().or(sent));
                }
                tasks.push(self.next_check());
            }
            Err(why) => {
                // Up brings it back, if something else is there by now.
                if self.here.prompt.is_empty() { tasks.push(self.put(line)) } else { self.here.sent = line }
                notices.push(why);
            }
        }
        self.here.notice = Some(notices.join("   ")).filter(|n| !n.is_empty());
        tasks.push(self.paint());
        Task::batch(tasks)
    }

    /// Writes out the next exact command that waits for an Enter. Up brings back what was typed.
    fn next_check(&mut self) -> Task<Message> {
        if !self.here.prompt.is_empty() {
            return Task::none();
        }
        let Some((exact, typed)) = self.here.checks.pop_front() else { return Task::none() };
        self.here.replaced = Some((exact.clone(), typed));
        self.put(exact)
    }

    /// Has Claude think of the next line, once each time an agent finished something. Only when the user is
    /// in the prompt, because it counts toward their plan.
    fn wonder(&mut self) {
        let now: u32 = self.here.finished.iter().sum();
        let idle = self.here.prompt.is_empty() && self.here.asked.is_empty();
        if !self.settings.suggestions || !self.asks() || !idle || now == 0 || self.here.idea.as_ref().is_some_and(|(at, _)| *at == now) {
            return;
        }
        if let (Some(master), Some(about)) = (&self.master, self.known()) {
            let next = self.here.board.todo.iter().take(3).cloned().collect();
            let _ = master.send(Job::Suggest(about, Box::new(std::array::from_fn(|i| self.seen(i))), next, self.here.serial));
            self.here.idea = Some((now, String::new()));
        }
    }

    /// A line that fits what is going on. The same one does not come back once the user did something
    /// else.
    fn suggestion(&self) -> Option<(Option<(Hint, usize, u32)>, String)> {
        // What it goes by comes from Claude Code, so other programs get none.
        if !self.settings.suggestions {
            return None;
        }
        let rests = |i: &usize| self.is_open(*i) && !self.here.states[*i].busy() && !self.here.moving[*i];
        let full: Vec<usize> = (0..4).filter(rests).filter(|&i| self.here.usage.sessions[i].context.unwrap_or(0.0) >= 75.0).collect();
        let done = |i: &usize| self.here.states[*i] == State::Finished && self.here.work[*i].any();
        let shown = |hint, i: usize| hint == Hint::Changes && self.here.reviews[i].open;
        let all = full.len() > 1 && full.len() == (0..4).filter(|&i| self.is_open(i)).count();
        let hints = (full.into_iter().map(|i| (Hint::Compact, i)))
            .chain((0..4).filter(rests).filter(done).flat_map(|i| [(Hint::Test, i), (Hint::Changes, i)]));
        let now: u32 = self.here.finished.iter().sum();
        let idea = self.here.idea.as_ref().filter(|(at, words)| !words.is_empty() && *at == now);
        let found = hints.into_iter().find(|&(hint, i)| !shown(hint, i) && !self.here.passed.contains(&(hint, i, self.here.finished[i])));
        if let Some((_, words)) = idea.filter(|_| !matches!(found, Some((Hint::Compact, _)))) {
            return Some((None, words.clone()));
        }
        let (hint, i) = found?;
        let name = agent::name(i);
        let words = match hint {
            Hint::Compact if all => "compact all".into(),
            Hint::Compact => format!("compact {name}"),
            Hint::Test => format!("run all tests on {name}"),
            Hint::Changes => format!("changes {name}"),
        };
        Some((Some((hint, i, self.here.finished[i])), words))
    }

    /// The next open agent, and after the last one, all of them.
    fn next_aim(&self) -> usize {
        let now = self.here.aim.unwrap_or_else(|| self.guess());
        let open = |from: usize| (from..4).find(|&i| self.is_open(i));
        if now >= 4 { open(0).unwrap_or(self.here.focus) } else { open(now + 1).unwrap_or(4) }
    }

    fn show_steps(&mut self) {
        if let Some(commits) = &self.here.commits {
            self.here.history = Some(commits.with_steps(&self.here.steps, self.here.work.map(|w| w.files > 0)).into());
            if let Some(history) = self.here.history.as_mut().and_then(Arc::get_mut) {
                history.check(&self.here.github.commits);
            }
            self.version += 1;
        }
    }

    fn go(&mut self, spot: Spot) -> Task<Message> {
        if self.behind {
            return Task::none();
        }
        self.keys = false;
        if spot == Spot::Agent {
            self.extras.page = None;
            self.extras.timeline = false;
        }
        if spot != Spot::Picker {
            self.picker = None;
        }
        if spot != Spot::Capture {
            self.draft.capture = None;
        }
        if spot == Spot::Prompt && self.spot != spot && self.asks()
            && let (Some(master), Some(about)) = (&self.master, self.known())
        {
            let _ = master.send(Job::Warm(about));
        }
        if spot == Spot::Prompt && self.spot != spot {
            self.wonder();
        }
        // A click on the page means whichever is open.
        let spot = match self.extras.page {
            Some(Page::Settings) if spot == Spot::Graphs => Spot::Settings,
            Some(Page::Images) if spot == Spot::Graphs => Spot::Images,
            // Nothing else has anything in it yet.
            _ if self.asks_project() && !matches!(spot, Spot::Settings | Spot::Capture | Spot::Prompt) => Spot::Start,
            _ if spot == Spot::Agent && self.here.reviews[self.here.focus].open && self.is_open(self.here.focus) => Spot::Review,
            _ => spot,
        };
        let before = std::mem::replace(&mut self.spot, spot);
        match (before, spot) {
            (Spot::Prompt, Spot::Prompt) => Task::none(),
            (_, Spot::Prompt) => operation::focus(PROMPT),
            (_, Spot::Review) => operation::focus(comment_id(self.here.focus)),
            (_, Spot::Start) => operation::focus(workspace::FOLDER),
            // A click on one of its fields has put the cursor there already.
            (_, Spot::Settings | Spot::Capture) => Task::none(),
            // Takes the cursor out of the prompt or the settings.
            (Spot::Prompt | Spot::Settings | Spot::Review, _) => operation::focus(Id::new("nothing")),
            _ => Task::none(),
        }
    }

    fn share(&self) {
        if let Some(sync) = &self.here.sync {
            let _ = sync.send(());
        }
    }

    /// The row of the roadmap that agent `i` claimed last.
    fn claimed(&self, i: usize) -> Option<&str> {
        let agent = self.here.project.as_ref()?.agent(i);
        self.here.board.claims.iter().rfind(|c| c.is_of(&agent)).map(|c| c.title.as_str())
    }

    /// Whether agent `i`'s work can be accepted or discarded: not while it is still changing.
    fn may_move(&self, i: usize) -> bool {
        self.is_open(i) && (self.here.work[i].any() || self.claimed(i).is_some()) && !self.here.states[i].busy() && !self.here.moving[i]
    }

    fn reload(&self) -> Task<Message> {
        let Some(project) = self.here.project.clone() else { return Task::none() };
        let open = std::array::from_fn(|i| self.is_open(i));
        away(move || history::load(&project, open).map(Arc::new), Message::History)
    }

    fn count(&mut self) -> Task<Message> {
        self.here.stale = true;
        let Some(project) = self.here.project.clone().filter(|_| self.extras.page == Some(Page::Graphs) && !self.here.counting) else {
            return Task::none();
        };
        (self.here.stale, self.here.counting) = (false, true);
        let specs = self.specs.clone();
        let count = move || {
            let names = specs.all.iter().map(|g| g.name.clone());
            (names.zip(facts::load(project.root(), &specs)).collect(), facts::commits_in(project.root()))
        };
        away(count, |(graphs, commits)| Message::Counted(graphs, commits))
    }

    fn usual(&self, n: usize) -> Option<usize> {
        self.specs.at(self.specs.default.get(n)?)
    }

    fn nine(&self) -> [Option<usize>; 9] {
        std::array::from_fn(|n| self.picks[n].as_ref().and_then(|p| self.specs.at(p)).or_else(|| self.usual(n)))
    }

    /// Puts graph `i` in the place of the open list. Where it was before gets the one it replaces.
    fn choose(&mut self, i: usize) {
        let Some(place) = self.picker.as_ref().map(|p| p.place) else { return };
        let mut now = self.nine();
        if let Some(other) = now.iter().position(|g| *g == Some(i)) {
            now[other] = now[place];
        }
        now[place] = Some(i);
        self.picks = std::array::from_fn(|n| {
            let own = now[n].filter(|_| now[n] != self.usual(n))?;
            Some(self.specs.all[own].name.clone())
        });
        self.remember();
    }

    fn remember(&self) {
        let mut words = vec![if self.extras.panel { "panel" } else { "-" }];
        if self.picks.iter().any(Option::is_some) {
            words.extend(self.picks.iter().map(|p| p.as_deref().unwrap_or("-")));
        }
        let words = words.join(" ");
        std::thread::spawn(move || {
            let file = view_file()?;
            std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/"))).map_err(|e| e.to_string())?;
            std::fs::write(file, words).map_err(|e| e.to_string())
        });
    }

    fn look(&mut self, i: usize) -> Task<Message> {
        if self.here.project.is_none() || !self.is_open(i) || std::mem::replace(&mut self.here.looking[i], true) {
            return Task::none();
        }
        later(Duration::from_millis(1500), Message::Look(i))
    }

    /// What agent `i`'s session is about, for commit messages.
    fn about(&self, i: usize) -> String {
        let Corner::Open { title, .. } = &self.here.corners[i] else { return String::new() };
        let plain = title.trim_start_matches(|c: char| !c.is_alphanumeric()).trim();
        match plain {
            "" | "Claude Code" => format!("work of {}", agent::name(i)),
            plain => plain.to_owned(),
        }
    }

    fn give(&mut self, order: Order) -> Task<Message> {
        self.here.notice = None;
        self.keys = order == Order::Keys && !self.keys;
        let closed = |app: &Self, who: &[usize]| {
            let names: Vec<_> = who.iter().filter(|&&i| !app.is_open(i)).map(|&i| agent::name(i)).collect();
            (!names.is_empty()).then(|| format!("Not open: {}", names.join(", ")))
        };
        match order {
            Order::Tell(who, message) => {
                // "all" means everyone who is there.
                if who.len() < 4 {
                    self.here.notice = closed(self, &who);
                }
                let who = who.into_iter().filter(|&i| self.is_open(i)).collect::<Vec<_>>();
                return Task::batch(who.into_iter().map(|i| self.tell(i, &message)).collect::<Vec<_>>());
            }
            Order::Run(who, command) => {
                if who.len() < 4 {
                    self.here.notice = closed(self, &who);
                }
                let who: Vec<_> = who.into_iter().filter(|&i| self.is_open(i)).collect();
                // Claude Code's own commands need it to be at rest.
                let (busy, free): (Vec<_>, Vec<_>) = who.into_iter().partition(|&i| command.is_slash() && self.here.states[i].busy());
                let tasks: Vec<_> = free.into_iter().map(|i| self.tell(i, &command.send)).collect();
                if !busy.is_empty() {
                    let names: Vec<_> = busy.into_iter().map(agent::name).collect();
                    self.here.notice = Some(format!("Still working: {}", names.join(", ")));
                }
                return Task::batch(tasks);
            }
            Order::Lead(line) => {
                let line = if self.program.is_empty() { crew::task(&line) } else { line };
                self.here.leads = true;
                if self.is_open(crew::LEAD) {
                    return self.tell(crew::LEAD, &line);
                }
                self.here.waits = Some(line);
                return self.give(Order::Open(vec![crew::LEAD]));
            }
            Order::Pull(i) => {
                let why = match () {
                    () if self.here.project.as_ref().is_none_or(|p| !p.git) => Some("This project is not on GitHub".to_owned()),
                    () if self.here.states[i].busy() => Some(format!("{} is still working", agent::name(i))),
                    () if !self.here.work[i].any() => Some(format!("{} has nothing new", agent::name(i))),
                    () if self.here.moving[i] => return Task::none(),
                    () => None,
                };
                if let (None, Some(project)) = (&why, self.here.project.clone()) {
                    self.here.moving[i] = true;
                    let about = self.about(i);
                    return away(move || github::pull(&project, i, &about), move |r| Message::Pulled(i, r));
                }
                self.here.notice = why;
            }
            Order::FixChecks(who) => {
                let news = &self.here.github;
                let failed = |i: usize| news.pulls[i].as_ref().filter(|p| p.open() && !p.failed.is_empty());
                let own = who.or_else(|| (0..4).find(|&i| failed(i).is_some())).and_then(|i| Some((i, failed(i)?)));
                let (to, text) = match own {
                    Some((i, pull)) => (i, github::fix(&pull.failed, &format!("your pull request #{}", pull.number))),
                    None => match news.commits.iter().find(|c| c.checks != github::Checks::None).filter(|c| !c.failed.is_empty()) {
                        Some(c) => {
                            let to = who.unwrap_or_else(|| self.aimed().free.first().copied().unwrap_or(self.here.focus));
                            (to, github::fix(&c.failed, &format!("commit {}", c.id.chars().take(9).collect::<String>())))
                        }
                        None => {
                            self.here.notice = Some("No failed checks on GitHub".into());
                            return Task::none();
                        }
                    },
                };
                self.here.notice = closed(self, &[to]);
                return self.tell(to, &text);
            }
            Order::File(who, name) => return self.show_file(who.unwrap_or(self.here.focus), name),
            Order::Which(what) => {
                self.here.notice = Some(format!("{what}: which agent?"));
            }
            Order::Stop(who) => {
                let mut stopped = Vec::new();
                for i in who {
                    let Corner::Open { session, .. } = &self.here.corners[i] else { continue };
                    if self.here.states[i].busy() || self.here.states[i] == State::Unknown {
                        session.send(&b"\x1b"[..]);
                        stopped.push(agent::name(i));
                    }
                }
                self.here.notice = Some(match stopped.is_empty() {
                    true => NOTHING.into(),
                    false => format!("Stopping {}", stopped.join(", ")),
                });
            }
            Order::Keys => {}
            Order::Graphs if self.extras.page == Some(Page::Graphs) => return self.go(Spot::Agent),
            Order::Graphs => {
                self.extras.page = Some(Page::Graphs);
                self.extras.timeline = false;
                let count = if self.here.stale { self.count() } else { Task::none() };
                return Task::batch([self.go(Spot::Graphs), count, self.paint()]);
            }
            Order::Settings if self.extras.page == Some(Page::Settings) => return self.go(Spot::Agent),
            Order::Settings => {
                self.extras.page = Some(Page::Settings);
                self.extras.timeline = false;
                self.draft = Draft { fonts: settings_page::fonts(), ..Draft::default() };
                self.draft_agents(self.here.place);
                // Takes the cursor out of the prompt.
                return Task::batch([operation::focus(Id::new("nothing")), self.go(Spot::Settings), self.paint()]);
            }
            Order::Images if self.extras.page == Some(Page::Images) => return self.go(Spot::Agent),
            Order::Images => return self.open_images(),
            Order::Roadmap => {
                self.extras.panel = !self.extras.panel;
                self.remember();
                return self.paint();
            }
            Order::Open(who) if matches!(who[..], [i] if self.is_open(i)) => return self.handle(Message::Focus(who[0])),
            Order::Open(who) => {
                self.here.full = false;
                let back = if self.extras.page.is_some() || self.extras.timeline { self.go(Spot::Agent) } else { Task::none() };
                let open = who.into_iter().map(|i| self.open(i)).collect::<Vec<_>>();
                self.remember_open();
                return Task::batch([back, Task::batch(open)]);
            }
            Order::Full(i) => match closed(self, &[i]) {
                None => return self.handle(Message::Full(i)),
                why => self.here.notice = why,
            },
            Order::Changes(i) => {
                if self.here.reviews[i].open {
                    return self.close_review(i);
                } else if let Some(project) = self.here.project.clone().filter(|_| self.is_open(i)) {
                    return away(move || project.changes(i), move |r| Message::Changes(i, r));
                }
            }
            Order::Accept(_) | Order::Discard(_) => {
                let (Order::Accept(i) | Order::Discard(i)) = order else { return Task::none() };
                if self.here.project.as_ref().is_some_and(|p| !p.git) {
                    self.here.notice = Some(project::SHARED.into());
                    return Task::none();
                }
                let nothing = matches!(order, Order::Accept(_)) && !self.here.work[i].any();
                if nothing || !self.may_move(i) {
                    self.here.notice = closed(self, &[i]).or_else(|| {
                        let why = if self.here.states[i].busy() { "is still working" } else { "has nothing new" };
                        Some(format!("{} {why}", agent::name(i)))
                    });
                } else if matches!(order, Order::Discard(_)) {
                    self.here.confirm = Some(i);
                    // The question is on the agent.
                    self.extras.timeline = false;
                } else if let Some(project) = self.here.project.clone() {
                    self.here.moving[i] = true;
                    self.here.outcome[i] = None;
                    let (about, claims) = (self.about(i), self.settings.claims);
                    let merged = self.here.github.pulls[i].clone().filter(|p| p.merged);
                    let accept = move || match merged.filter(|p| github::has_all(&project, i, p)) {
                        Some(_) => github::bring(&project, i, claims),
                        None => project.accept(i, &about, claims),
                    };
                    return away(accept, move |r| Message::Accepted(i, r));
                }
            }
        }
        Task::none()
    }

    /// Ends every agent, also those of projects opened before, and then AIDE. Only what another window
    /// has open stays.
    fn quit(&mut self) -> Task<Message> {
        let spaces = std::iter::once(&self.here).chain(self.other.as_deref());
        let own: Vec<String> = spaces.filter_map(|s| Some(s.project.as_ref()?.set())).collect();
        self.quitting = true;
        // Gone at once, while the agents close.
        self.tray = None;
        let hide = self.hide();
        let end = away(
            move || {
                let elsewhere = instance::elsewhere(&own);
                terminal::keep::end(|name| Project::set_of(name).is_some_and(|set| !elsewhere.contains(&set)))
            },
            Message::Ended,
        );
        Task::batch([hide, end])
    }

    /// Stops the agents of both workspaces.
    fn stop_all(&mut self) -> Task<Message> {
        let everyone = || Order::Stop((0..4).collect());
        let here = self.give(everyone());
        let Some(mut other) = self.other.take() else { return here };
        std::mem::swap(&mut self.here, &mut other);
        let there = self.give(everyone());
        std::mem::swap(&mut self.here, &mut other);
        if other.notice.as_deref().is_some_and(|n| n != NOTHING) {
            let (named, words) = (workspace::NAMES[other.place], other.notice.take().unwrap_or_default());
            let own = self.here.notice.take().filter(|n| n != NOTHING).map(|n| n + "   ").unwrap_or_default();
            self.here.notice = Some(format!("{own}{words} in {named}"));
        }
        self.other = Some(other);
        Task::batch([here, there])
    }

    /// Types a message into agent `i`, unless it is asking something.
    fn tell(&mut self, i: usize, message: &str) -> Task<Message> {
        let Corner::Open { session, run, .. } = &self.here.corners[i] else { return Task::none() };
        if self.here.states[i] == State::Waiting {
            self.here.notice = Some(format!("{} is waiting for your answer", agent::name(i)));
            return Task::none();
        }
        // Of a long one only the end is on the screen, because Claude Code's text box scrolls.
        let letters: Vec<char> = message.chars().filter(|c| !c.is_whitespace() && !c.is_control()).collect();
        let (first, last) = (&letters[..letters.len().min(16)], &letters[letters.len().saturating_sub(16)..]);
        let look_for: [String; 2] = [first.iter().collect(), last.iter().collect()];
        let screen = session.letters();
        let before = look_for.each_ref().map(|l| screen.matches(l.as_str()).count());
        session.paste(message);
        self.here.told[i] = message != "/clear";
        let delivery = Delivery { to: i, run: *run, look_for, before, tries: 0 };
        later(Duration::from_millis(120), Message::Deliver(delivery))
    }

    /// Presses Enter once the message is really in the agent's own prompt.
    fn deliver(&mut self, d: Delivery) -> Task<Message> {
        let Corner::Open { session, run, .. } = &self.here.corners[d.to] else { return Task::none() };
        if *run != d.run {
            return Task::none();
        }
        let screen = session.letters();
        // Claude Code shortens long pastes to a note like this one.
        let there = (0..2).any(|k| screen.matches(d.look_for[k].as_str()).count() > d.before[k]) || screen.contains("[Pastedtext");
        if there && self.here.states[d.to] != State::Waiting {
            session.send(&b"\r"[..]);
        } else if d.tries < 15 {
            let again = Delivery { tries: d.tries + 1, ..d };
            return later(Duration::from_millis(120), Message::Deliver(again));
        } else {
            self.here.notice = Some(format!("Not sent to {}. Press Enter there if your text is in it", agent::name(d.to)));
            if std::mem::take(&mut self.here.led[d.to]) {
                self.tell_lead(format!("{} did not get your message.", agent::name(d.to)));
            }
        }
        Task::none()
    }

    /// Kept until agent 1 asks for it, if it works with the others at all.
    fn tell_lead(&self, news: String) {
        if self.here.leads {
            let mut all = self.here.news.lock().unwrap_or_else(|e| e.into_inner());
            all.push(news);
            let old = all.len().saturating_sub(20);
            all.drain(..old);
        }
    }

    /// Does what agent 1 asks for. What only the person may do is not among it.
    fn crew(&mut self, call: crew::Call) -> Task<Message> {
        let mut task = Task::none();
        let done = if call.from == crew::LEAD {
            self.here.leads = true;
            match call.ask {
                crew::Ask::Show => Ok(self.crew_guide()),
                crew::Ask::News => Ok(String::new()),
                crew::Ask::Read(name) => self.mate(&name).map(|i| match self.here.said[i].as_str() {
                    "" => format!("{} has not said anything yet.", agent::name(i)),
                    said => said.chars().take(20_000).collect(),
                }),
                crew::Ask::Send(name, text) => self.mate(&name).and_then(|i| {
                    self.may_get(i, &text)?;
                    let from = agent::name(crew::LEAD);
                    let job = format!("From {from}: {}", text.trim());
                    if let Some(project) = &self.here.project {
                        claim::lend(project, i);
                    }
                    task = self.tell(i, &job);
                    self.here.led[i] = true;
                    self.here.notice = Some(format!("{from} to {}: {}", agent::name(i), master::short(&text, 80)));
                    Ok(format!("{} has it.", agent::name(i)))
                }),
                crew::Ask::End(name) => self.mate(&name).map(|i| {
                    if let Some(project) = &self.here.project {
                        claim::end_job(project, &project.agent(i));
                    }
                    self.here.led[i] = false;
                    format!("Taken back. Until {0} claims a row itself, it may change nothing.", agent::name(i))
                }),
            }
        } else {
            Err(format!("Only {} works with the others this way.", agent::name(crew::LEAD)))
        };
        let _ = call.answer.send(done);
        task
    }

    fn mate(&self, name: &str) -> Result<usize, String> {
        let others = || (1..4).map(agent::name).collect::<Vec<_>>().join(", ");
        let i = agent::named(name).filter(|&i| i != crew::LEAD).ok_or_else(|| format!("No such agent: {name}. There are {}.", others()))?;
        if self.is_open(i) { Ok(i) } else { Err(format!("{} is closed. Only the person opens agents.", agent::name(i))) }
    }

    fn may_get(&self, i: usize, text: &str) -> Result<(), String> {
        let name = agent::name(i);
        let drafting = matches!(&self.here.corners[i], Corner::Open { session, .. } if session.drafting());
        match self.here.states[i] {
            _ if crew::refused(text).is_some() => Err(crew::refused(text).unwrap_or_default().into()),
            State::Waiting => Err(format!("{name} is waiting for an answer from the person.")),
            State::Unknown => Err(format!("{name} is not ready yet.")),
            state if state.busy() || self.here.led[i] => Err(format!("{name} is still working.")),
            _ if self.here.moving[i] => Err(format!("{name}'s work is being accepted. Try again in a moment.")),
            _ if drafting => Err(format!("The person is typing to {name}.")),
            _ => Ok(()),
        }
    }

    fn crew_guide(&self) -> String {
        let agents: Vec<String> = (1..4)
            .map(|i| {
                let mut parts = vec![match self.here.states[i] {
                    _ if !self.is_open(i) => "closed".into(),
                    State::Waiting => "needs the person".into(),
                    State::Unknown => "not ready yet".into(),
                    state if state.busy() || self.here.led[i] => "working".into(),
                    _ => match &self.here.says[i] {
                        Some(says) => says.whole(),
                        None => "free".into(),
                    },
                }];
                if self.is_open(i) {
                    let task = self.here.steps[i].iter().rev().find(|s| s.act == steps::Act::Task);
                    parts.extend(task.map(|t| format!("last given \"{}\"", master::short(&t.words, 120))));
                }
                if self.here.work[i].any() {
                    parts.push(format!("{} that the person has not accepted yet", self.here.work[i].words()));
                }
                format!("- {}: {}", agent::name(i), parts.join(", "))
            })
            .collect();
        crew::guide(agent::name(crew::LEAD), &agents, self.here.project.as_ref().is_some_and(|p| p.git))
    }

    fn terminal(&mut self, i: usize, run: u32, event: Event) -> Task<Message> {
        let Corner::Open { session, title, run: now } = &mut self.here.corners[i] else {
            return Task::none();
        };
        // While quitting, which agents were open stays remembered for the next start.
        if *now != run || self.quitting {
            return Task::none();
        }
        match session.handle(event) {
            Reply::Nothing => {
                if let Some(choice) = session.answered().and_then(|(letters, key)| agent::limit_choice(&letters, &key)) {
                    return Task::batch([self.share_choice(i, &choice), self.look(i)]);
                }
            }
            Reply::Title(new) => *title = new,
            Reply::Copy(text) => return clipboard::write(text),
            Reply::CopySelected(text) => return clipboard::write_primary(text),
            Reply::Ended(why) => {
                if let Some(name) = self.bench.take() {
                    self.stats.get_mut().report(&name);
                    return iced::exit();
                }
                self.here.corners[i] = Corner::Empty;
                self.here.told[i] = false;
                if std::mem::take(&mut self.here.led[i]) {
                    self.tell_lead(format!("{} was closed.", agent::name(i)));
                }
                // Not trusted, or closed before that was said.
                if (0..4).all(|i| !self.is_open(i)) {
                    std::mem::take(&mut self.here.held).into_iter().for_each(|i| self.here.corners[i] = Corner::Empty);
                }
                let why = why.map(|w| format!(": {w}")).unwrap_or_default();
                let name = agent::name(i);
                self.here.notice =
                    Some(format!("{name} closed{why}"));
                self.settle();
                return Task::batch([self.paint(), self.reload()]);
            }
        }
        // It did something, so its files may have changed.
        self.look(i)
    }

    /// Has Claude Code go on with the whole conversation if it asks whether to. Resume on startup already says so.
    fn resume(&mut self, i: usize, run: u32, left: u8) -> Task<Message> {
        let Corner::Open { session, run: now, .. } = &self.here.corners[i] else { return Task::none() };
        if *now != run {
            return Task::none();
        }
        if let Some(key) = agent::resume_key(&session.letters()) {
            session.send(key.as_bytes());
        }
        self.watch(i, run, left)
    }

    /// Looks for that question `left` more times. Not from news of output, which comes once until the window is drawn, so
    /// the last of it can go unseen. On a thread, because every message costs the window work.
    fn watch(&self, i: usize, run: u32, left: u8) -> Task<Message> {
        let Corner::Open { session, .. } = &self.here.corners[i] else { return Task::none() };
        let letters = session.reader();
        let (tx, rx) = iced::futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            for left in (0..left).rev() {
                std::thread::sleep(LOOK);
                let Some(letters) = letters() else { return };
                if agent::resume_key(&letters).is_some() {
                    let _ = tx.unbounded_send(Message::Resume(i, run, left));
                    return;
                }
            }
        });
        Task::run(rx, |m| m)
    }

    /// The usage limit is the account's, so what the user chose in agent `i` goes to all that ask the same, now or soon.
    fn share_choice(&self, i: usize, choice: &agent::Choice) -> Task<Message> {
        let others = (0..4).filter(|&j| j != i).filter_map(|j| {
            let Corner::Open { session, run, .. } = &self.here.corners[j] else { return None };
            let (letters, run, choice) = (session.reader(), *run, choice.clone());
            let (tx, rx) = iced::futures::channel::mpsc::unbounded();
            std::thread::spawn(move || {
                for _ in 0..LOOKS {
                    let Some(letters) = letters() else { return };
                    if let Some(key) = agent::same_choice(&letters, &choice) {
                        let _ = tx.unbounded_send(Message::Limit(j, run, key));
                        return;
                    }
                    std::thread::sleep(LOOK);
                }
            });
            Some(Task::run(rx, |m| m))
        });
        Task::batch(others.collect::<Vec<_>>())
    }

    /// Takes the last agent out of the window. Its session stays, so it comes back as it was.
    fn remove(&mut self) -> Task<Message> {
        let there: Vec<_> = (0..4).filter(|&i| !matches!(self.here.corners[i], Corner::Empty)).collect();
        let &[_, .., i] = &there[..] else { return Task::none() };
        if !self.is_open(i) {
            return Task::none();
        }
        // Out of sight it could not be stopped, or answered.
        if self.here.states[i].busy() || self.here.moving[i] {
            self.here.notice = Some(format!("{} is still working", agent::name(i)));
            return Task::none();
        }
        self.here.corners[i] = Corner::Empty;
        self.here.told[i] = false;
        self.settle();
        self.remember_open();
        let there = if matches!(self.spot, Spot::Agent | Spot::Review) { self.go(Spot::Agent) } else { Task::none() };
        Task::batch([there, self.paint(), self.reload()])
    }

    fn remember_open(&self) {
        let Some(project) = self.here.project.clone() else { return };
        let open = std::array::from_fn(|i| !matches!(self.here.corners[i], Corner::Empty));
        std::thread::spawn(move || project.remember(open));
    }

    fn settle(&mut self) {
        if !self.is_open(self.here.focus) {
            self.here.full = false;
            self.here.focus = (0..4).find(|&i| self.is_open(i)).unwrap_or(self.here.focus);
        }
    }

    fn place(&self, places: &Places, area: Area) -> Rectangle {
        match area {
            Area::App => Rectangle::with_size(self.size),
            Area::Workspace => places.workspace,
            Area::Bar => places.bar,
            Area::Prompt => places.prompt,
            Area::Timeline => places.timeline,
            Area::Usage => places.usage,
            Area::Panel => places.panel,
            Area::Graphs => places.page,
            Area::Agent(i) => places.corners[i],
        }
    }

    /// Has every background that is missing or out of date painted, one at a time per area.
    fn paint(&mut self) -> Task<Message> {
        if self.behind {
            return Task::none();
        }
        let Some(dpi) = self.dpi else { return Task::none() };
        let places = self.places();
        let mut tasks = Vec::new();
        for area in Area::ALL {
            let (_, _, w, h) = screen::pixels(self.place(&places, area), dpi);
            let shown = w > 0 && h > 0 && (area != Area::Graphs || self.extras.page == Some(Page::Graphs));
            let Some(backdrop) = self.settings.at(area, self.here.place).filter(|_| shown).map(Backdrop::colored) else {
                self.painted.remove(&area);
                continue;
            };
            let done = |(wanted, _): &(Wanted, _)| wanted.0 == backdrop && wanted.1 == (w, h);
            if self.painting.contains(&area) || self.painted.get(&area).is_some_and(done) {
                continue;
            }
            self.painting.insert(area);
            let wanted = (backdrop, (w, h));
            let round = match area {
                Area::Agent(_) | Area::Prompt | Area::Timeline | Area::Panel => ui::ROUND * dpi,
                _ => 0.0,
            };
            let paint = move || (wanted.0.paint(wanted.1, round), wanted);
            tasks.push(away(paint, move |(r, wanted)| Message::Painted(area, wanted, r)));
        }
        tasks.push(self.load_images());
        if self.extras.page == Some(Page::Graphs) && !self.painting_sheet {
            let card = |i: usize| {
                let g = &self.specs.all[i];
                let graph = self.here.graphs.get(&g.name).cloned();
                charts::Card { title: g.title.clone(), form: g.form, hue: g.color, graph }
            };
            let cards = self.nine().iter().map(|g| g.map(card)).collect();
            // At half the pace of the scene, which is enough for them.
            let step = if self.look.alive() { self.breeze.0 / 2 } else { 0 };
            let wanted = charts::Wanted { size: places.page.size(), dpi, look: scene::lit(&self.look, self.weather), clear: self.settings.ui_opacity, step, cards };
            if self.sheet.as_ref().is_some_and(|sheet| sheet.wanted == wanted) {
                tasks.push(self.blow());
            } else {
                self.painting_sheet = true;
                tasks.push(away(move || Arc::new(charts::paint(wanted)), Message::Sheet));
            }
        }
        if self.extras.page == Some(Page::Graphs) && !self.painting_scene {
            match self.scene(places.page.size(), dpi) {
                None => self.scenery = None,
                Some(wanted) if self.scenery.as_ref().is_some_and(|s| s.0 == wanted) => tasks.push(self.blow()),
                Some(wanted) => {
                    self.painting_scene = true;
                    let paint = move || (scene::paint(&wanted), wanted);
                    tasks.push(away(paint, |(picture, wanted)| Message::Scenery(wanted, picture)));
                }
            }
        }
        Task::batch(tasks)
    }

    /// There is only one.
    fn view_window(&self, _: window::Id) -> Element<'_, Message> {
        self.view()
    }

    fn view(&self) -> Element<'_, Message> {
        let Some(dpi) = self.dpi else { return space().into() };
        let places = self.places();
        let picture = |area: Area| {
            let picture = self.painted.get(&area)?.1.clone()?;
            let shown = !matches!(area, Area::Agent(i) if !places.shows(i));
            shown.then(|| (self.place(&places, area), picture))
        };
        let level = |areas: &[Area]| areas.iter().filter_map(|&a| picture(a)).collect();
        let backdrops =
            [level(&[Area::App]), level(&[Area::Workspace]), level(&Area::ALL[2..])];

        let line = |place, line, thick, round| screen::Frame { place, line, thick, round, fill: Color::TRANSPARENT };
        let mut frames = Vec::new();
        let mut rings = Vec::new();
        // Without the desktop's frame nothing else marks the edge.
        if self.own_frame && !self.maximized {
            frames.push(line(Rectangle::with_size(self.size), style::accent().scale_alpha(0.3), 1.0, 0.0));
        }
        for i in (0..4).filter(|&i| places.shows(i)) {
            let (place, color) = (places.corners[i], agent::color(i));
            let (shade, thick) = match (i == self.here.focus, self.spot) {
                _ if self.here.states[i] == State::Waiting => (style::attention(), 2.0),
                (true, Spot::Agent | Spot::Review) => (color, 1.0),
                _ => (color.scale_alpha(0.3), 1.0),
            };
            if self.here.states[i] == State::Waiting && !(i == self.here.focus && matches!(self.spot, Spot::Agent | Spot::Review)) {
                rings.push(Ring { id: 1 + i, place, color: style::attention() });
            }
            frames.push(line(place, shade, thick, ui::ROUND));
        }
        for (spot, place) in [(Spot::Prompt, places.prompt), (Spot::Timeline, places.timeline)] {
            if place.width > 0.0 {
                let shade = if self.spot == spot { style::accent() } else { style::accent().scale_alpha(0.3) };
                let fill = if spot == Spot::Prompt { style::ink().scale_alpha(0.035) } else { Color::TRANSPARENT };
                frames.push(screen::Frame { fill, ..line(place, shade, 1.0, ui::ROUND) });
            }
        }
        if places.panel.width > 0.0 {
            frames.push(line(places.panel, style::accent().scale_alpha(0.3), 1.0, ui::ROUND));
        }
        let i = self.here.focus;
        let (place, color) = match self.spot {
            Spot::Agent | Spot::Review if places.shows(i) && self.here.states[i] == State::Waiting => (places.corners[i], style::attention()),
            Spot::Agent | Spot::Review if places.shows(i) => (places.corners[i], agent::color(i)),
            Spot::Agent | Spot::Review => (Rectangle::default(), Color::TRANSPARENT),
            Spot::Prompt => (places.prompt, style::accent()),
            Spot::Timeline => (places.timeline, style::accent()),
            _ => (Rectangle::default(), Color::TRANSPARENT),
        };
        if place.width > 0.0 {
            rings.push(Ring { id: glow::FOCUS, place, color });
        }
        let page = match self.extras.page {
            Some(Page::Graphs) => self.graphs_page(dpi),
            Some(Page::Settings) => self.settings_page(),
            Some(Page::Images) => self.images_page(dpi),
            _ if self.asks_project() => self.start_page(),
            _ => space().into(),
        };
        let overlay = self.keys.then(|| self.overlay(&places, dpi));
        if overlay.is_none() {
            self.overlay.take();
        }
        let mut children = vec![
            self.bar(),
            self.prompt_line(),
            self.timeline(dpi),
            self.usage_line(),
            self.panel(),
            page,
        ];
        children.extend((0..4).map(|i| self.corner(i, dpi)));
        screen::Screen {
            places,
            dpi,
            spot: self.spot,
            focus: self.here.focus,
            backdrops,
            frames,
            rings,
            workspace: self.here.place,
            children,
            overlay,
            on_close: || Message::CloseKeys,
            on_key: app_key,
            on_press: Message::Spot,
        }
        .into()
    }

    /// The keys over the window, painted again only when something in them changed.
    fn overlay(&self, places: &Places, dpi: f32) -> Handle {
        let now = hotkeys::Now {
            open: std::array::from_fn(|i| self.is_open(i)),
            extras: self.extras,
        };
        let labels = hotkeys::labels(self.size, places, &now);
        let mut kept = self.overlay.borrow_mut();
        match &*kept {
            Some((size, d, l, picture)) if (*size, *d) == (self.size, dpi) && *l == labels => picture.clone(),
            _ => {
                let picture = hotkeys::paint(self.size, places.workspace, &labels, dpi);
                *kept = Some((self.size, dpi, labels, picture.clone()));
                picture
            }
        }
    }

    fn graphs_page(&self, dpi: f32) -> Element<'_, Message> {
        let Some(page) = &self.sheet else { return space().into() };
        let sheet = graphs::Sheet { page: page.clone(), scene: self.scenery.as_ref().map(|s| s.1.clone()), dpi, version: self.sheets };
        let Some(picker) = &self.picker else { return sheet.into() };
        let titles = self.specs.all.iter().map(|g| g.title.as_str());
        let size = self.places().page.size();
        let list = picker.view(size, titles, self.nine()[picker.place], self.usual(picker.place), Message::Choose);
        let around = mouse_area(space().width(Length::Fill).height(Length::Fill)).on_press(Message::ClosePicker);
        stack![sheet, around, list].into()
    }

    /// What agent `i` does, or what it said when it stopped.
    fn state_words(&self, i: usize) -> String {
        match (self.here.states[i], &self.here.says[i]) {
            (State::Finished, Some(says)) => says.words(),
            (state, _) => state.words().into(),
        }
    }

    fn bar(&self) -> Element<'_, Message> {
        let mut line = row![].spacing(8).align_y(MIDDLE);
        for i in 0..4 {
            let color = agent::color(i);
            let open = self.is_open(i);
            let words: String = match (&self.here.corners[i], self.here.states[i]) {
                (Corner::Empty, _) => "open it".into(),
                (Corner::Opening, _) if self.here.held.contains(&i) => "waits".into(),
                (Corner::Opening, _) => "opening".into(),
                _ => self.state_words(i),
            };
            let words = text(words).size(12).color(if open && self.here.states[i] == State::Waiting { style::attention() } else { style::quiet() });
            let name = text(agent::name(i)).size(13).color(color);
            let mut inside = row![self.light(i), name].spacing(7).align_y(MIDDLE);
            // In a narrow window the light says it alone.
            if self.size.width >= 820.0 {
                inside = inside.push(words);
            }
            let press = if open { Message::Focus(i) } else { Message::Give(Order::Open(vec![i])) };
            line = line.push(ui::button_in(inside, color, if i == self.here.focus && open { Kind::On } else { Kind::Bare }).padding([4, 11]).on_press(press));
        }
        let line = line.push(space::horizontal());
        let line = match &self.other {
            Some(other) => {
                let mut both = [&self.here, &**other];
                both.sort_by_key(|s| s.place);
                line.push(row(both.map(|s| self.workspace_light(s))).spacing(2))
            }
            None => line,
        };
        let settings = ui::words("Settings");
        let open = self.extras.page == Some(Page::Settings);
        let settings = ui::button_in(settings, style::ink(), if open { Kind::On } else { Kind::Bare }).padding([4, 11]).on_press(Message::Give(Order::Settings));
        let line = line.push(settings);
        if !self.own_frame {
            return container(line).padding([0, 8]).center_y(Length::Fill).into();
        }
        let line = line.push(frame::buttons(self.maximized, Message::Frame));
        // What is free of buttons is the title bar.
        mouse_area(container(line).padding([0, 8]).center_y(Length::Fill))
            .on_drag(Message::Frame(frame::Act::Move))
            .on_double_press(Message::Frame(frame::Act::Maximize))
            .on_right_press(Message::Frame(frame::Act::Menu))
            .into()
    }

    /// Filled for the one on show. Yellow if an agent in the other one needs the user.
    fn workspace_light(&self, of: &Space) -> Element<'_, Message> {
        let now = style::now();
        let color = style::color(style::accents(now.lines)[of.place]);
        let here = of.place == self.here.place;
        let color = if !here && of.needs_you() { style::attention() } else { color };
        ui::button_in(lamp(color, here || of.needs_you()), color, Kind::Bare).padding([7, 6]).on_press(Message::Visit(of.place)).into()
    }

    /// Filled: working. Yellow: needs the user. Hollow: idle.
    fn light(&self, i: usize) -> Element<'_, Message> {
        match (self.is_open(i), self.here.states[i]) {
            (false, _) => lamp(style::quiet().scale_alpha(0.5), false),
            (_, State::Waiting) => lamp(style::attention(), true),
            (_, State::Working) => lamp(agent::color(i), true),
            _ => lamp(agent::color(i), false),
        }
    }

    fn prompt_line(&self) -> Element<'_, Message> {
        let suggestion = self.suggestion().map(|(_, words)| words).unwrap_or_default();
        let input = text_input(&suggestion, &self.here.prompt)
            .id(PROMPT)
            .on_input(Message::Prompt)
            .on_submit(Message::Submit)
            .size(14)
            .padding(0)
            .style(|_, _| bare_input());
        let mut line = row![text(">").size(16).color(style::accent()), input].spacing(10).align_y(MIDDLE);
        let waiting = (0..4).find(|&i| self.is_open(i) && self.here.states[i] == State::Waiting);
        if let Some((_, Err(why))) = &self.here.offer {
            line = line.push(text(why.as_str()).size(12).color(style::ink()).wrapping(text::Wrapping::None));
        } else if let Some((_, Ok(project))) = &self.here.offer {
            let busy: Vec<_> = (0..4).filter(|&i| self.is_open(i) && self.here.states[i].busy()).map(agent::name).collect();
            let going = if busy.is_empty() { String::new() } else { format!(" Still working here: {}.", busy.join(", ")) };
            let question = match self.also_in(project) {
                Some(there) => format!("{} is already open in {there}. Open it here too?{going} [Y/n]", project.name),
                None => format!("Set project to {}?{going} [Y/n]", project.name),
            };
            line = line.push(text(question).size(12).color(style::attention()).wrapping(text::Wrapping::None));
        } else if let Some(order) = self.order().filter(|_| !self.asks_project()) {
            let mut what: String = order.verb().chars().take(60).collect();
            if what.len() < order.verb().len() {
                what.push('…');
            }
            line = line.push(ui::words(what).size(12).color(style::quiet()));
            match order.who() {
                who if who.len() == 4 => line = line.push(ui::words("all").size(12).color(style::ink())),
                who => {
                    for &i in who {
                        line = line.push(ui::words(agent::name(i)).size(12).color(agent::color(i)));
                    }
                }
            }
        } else if let Some(asked) = self.here.asked.last() {
            let words = format!("{} …", master::short(asked, 60));
            line = line.push(text(words).size(12).color(style::quiet()).wrapping(text::Wrapping::None));
        } else if let Some(notice) = &self.here.notice {
            line = line.push(text(notice.as_str()).size(12).color(style::ink()).wrapping(text::Wrapping::None));
        } else if let Some(i) = waiting {
            let words = text(format!("{} needs you", agent::name(i))).size(12);
            line = line.push(ui::button_in(words, style::attention(), Kind::Main).padding([4, 11]).on_press(Message::Focus(i)));
        }
        container(line).padding([0, 12]).center_y(Length::Fill).into()
    }

    fn usage_line(&self) -> Element<'_, Message> {
        let now = usage::now();
        let quiet = |words: String| text(words).size(12).color(style::quiet());
        let mut line = row![].spacing(18).align_y(MIDDLE);
        let account = &self.here.usage.account;
        let limits = [("5 hours", account.five_hours), ("Week", account.week), ("Spend", account.spend)];
        for (name, meter) in limits {
            let Some(meter) = meter else { continue };
            let mut one = gauge(name, meter.at(now), None, style::accent(), 70.0);
            if meter.resets > now {
                one = one.push(quiet(format!("until {}", usage::moment(meter.resets, now))));
            }
            line = line.push(one);
        }
        if limits.iter().all(|(_, m): &(&str, Option<Meter>)| m.is_none()) && self.program.is_empty() {
            line = line.push(quiet("Your usage shows after the first answer".into()));
        }
        if let Some((label, end)) = self.plan.promotion(now) {
            let until = usage::moment(end - 1, now);
            line = line.push(row![text(label).size(12).color(style::attention()), quiet(format!("until {until}"))].spacing(7));
        }
        line = line.push(space::horizontal());
        let bar = if self.size.width < 1300.0 { 0.0 } else { 44.0 };
        let open: Vec<_> = (0..4).filter(|&i| self.is_open(i)).collect();
        if !open.is_empty() && self.program.is_empty() {
            line = line.push(quiet("Context".into()));
        }
        for i in open.into_iter().filter(|_| self.program.is_empty()) {
            let session = &self.here.usage.sessions[i];
            let used = session.context.unwrap_or(0.0);
            let tokens = session.tokens.filter(|_| self.in_tokens).map(usage::tokens);
            let value = tokens.unwrap_or_else(|| format!("{used:.0}%"));
            line = line.push(gauge(agent::name(i), used, Some(value), agent::color(i), bar));
        }
        container(line).padding([0, 8]).center_y(Length::Fill).width(Length::Fill).clip(true).into()
    }

    fn panel(&self) -> Element<'_, Message> {
        if self.places().panel.width == 0.0 {
            return space().into();
        }
        let board = &self.here.board;
        if !board.docs {
            let key = keys::now().of(Act::Roadmap).words();
            let words = [
                ("No docs yet", 13, style::accent()),
                ("Initialize this project by telling an agent", 12, style::ink()),
                (docs::INIT, 13, style::attention()),
                ("or add your own as DOCS/ROADMAP.md and DOCS/CHANGELOG.md.", 12, style::ink()),
            ];
            let lines = words.into_iter().map(|(words, size, color)| text(words).size(size).color(color).into());
            let hide = text(format!("{key} hides this panel.")).size(12).color(style::quiet());
            return container(column(lines).push(hide).spacing(9)).padding([11, 14]).into();
        }
        let parts = [
            ("Recent changes", &board.changes, agent::color(0)),
            ("In progress", &board.doing, agent::color(2)),
            ("Ready for you to check", &board.check, style::attention()),
            ("To do", &board.todo, style::accent()),
        ];
        let small = |words: &str, color: Color| text(words.to_owned()).size(12).color(color);
        let claims = board.claims.iter().filter(|c| !c.done).map(|c| {
            let own = |i: &usize| c.mine && self.here.project.as_ref().is_some_and(|p| p.agent(*i) == c.agent);
            let agent = (0..4).find(own);
            let (who, color) = agent.map_or((c.owner.as_str(), style::quiet()), |i| (agent::name(i), agent::color(i)));
            column![small(&c.title, style::ink()), small(who, color)].width(Length::Fill).into()
        });
        let mut claims: Vec<Element<_>> = claims.collect();
        let mut list = column![].spacing(5).width(Length::Fill);
        for (at, (name, items, color)) in parts.into_iter().enumerate() {
            let begun = name == "In progress" && !claims.is_empty();
            if items.is_empty() && !begun {
                continue;
            }
            let count = items.len() + if begun { claims.len() } else { 0 };
            let mut head = row![text(name).size(13).font(ui::bold()).color(color)].spacing(8).align_y(MIDDLE);
            if at > 0 {
                head = head.push(small(&count.to_string(), style::quiet()));
            }
            list = list.push(head);
            if begun {
                list = list.extend(std::mem::take(&mut claims));
            }
            let mut date = String::new();
            for item in items {
                let (mark, words) = board::split(item);
                if at == 0 && !mark.is_empty() && mark != date {
                    list = list.push(small(&mark, style::quiet()));
                    date.clone_from(&mark);
                }
                let words = small(words, style::ink()).width(Length::Fill);
                list = list.push(match at == 0 || mark.is_empty() {
                    true => row![words],
                    false => row![small(&mark, style::quiet()).width(24), words],
                });
            }
            list = list.push(space().height(12));
        }
        if board.done > 0 {
            list = list.push(small(&format!("{} done", board.done), style::quiet()));
        }
        let list = container(list).padding(iced::Padding { top: 6.0, right: 16.0, bottom: 6.0, left: 14.0 });
        // The scrollbar stays clear of the round corners.
        container(ui::scroll(list)).padding([5, 1]).into()
    }

    fn timeline(&self, dpi: f32) -> Element<'_, Message> {
        let Some(history) = &self.here.history else { return space().into() };
        let notes = std::array::from_fn(|i| {
            let mut note = format!("{}  {}", agent::name(i), self.state_words(i));
            if self.here.work[i].any() {
                note += &format!("  {}", self.here.work[i].words());
            }
            if let Some(pull) = &self.here.github.pulls[i] {
                note += &format!("  {}", pull.words());
            }
            note
        });
        let board = &self.here.board;
        let ahead = std::array::from_fn(|i| match self.here.states[i].busy() {
            true => {
                let git = self.here.project.as_ref().is_some_and(|p| p.git);
                let due = steps::Due {
                    tests: board.tests,
                    docs: board.docs,
                    claimed: self.claimed(i).is_some(),
                    unsaved: git && self.here.work[i].files > 0,
                    git,
                    lead: self.here.led[i].then(|| agent::name(crew::LEAD)),
                };
                steps::ahead(&self.here.steps[i], &self.here.coming[i], due)
            }
            false => Vec::new(),
        });
        let next = board.doing.iter().chain(&board.todo).take(NEXT).cloned().collect();
        timeline::Timeline { history, version: self.version, states: self.here.states, notes, ahead, overlaps: in_use::overlaps(&self.here.using), next, dpi, full: self.extras.timeline }.into()
    }

    fn corner(&self, i: usize, dpi: f32) -> Element<'_, Message> {
        let Corner::Open { session, title, .. } = &self.here.corners[i] else {
            return space().into();
        };
        let color = agent::color(i);
        let review = Some(&self.here.reviews[i]).filter(|r| r.open);
        let press = |label: &str, color, kind| ui::button_in(ui::words(label).size(12), color, kind).padding([2, 9]);
        let name = text(agent::name(i)).size(13).color(color);
        let mut strip = row![self.light(i), name].spacing(8).align_y(MIDDLE);
        if self.here.confirm == Some(i) {
            let question = match self.claimed(i).filter(|_| !self.here.work[i].any()) {
                Some(title) => format!("Give back \"{title}\"?"),
                None => format!("Throw away {}?", self.here.work[i].words()),
            };
            strip = strip
                .push(container(text(question).size(12).color(style::attention())).clip(true).width(Length::Fill))
                .push(press("Discard", style::attention(), Kind::Main).on_press(Message::ReallyDiscard(i)))
                .push(press("Keep", style::ink(), Kind::Plain).on_press(Message::Keep));
        } else {
            let plain = title.trim_start_matches(|c: char| !c.is_alphanumeric()).trim();
            let session = &self.here.usage.sessions[i];
            let quiet = |words: String| text(words).size(12).color(style::quiet()).wrapping(text::Wrapping::None);
            let mut about = row![].spacing(12);
            if !session.model.is_empty() {
                about = about.push(quiet(format!("{} {}", session.model, session.effort).trim_end().to_owned()));
            }
            // Until the session has a subject, its name says nothing.
            if !matches!(plain, "" | "Claude Code") {
                about = about.push(quiet(plain.to_owned()));
            }
            strip = match &self.here.outcome[i] {
                Some((words, merged)) => {
                    let color = if *merged { style::ink() } else { style::attention() };
                    strip.push(container(text(words.as_str()).size(12).color(color).wrapping(text::Wrapping::None)).clip(true).width(Length::Fill))
                }
                None => strip.push(container(about).clip(true).width(Length::Fill)),
            };
            if self.here.work[i].any() || review.is_some() {
                // A narrow window has no room for all of it, and the buttons matter most.
                let narrow = self.places().corners[i].width < 620.0;
                let work = self.here.work[i].words();
                let work = if narrow { work.replace(" changed", "") } else { work };
                let label = if review.is_some() { "Back to agent".into() } else { work };
                let look = Message::Give(Order::Changes(i));
                let label = text(label).size(12).wrapping(text::Wrapping::None);
                let [red, green, ..] = self.look.hues;
                let tests = match steps::tested(&self.here.steps[i]) {
                    // Other programs than Claude Code say nothing about their tests.
                    _ if !self.here.work[i].any() || self.here.steps[i].is_empty() => None,
                    Tested::Passed => Some(("Tests passed", style::color(green))),
                    Tested::Failed => Some(("Tests failed", style::color(red))),
                    Tested::Old => Some(("Changed since tests", style::quiet())),
                    Tested::Never => Some(("Not tested", style::quiet())),
                };
                if let Some((words, color)) = tests.filter(|_| narrow) {
                    let ran = matches!(words, "Tests passed" | "Tests failed");
                    strip = strip.push_maybe(ran.then(|| lamp(color, true)));
                } else if let Some((words, color)) = tests {
                    strip = strip.push(text(words).size(12).color(color).wrapping(text::Wrapping::None));
                }
                if let Some(pull) = &self.here.github.pulls[i] {
                    use github::Checks;
                    let (light, words) = match pull.checks {
                        _ if !pull.open() => (style::quiet(), pull.words()),
                        Checks::Passed => (style::color(green), pull.words()),
                        Checks::Failed => (style::color(red), pull.words()),
                        _ => (style::quiet(), pull.words()),
                    };
                    let words = if narrow { format!("#{}", pull.number) } else { words };
                    let inside = row![lamp(light, pull.checks != Checks::Running), text(words).size(12).wrapping(text::Wrapping::None)];
                    let inside = inside.spacing(6).align_y(MIDDLE);
                    strip = strip.push(ui::button_in(inside, light, Kind::Bare).padding([2, 7]).on_press(Message::Browse(pull.url.clone())));
                    if pull.open() && pull.checks == Checks::Failed {
                        strip = strip.push(press("Fix", style::ink(), Kind::Plain).on_press(Message::Give(Order::FixChecks(Some(i)))));
                    }
                }
                strip = strip
                    .push(ui::button_in(label, color, if review.is_some() { Kind::On } else { Kind::Bare }).padding([2, 9]).on_press(look))
                    .push_maybe(self.here.moving[i].then(|| quiet("Merging…".into())))
                    .push_maybe(match self.here.reviews[i].count() {
                        0 => None,
                        1 => Some(press("Send 1 comment", style::accent(), Kind::Main).on_press(Message::SendComments(Some(i)))),
                        n => Some(press(&format!("Send {n} comments"), style::accent(), Kind::Main).on_press(Message::SendComments(Some(i)))),
                    });
            }
        }

        let strip = container(strip).padding([0, 8]).center_y(STRIP).width(Length::Fill).clip(true).style(move |_| {
            let border = Border { radius: iced::border::top(ui::ROUND), ..Border::default() };
            container::Style { background: Some(color.scale_alpha(0.07).into()), border, ..Default::default() }
        });
        if let Some(review) = review {
            let sheet = review::Sheet {
                review,
                color,
                font: self.font_name(),
                size: self.text_size(),
                on_press: Box::new(move |on, control| Message::Review(i, on, control)),
            };
            let place = review.place().unwrap_or_default();
            let place = container(text(place).size(12).color(color).wrapping(text::Wrapping::None)).max_width(220).clip(true);
            let input = text_input("Comment on this line", &review.typed)
                .id(comment_id(i))
                .on_input(move |words| Message::Comment(i, words))
                .on_submit(Message::KeepComment)
                .size(13)
                .padding(0)
                .style(|_, _| bare_input());
            let line = container(row![place, input].spacing(10).align_y(MIDDLE)).padding([0, 10]).center_y(30);
            let sheet = container(sheet).padding(iced::Padding { top: 2.0, right: 2.0, bottom: 2.0, left: 2.0 });
            // More children than a terminal has, so that the two do not share their widget state.
            return column![strip, space(), sheet, line].into();
        }
        let terminal = Terminal {
            session,
            // Alpha stands for the whole window here: every frame draws it once.
            stats: (i == 0).then_some(&self.stats),
            font: self.font_name(),
            size: self.text_size(),
            dpi,
            plain: true,
            active: i == self.here.focus && self.spot == Spot::Agent,
            on_press: Some(Message::Focus(i)),
            reserved,
            files: self.here.project.as_ref().and_then(|p| Some((p.place(i).ok()?, Message::ShowFile as fn(_, _) -> _))),
        };
        let terminal = container(terminal).padding(iced::Padding { top: 4.0, right: 6.0, bottom: 6.0, left: 8.0 });
        column![strip, terminal].into()
    }
}

/// The key someone pressed for `act`, if it can have it.
fn new_key(act: Act, key: &Physical, mods: Modifiers) -> Result<Combo, String> {
    let Physical::Code(code) = key else { return Err("That key cannot be used.".into()) };
    let combo = Combo::new(*code, mods)?;
    match keys::now().act(key, mods).filter(|other| *other != act) {
        Some(other) => Err(format!("{} is taken by {}", combo.words(), other.words())),
        None => Ok(combo),
    }
}

fn open_file(path: &Path) -> Result<(), String> {
    let quiet = std::process::Stdio::null;
    let mut child = std::process::Command::new("xdg-open")
        .arg(path)
        .stdin(quiet())
        .stdout(quiet())
        .stderr(quiet())
        .spawn()
        .map_err(|e| format!("could not open {}: {e}", path.display()))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Where a comment on agent `i`'s changes is typed.
fn comment_id(i: usize) -> Id {
    Id::from(format!("comment{i}"))
}

/// A field without a frame, because what is around it has one.
fn bare_input() -> text_input::Style {
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        icon: style::quiet(),
        placeholder: style::quiet().scale_alpha(0.7),
        value: style::ink(),
        selection: style::accent().scale_alpha(0.4),
    }
}

/// For the parts Iced draws by itself, such as scroll bars.
fn theme() -> Theme {
    let now = style::now();
    let palette = iced::theme::Palette {
        background: style::color(now.ground),
        text: style::ink(),
        primary: style::accent(),
        // Nothing uses these: red and green mean failing and passing.
        success: style::accent(),
        warning: style::attention(),
        danger: style::attention(),
    };
    Theme::custom("AIDE", palette)
}

const MIDDLE: iced::alignment::Vertical = iced::alignment::Vertical::Center;

fn lamp<'a>(color: Color, on: bool) -> Element<'a, Message> {
    glow::Lamp { color, on }.into()
}

/// A name, a bar and a percentage. Brighter when little is left; red and green are for tests.
/// A `value` of its own changes now and then, so it has the same room each time.
fn gauge<'a>(name: &'a str, percent: f64, value: Option<String>, color: Color, width: f32) -> iced::widget::Row<'a, Message> {
    let color = if percent >= 80.0 { style::attention() } else { color };
    let full = (percent / 100.0).clamp(0.0, 1.0) as f32;
    // Something used always shows.
    let full = if percent > 0.0 { (full * width).max(2.0) } else { 0.0 };
    let filled = |color: Color| move |_: &Theme| container::Style {
        background: Some(color.into()),
        border: Border { radius: 2.0.into(), ..Default::default() },
        ..Default::default()
    };
    let mut line = row![text(name).size(12).color(style::ink())].spacing(7).align_y(MIDDLE);
    if width > 0.0 {
        let inside = container(space()).width(full).height(6).style(filled(color));
        line = line.push(container(inside).width(width).height(6).style(filled(color.scale_alpha(0.18))));
    }
    let room = if value.is_some() { Length::Fixed(58.0) } else { Length::Shrink };
    let value = value.unwrap_or_else(|| format!("{percent:.0}%"));
    line.push(text(value).size(12).color(color).width(room).wrapping(text::Wrapping::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_fits_its_screen() {
        assert_eq!(fitting(USUAL, Size::new(2560.0, 1440.0)), None);
        assert_eq!(fitting(USUAL, Size::new(1920.0, 1080.0)), None);
        // The same screen at 125%, and a laptop's.
        assert_eq!(fitting(USUAL, Size::new(1536.0, 864.0)), Some(Size::new(1536.0 * 0.95, 784.0)));
        assert_eq!(fitting(USUAL, Size::new(1366.0, 768.0)), Some(Size::new(1366.0 * 0.95, 688.0)));
    }
}
