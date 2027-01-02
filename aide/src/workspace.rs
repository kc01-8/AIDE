//! A workspace: one project with up to four agents. There are two, Blue and Violet. The second one is
//! there only from when it is looked at, and stays only if an agent was opened in it.

use crate::github;
use crate::review::Review;
use crate::instance;
use crate::project::Project;
use crate::says::Says;
use crate::ui::{self, Kind, words};
use crate::{App, Corner, MIDDLE, Message, agent, board, style, usage};
use crate::timeline::history::History;
use crate::facts::Graph;
use crate::steps::{Coming, Step};
use iced::widget::{column, container, row, text};
use iced::{Element, Length};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const NAMES: [&str; 2] = ["Blue", "Violet"];
/// The field on the page that asks for a project.
pub const FOLDER: &str = "folder";
/// More than this is not worth looking through.
const MOST: usize = 40;

pub struct Space {
    /// Never used twice, so that late news does not reach a later one in the same place.
    pub serial: u32,
    /// 0 for Blue, 1 for Violet.
    pub place: usize,
    /// What belongs to this space runs for as long as this is there.
    pub alive: Arc<()>,
    /// None while measuring, and until one is chosen.
    pub project: Option<Project>,
    pub corners: [Corner; 4],
    /// They open once Claude Code was told in another one that the project is trusted.
    pub held: Vec<usize>,
    pub focus: usize,
    pub full: bool,
    pub prompt: String,
    pub states: [agent::State; 4],
    pub work: [agent::Work; 4],
    /// A look at an agent's work is coming up, so later news need not ask for one.
    pub looking: [bool; 4],
    pub moving: [bool; 4],
    /// What became of an Accept, shown on the agent until it works again. False if it did not go through.
    pub outcome: [Option<(String, bool)>; 4],
    pub confirm: Option<usize>,
    pub usage: usage::Usage,
    pub board: board::Board,
    pub graphs: HashMap<String, Graph>,
    /// Commits, as counted with the graphs.
    pub commits_made: usize,
    pub counting: bool,
    pub stale: bool,
    pub history: Option<Arc<History>>,
    /// The same without what the agents did since their last commits.
    pub commits: Option<Arc<History>>,
    pub steps: [Vec<Step>; 4],
    pub coming: [Coming; 4],
    /// The files each agent is changing, the last one at the end.
    pub using: [Vec<String>; 4],
    /// What they said about that when they stopped.
    pub says: [Option<Says>; 4],
    /// Their changes, with comments on them.
    pub reviews: [Review; 4],
    /// What each agent said last.
    pub said: [String; 4],
    /// Work that agent 1 gave them and has not heard back about.
    pub led: [bool; 4],
    /// Whether agent 1 works with the others, and what it has not heard yet.
    pub leads: bool,
    pub news: Arc<Mutex<Vec<String>>>,
    /// For agent 1, once it is there to read it.
    pub waits: Option<String>,
    /// A line that Claude suggested, as long as nobody finished anything since.
    pub idea: Option<(u32, String)>,
    /// Who gets a line without a name, once there is one: an agent, or 4 for all.
    pub aim: Option<usize>,
    /// The user picked them, so commands go there too.
    pub chosen: bool,
    /// Lines the master prompt has not answered yet.
    pub asked: Vec<String>,
    /// Exact commands that wait for an Enter, and the lines they come from.
    pub checks: VecDeque<(String, String)>,
    pub sent: String,
    /// The exact command that was written out, and what was typed before that.
    pub replaced: Option<(String, String)>,
    /// Suggestions the user did something else than, with how often the agent had finished then.
    pub passed: HashSet<(crate::Hint, usize, u32)>,
    pub finished: [u32; 4],
    /// Was sent something from the prompt, so it is not a fresh agent any more.
    pub told: [bool; 4],
    pub notice: Option<String>,
    /// The project whose folder was pasted, after that line. The user is asked whether to go there. Or
    /// why that cannot be.
    pub offer: Option<(String, Result<Project, String>)>,
    /// Has the claims compared with the Git server now rather than later.
    pub sync: Option<std::sync::mpsc::Sender<()>>,
    /// Pull requests and checks, and how to have them looked at now.
    pub github: github::News,
    pub look_up: Option<std::sync::mpsc::Sender<()>>,
    pub start: Start,
}

