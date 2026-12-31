//! A workspace: one project with up to four agents. There are two, Blue and Violet. The second one is
//! there only from when it is looked at, and stays only if an agent was opened in it.

use crate::instance;
use crate::project::Project;
use crate::ui::{self, Kind, words};
use crate::{App, Corner, MIDDLE, Message, agent, board, style, usage};
use crate::timeline::history::History;
use crate::facts::Graph;
use crate::steps::Step;
use iced::widget::{column, container, row, text};
use iced::{Element, Length};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const NAMES: [&str; 2] = ["Blue", "Violet"];
/// The field on the page that asks for a project.
pub const FOLDER: &str = "folder";
/// More than this is not worth looking through.
const MOST: usize = 12;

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
    pub focus: usize,
    pub full: bool,
    pub prompt: String,
    pub states: [agent::State; 4],
    pub work: [agent::Work; 4],
    /// A look at an agent's work is coming up, so later news need not ask for one.
    pub looking: [bool; 4],
    pub moving: [bool; 4],
    pub confirm: Option<usize>,
    pub usage: usage::Usage,
    pub board: board::Board,
    pub graphs: HashMap<String, Graph>,
    pub counting: bool,
    pub stale: bool,
    pub history: Option<Arc<History>>,
    /// The same without what the agents did since their last commits.
    pub commits: Option<Arc<History>>,
    pub steps: [Vec<Step>; 4],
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
    pub start: Start,
}

/// The page that asks for a project.
#[derive(Debug, Default)]
pub struct Start {
    pub typed: String,
    /// Projects used before, the likeliest first.
    pub recent: Vec<PathBuf>,
    pub at: usize,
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
            focus: 0,
            full: false,
            prompt: String::new(),
            states: Default::default(),
            work: Default::default(),
            looking: [false; 4],
            moving: [false; 4],
            confirm: None,
            usage: usage::Usage::default(),
            // Until it has been read, nothing is said about it missing.
            board: board::Board { docs: true, ..Default::default() },
            graphs: HashMap::new(),
            counting: false,
            stale: true,
            history: None,
            commits: None,
            steps: Default::default(),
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
    /// Those that fit what is typed, or the folder itself if it is one.
    pub fn choices(&self) -> Vec<PathBuf> {
        let typed = self.typed.trim();
        if typed.starts_with(['/', '~']) {
            let home = std::env::home_dir().unwrap_or_default();
            let path = typed.strip_prefix('~').map_or(PathBuf::from(typed), |rest| home.join(rest.trim_start_matches('/')));
            return vec![path];
        }
        let fits = |p: &&PathBuf| p.to_string_lossy().to_lowercase().contains(&typed.to_lowercase());
        self.recent.iter().filter(fits).cloned().collect()
    }
}

fn list() -> Result<PathBuf, String> {
    Ok(terminal::keep::account_file()?.with_file_name("projects"))
}

/// The projects used before that are still there, newest first. Those of the second workspace come
/// first if that is what is asked for.
pub fn recent(place: usize) -> Vec<PathBuf> {
    let text = list().ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let all: Vec<(usize, PathBuf)> = text.lines().filter_map(|l| {
        let (place, path) = l.split_once(' ')?;
        Some((place.parse().ok()?, PathBuf::from(path)))
    }).collect();
    let (own, other): (Vec<_>, Vec<_>) = all.into_iter().filter(|(_, p)| p.is_dir()).partition(|(at, _)| *at == place);
    let mut all: Vec<PathBuf> = Vec::new();
    for (_, path) in own.into_iter().chain(other) {
        if !all.contains(&path) {
            all.push(path);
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
    let own = format!("{place} {}", root.display());
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let lines: Vec<&str> = std::iter::once(own.as_str()).chain(before.lines().filter(|l| *l != own)).take(2 * MOST).collect();
    std::fs::write(&file, lines.join("\n") + "\n").map_err(|e| format!("could not write {}: {e}", file.display()))
}

impl App {
    /// Asks which project this workspace is for.
    pub(super) fn start_page(&self) -> Element<'_, Message> {
        let page = column![text("Open a project").size(16).font(ui::bold()).color(style::ink()), self.project_list()].spacing(12);
        container(page).center_x(Length::Fill).padding(iced::Padding { top: 70.0, ..Default::default() }).into()
    }

    pub(super) fn project_list(&self) -> Element<'_, Message> {
        let start = &self.here.start;
        let home = std::env::home_dir().unwrap_or_default();
        let short = |path: &Path| match path.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        };
        let field = ui::field(&start.typed, "Search, or type a folder", 420.0, Message::Folder).on_submit(Message::Open(None)).id(FOLDER);
        let mut list = column![].spacing(4);
        for (i, path) in start.choices().into_iter().enumerate() {
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let folder = path.parent().map(&short).unwrap_or_default();
            let on = i == start.at;
            let line = row![words(name), text(folder).size(12).color(style::quiet()).wrapping(text::Wrapping::None)].spacing(12).align_y(MIDDLE);
            let line = container(line).width(400).clip(true);
            list = list.push(ui::button_in(line, style::accent(), if on { Kind::On } else { Kind::Bare }).on_press(if self.setup { Message::Mark(i) } else { Message::Open(Some(i)) }));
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
        self.theme = crate::theme();
        self.version += 1;
        (self.sheet, self.keys) = (None, false);
        self.here.stale = true;
        let leave = self.go(crate::Spot::Agent);
        if self.here.project.is_some() {
            return iced::Task::batch([leave, self.paint()]);
        }
        let mut recent = recent(place);
        if let Some(project) = self.other.as_ref().and_then(|o| o.project.as_ref())
            && !recent.iter().any(|p| p == project.root())
        {
            recent.push(project.root().to_owned());
        }
        self.here.start = Start { recent, ..Start::default() };
        iced::Task::batch([leave, self.go(crate::Spot::Start), self.paint()])
    }

    /// Opens the chosen project, with the agents it had last time and also `agent`.
    pub(super) fn choose_project(&mut self, at: usize, agent: Option<usize>) -> iced::Task<Message> {
        let Some(folder) = self.here.start.choices().into_iter().nth(at) else { return iced::Task::none() };
        let ready = self.ready();
        crate::away(move || ready(Project::find(&folder)?), move |found| Message::Chosen(found, agent))
    }

    /// Whether a project can be opened in this workspace, and with which set of agents.
    fn ready(&self) -> impl FnOnce(Project) -> Result<Project, String> + Send + use<> {
        let other = self.other.as_ref().and_then(|o| o.project.as_ref()).map(|p| p.root().to_owned());
        move |mut project| {
            project.second = other.is_some_and(|o| o == project.root());
            match instance::show(&project) {
                true => Err(format!("{} is open in another window", project.name)),
                false => Ok(project),
            }
        }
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
    pub(super) fn open_project(&mut self, project: Project, agent: Option<usize>) -> iced::Task<Message> {
        self.setup = false;
        if self.here.project.is_some() {
            self.serials += 1;
            self.here = Space::new(self.serials, self.here.place);
        }
        self.here.project = Some(project);
        self.here.focus = agent.unwrap_or(0);
        self.version += 1;
        self.sheet = None;
        let usual = match (agent, self.here.place) {
            (Some(_), _) => 0,
            (None, 0) => self.agents_at_first(),
            (None, _) => 1,
        };
        let enter = self.enter(None, usual, agent);
        iced::Task::batch([enter, self.go(crate::Spot::Agent), self.paint()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