/// The page that asks for a project.
#[derive(Debug, Default)]
pub struct Start {
    pub typed: String,
    /// The folder AIDE was started in or with.
    pub current: Option<PathBuf>,
    /// Projects used before and when, the last one first.
    pub recent: Vec<(i64, PathBuf)>,
    pub at: usize,
    /// Those that are open already, here or in another window.
    pub running: Vec<PathBuf>,
    /// One that is open in the other workspace, and the agent to open, until the user said that this is meant.
    pub twice: Option<(Project, Option<usize>)>,
    /// Why it was not opened.
    pub wrong: Option<String>,
}

impl Space {
    pub fn new(serial: u32, place: usize) -> Self {
        Self {
            serial,
            place,
            alive: Arc::new(()),
            project: None,
            corners: [const { Corner::Empty }; 4],
            held: Vec::new(),
            focus: 0,
            full: false,
            prompt: String::new(),
            states: Default::default(),
            work: Default::default(),
            looking: [false; 4],
            moving: [false; 4],
            outcome: Default::default(),
            confirm: None,
            usage: usage::Usage::default(),
            // Until it has been read, nothing is said about it missing.
            board: board::Board { docs: true, ..Default::default() },
            graphs: HashMap::new(),
            commits_made: 0,
            counting: false,
            stale: true,
            history: None,
            commits: None,
            steps: Default::default(),
            coming: Default::default(),
            using: Default::default(),
            says: Default::default(),
            reviews: Default::default(),
            said: Default::default(),
            led: [false; 4],
            leads: false,
            news: Arc::default(),
            waits: None,
            idea: None,
            aim: None,
            chosen: false,
            asked: Vec::new(),
            checks: VecDeque::new(),
            sent: String::new(),
            replaced: None,
            passed: HashSet::new(),
            finished: [0; 4],
            told: [false; 4],
            notice: None,
            offer: None,
            sync: None,
            github: Default::default(),
            look_up: None,
            start: Start::default(),
        }
    }

    /// Nothing runs in it, so nothing is lost without it.
    pub fn is_unused(&self) -> bool {
        self.corners.iter().all(|c| matches!(c, Corner::Empty)) && self.moving == [false; 4]
    }

    pub fn needs_you(&self) -> bool {
        (0..4).any(|i| matches!(self.corners[i], Corner::Open { .. }) && self.states[i] == agent::State::Waiting)
    }
}

impl Start {
    /// `other` is what the other workspace has open.
    pub fn new(current: Option<PathBuf>, other: Option<&Path>) -> Self {
        let recent = recent();
        let all = current.iter().chain(recent.iter().map(|(_, p)| p));
        let running = all.filter(|p| other == Some(p.as_path()) || instance::is_open(p)).cloned().collect();
        Self { current, recent, running, ..Self::default() }
    }

    /// Those that fit what is typed, or the folder itself if it is one. Each with the heading it goes under.
    pub fn choices(&self) -> Vec<(&'static str, PathBuf)> {
        let typed = self.typed.trim();
        if typed.starts_with(['/', '~']) {
            let home = std::env::home_dir().unwrap_or_default();
            let path = typed.strip_prefix('~').map_or(PathBuf::from(typed), |rest| home.join(rest.trim_start_matches('/')));
            return vec![("", path)];
        }
        let now = usage::now();
        let current = self.current.iter().map(|p| ("This folder", p));
        let recent = self.recent.iter().filter(|(_, p)| self.current.as_ref() != Some(p)).map(|(at, p)| (heading(*at, now), p));
        let fits = |(_, p): &(&str, &PathBuf)| p.to_string_lossy().to_lowercase().contains(&typed.to_lowercase());
        current.chain(recent).filter(fits).map(|(when, p)| (when, p.clone())).collect()
    }
}

fn list() -> Result<PathBuf, String> {
    Ok(terminal::keep::account_file()?.with_file_name("projects"))
}

/// How long ago that was, in days of the user's own time zone.
fn heading(at: i64, now: i64) -> &'static str {
    let day = |t: i64| (t + usage::local(t).tm_gmtoff).div_euclid(86_400);
    match day(now) - day(at) {
        ..=0 => "Today",
        1 => "Yesterday",
        2..=7 => "Last week",
        8..=31 => "Last month",
        32..=365 => "Last year",
        _ => "Over a year ago",
    }
}

/// Workspace, time and folder. Files of earlier versions have no time, so `usual` stands in.
fn entry(line: &str, usual: i64) -> Option<(usize, i64, &str)> {
    let (place, rest) = line.split_once(' ')?;
    let (at, path) = if rest.starts_with('/') { (usual, rest) } else { rest.split_once(' ').and_then(|(at, path)| Some((at.parse().ok()?, path)))? };
    Some((place.parse().ok()?, at, path))
}

/// The projects used before that are still there, the last one first.
pub fn recent() -> Vec<(i64, PathBuf)> {
    let Ok(file) = list() else { return Vec::new() };
    let saved = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let saved = saved.map_or(0, |t| t.as_secs() as i64);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let mut lines: Vec<_> = text.lines().filter_map(|l| entry(l, saved)).collect();
    lines.sort_by_key(|&(_, at, _)| std::cmp::Reverse(at));
    let mut all: Vec<(i64, PathBuf)> = Vec::new();
    for (_, at, path) in lines {
        let path = PathBuf::from(path);
        if path.is_dir() && !all.iter().any(|(_, p)| *p == path) {
            all.push((at, path));
        }
    }
    all.truncate(MOST);
    all
}

/// The folder that a pasted line names: as a path, in quotes, or the way file managers copy it.
pub fn folder(line: &str) -> Option<PathBuf> {
    let line = line.trim().trim_matches(['"', '\'']);
    let path = match (line.strip_prefix("file://"), line.strip_prefix('~')) {
        (Some(address), _) => PathBuf::from(decoded(address)),
        (_, Some(rest)) if rest.is_empty() || rest.starts_with('/') => std::env::home_dir()?.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(line),
    };
    (path.is_absolute() && path.is_dir()).then_some(path)
}

/// How many letters one change put into a line.
pub fn added(before: &str, now: &str) -> usize {
    let same = before.chars().zip(now.chars()).take_while(|(a, b)| a == b).count();
    let rest = |line: &str| line.chars().rev().take(line.chars().count() - same).collect::<Vec<_>>();
    let (before, now) = (rest(before), rest(now));
    now.len() - before.iter().zip(&now).take_while(|(a, b)| a == b).count()
}

/// Without the %20 and so on of a web address.
fn decoded(address: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), address.as_bytes());
    while let [first, after @ ..] = rest {
        let code = after.get(..2).filter(|_| *first == b'%').and_then(|c| std::str::from_utf8(c).ok());
        match code.and_then(|c| u8::from_str_radix(c, 16).ok()) {
            Some(byte) => (out.push(byte), rest = &after[2..]).1,
            None => (out.push(*first), rest = after).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Puts a project at the top of that list.
pub fn used(place: usize, root: &Path) -> Result<(), String> {
    let file = list()?;
    let path = root.to_string_lossy();
    let own = format!("{place} {} {path}", usage::now());
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let others = before.lines().filter(|l| entry(l, 0).is_some_and(|(at, _, p)| (at, p) != (place, &path)));
    let lines: Vec<&str> = std::iter::once(own.as_str()).chain(others).take(2 * MOST).collect();
    std::fs::write(&file, lines.join("\n") + "\n").map_err(|e| format!("could not write {}: {e}", file.display()))
}

impl App {
    /// Asks which project this workspace is for.
    pub(super) fn start_page(&self) -> Element<'_, Message> {
        // One part of its own, so that the field below stays the same one and keeps the keys.
        let head = column![text("Open a project").size(16).font(ui::bold()).color(style::ink())].push_maybe(self.twice()).spacing(12);
        let missing = !crate::master::installed() && self.program.is_empty();
        let missing = missing.then(|| text("Claude Code is not installed. Get it at claude.com/claude-code").size(12).color(style::attention()));
        let page = column![head, self.project_list()].push_maybe(missing).spacing(12);
        let page = container(page).center_x(Length::Fill).padding(iced::Padding { top: 70.0, bottom: 20.0, ..Default::default() });
        ui::scroll(page).height(Length::Fill).into()
    }

    /// Asks whether opening a project a second time is meant.
    fn twice(&self) -> Option<Element<'_, Message>> {
        let (project, _) = self.here.start.twice.as_ref()?;
        let place = self.elsewhere()?.0;
        let what = match project.git {
            true => "Here it would get four more agents, with copies of their own, at work on the same project.",
            false => "Agents in both workspaces would work in the same folder and change the same files.",
        };
        let color = style::attention();
        let open = ui::button_in(words("Open it here too"), color, Kind::Main).on_press(Message::Open(None));
        let go = ui::button_in(words(format!("Go to {}", NAMES[place])), style::ink(), Kind::Plain).on_press(Message::Visit(place));
        let title = text(format!("{} is already open in {}", project.name, NAMES[place])).font(ui::bold()).color(color);
        let inside = column![title, text(what).size(12).color(style::ink()), row![open, go].spacing(8)].spacing(9);
        let face = move |_: &iced::Theme| container::Style { background: Some(color.scale_alpha(0.08).into()), border: iced::border::rounded(ui::ROUND).width(1).color(color.scale_alpha(0.5)), ..Default::default() };
        Some(container(inside).width(420).padding(14).style(face).into())
    }

    /// The other workspace and its project, if it has one.
    fn elsewhere(&self) -> Option<(usize, &Project)> {
        let other = self.other.as_ref()?;
        Some((other.place, other.project.as_ref()?))
    }

    pub(super) fn project_list(&self) -> Element<'_, Message> {
        let start = &self.here.start;
        let home = std::env::home_dir().unwrap_or_default();
        let short = |path: &Path| match path.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        };
        let field = ui::field(&start.typed, "Search, or type a folder", 420.0, Message::Folder).on_submit(Message::Open(None)).id(FOLDER);
        let field = row![field, ui::push("Open", Kind::Main, Message::Open(None)), ui::push("Browse…", Kind::Plain, Message::PickFolder)].spacing(8).align_y(MIDDLE);
        let mut list = column![].spacing(4);
        let mut last = "";
        for (i, (heading, path)) in start.choices().into_iter().enumerate() {
            if heading != last {
                let above = if last.is_empty() { 2.0 } else { 10.0 };
                let words = container(words(heading).size(12).color(style::quiet()));
                list = list.push(words.padding(iced::Padding { top: above, bottom: 2.0, ..Default::default() }));
                last = heading;
            }
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let folder = path.parent().map(&short).unwrap_or_default();
            let on = i == start.at;
            let running = start.running.contains(&path).then(|| words("[running]").size(12).color(style::accent()));
            let line = row![words(name)].push_maybe(running).push(text(folder).size(12).color(style::quiet()).wrapping(text::Wrapping::None)).spacing(12).align_y(MIDDLE);
            let line = container(line).width(400).clip(true);
            list = list.push(ui::button_in(line, style::accent(), if on { Kind::On } else { Kind::Bare }).on_press(Message::Open(Some(i))));
        }
        let mut page = column![field, list].spacing(12);
        if let Some(why) = &start.wrong {
            page = page.push(text(why).size(12).color(style::attention()));
        }
        page.into()
    }

    /// Goes to the other workspace, or comes back. One that is left unused is not kept.
    pub(super) fn visit(&mut self, place: usize) -> iced::Task<Message> {
        if place == self.here.place || self.bench.is_some() {
            return iced::Task::none();
        }
        let other = self.other.take().unwrap_or_else(|| {
            self.serials += 1;
            Box::new(Space::new(self.serials, place))
        });
        let left = std::mem::replace(&mut self.here, *other);
        // The first one is what the app was started with, so it stays.
        if left.place == 0 || !left.is_unused() {
            self.other = Some(Box::new(left));
        }
        style::visit(place);
        agent::visit(place);
        self.dress();
        self.version += 1;
        (self.sheet, self.keys) = (None, false);
        self.here.stale = true;
        let leave = self.go(crate::Spot::Agent);
        if self.here.project.is_some() {
            return iced::Task::batch([leave, self.paint()]);
        }
        self.here.start = Start::new(None, self.elsewhere().map(|(_, p)| p.root()));
        iced::Task::batch([leave, self.go(crate::Spot::Start), self.paint()])
    }

    /// Opens the chosen project, with the agents it had last time and also `agent`.
    pub(super) fn choose_project(&mut self, at: usize, agent: Option<usize>) -> iced::Task<Message> {
        self.here.start.twice = None;
        let Some((_, folder)) = self.here.start.choices().into_iter().nth(at) else { return iced::Task::none() };
        let ready = self.ready();
        crate::away(move || ready(Project::find(&folder)?), move |found| Message::Chosen(found, agent))
    }

    /// Whether a project can be opened in this workspace, and with which set of agents.
    fn ready(&self) -> impl FnOnce(Project) -> Result<Project, String> + Send + use<> {
        let other = self.other.as_ref().and_then(|o| o.project.as_ref()).map(|p| p.root().to_owned());
        move |project| {
            let mut project = project.continued();
            project.second = other.is_some_and(|o| o == project.root());
            match instance::show(&project) {
                true => Err(format!("{} is open in another window", project.name)),
                false => Ok(project),
            }
        }
    }

    /// Whether the other workspace has this project, and which one that is.
    pub(super) fn also_in(&self, project: &Project) -> Option<&'static str> {
        self.elsewhere().filter(|(_, p)| p.root() == project.root()).map(|(place, _)| NAMES[place])
    }

    /// Looks whether a line that was pasted is a project's folder.
    pub(super) fn look_for_folder(&self, line: String) -> iced::Task<Message> {
        let find = move || {
            let found = folder(&line).map(|f| Project::find(&f));
            (line, found)
        };
        crate::away(find, |(line, found)| Message::Offered(line, found))
    }

    /// Has this workspace go to the project that was offered. Its agents so far keep running.
    pub(super) fn take_offer(&mut self) -> iced::Task<Message> {
        let Some((_, Ok(project))) = self.here.offer.take() else { return iced::Task::none() };
        self.here.prompt.clear();
        let ready = self.ready();
        crate::away(move || ready(project), Message::Moving)
    }

    /// Opens a project here, in place of the one that was.
    pub(super) fn open_project(&mut self, mut project: Project, agent: Option<usize>) -> iced::Task<Message> {
        if self.here.project.is_some() {
            self.serials += 1;
            self.here = Space::new(self.serials, self.here.place);
        }
        project.workspace = self.here.place;
        self.here.project = Some(project);
        self.here.focus = agent.unwrap_or(0);
        self.version += 1;
        self.sheet = None;
        let usual = match (agent, self.here.place) {
            (Some(_), _) => 0,
            (None, 0) => self.agents_at_first(),
            (None, _) => 1,
        };
        let asked = if agent.is_none() { self.wanted.take() } else { None };
        let enter = self.enter(asked, usual, agent);
        iced::Task::batch([self.start_master(), enter, self.go(crate::Spot::Agent), self.paint()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_grouped_by_day() {
        // Noon, so that no time zone's midnight is near for its own day.
        let now = 1_767_182_400 - i64::from(usage::local(1_767_182_400).tm_gmtoff);
        let days = [(0, "Today"), (1, "Yesterday"), (2, "Last week"), (7, "Last week"), (8, "Last month"), (31, "Last month"), (90, "Last year"), (400, "Over a year ago")];
        for (days, name) in days {
            assert_eq!(heading(now - days * 86_400, now), name, "{days}");
        }
        assert_eq!(entry("0 /a b/c", 5), Some((0, 5, "/a b/c")));
        assert_eq!(entry("1 99 /a b/c", 5), Some((1, 99, "/a b/c")));
        assert_eq!(entry("x", 5), None);
    }

    #[test]
    fn only_what_is_new_counts_as_typed() {
        for (before, now, count) in [("", "/tmp", 4), ("ab", "abc", 1), ("ac", "abc", 1), ("abc", "ab", 0), ("/a/b", "/c/d", 3), ("aa", "aaa", 1), ("x", "x", 0)] {
            assert_eq!(added(before, now), count, "{before} {now}");
        }
    }

    #[test]
    fn a_pasted_folder_is_found_in_every_form() {
        let dir = std::env::temp_dir().join(format!("aide folder {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_str().unwrap();
        for line in [path.to_owned(), format!("  {path}\n"), format!("'{path}'"), format!("file://{}", path.replace(' ', "%20"))] {
            assert_eq!(folder(&line).as_deref(), Some(&*dir), "{line}");
        }
        for line in ["", "tmp", "run all tests", "/no/such/folder", "~someone", "https://a.b/c"] {
            assert_eq!(folder(line), None, "{line}");
        }
        std::fs::remove_dir(&dir).unwrap();
        assert_eq!(decoded("/a%2Fb%zz%"), "/a/b%zz%");
    }
}
