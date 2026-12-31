//! The commands the master prompt knows, and the words that mean an agent. A command is a name and the
//! exact text it sends. Ours are in `commands.toml`, the user's in the settings, and the agents' names
//! and colours are looked up at the moment someone types.

use crate::agent;
use crate::style::{self, Rgb8};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, RwLock};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub name: String,
    pub send: String,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    hint: String,
    /// The text is the user's, for a command of theirs or in place of ours.
    #[serde(skip)]
    pub own: bool,
}

impl Command {
    /// Is for Claude Code itself, which has to be at rest for it.
    pub fn is_slash(&self) -> bool {
        self.send.starts_with('/')
    }

    /// What it is for, for the local model.
    pub fn hint(&self) -> &str {
        if self.hint.is_empty() { &self.send } else { &self.hint }
    }

    fn is(&self, words: &[String]) -> bool {
        std::iter::once(&self.name).chain(&self.also).any(|s| plain(s) == words)
    }
}

#[derive(Deserialize)]
struct File {
    command: Vec<Command>,
}

/// What the app does itself: a name, what the settings say about it, and a hint for the local model.
pub const APP: [(&str, &str, &str); 10] = [
    ("stop", "Stop agents that are working", "Make the agents stop working now"),
    ("open", "Open a closed agent", "Open an agent that is closed"),
    ("full", "Show one agent full screen", "Show one agent full screen"),
    ("changes", "Show an agent's changes", "Show the changes an agent made"),
    ("accept", "Accept an agent's work", "Take an agent's finished work into the project"),
    ("discard", "Throw away an agent's work", "Throw an agent's work away"),
    ("graphs", "Open the graphs", "Open the page with graphs about the project"),
    ("settings", "Open the settings", "Open the settings of this app"),
    ("roadmap", "Show or hide the roadmap", "Show or hide this app's roadmap panel"),
    ("keys", "Show the keyboard shortcuts", "Show the keyboard shortcuts of this app"),
];

static NOW: LazyLock<RwLock<Arc<Vec<Command>>>> = LazyLock::new(|| RwLock::new(Arc::new(ours())));

fn ours() -> Vec<Command> {
    toml::from_str::<File>(include_str!("../commands.toml")).expect("a test reads it").command
}

pub fn now() -> Arc<Vec<Command>> {
    NOW.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Adds the user's own. One with the name of ours changes what that one sends.
pub fn set(own: &BTreeMap<String, String>) {
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(with(own));
}

fn with(own: &BTreeMap<String, String>) -> Vec<Command> {
    let mut all = ours();
    for (name, send) in own {
        let send = send.trim().to_owned();
        match all.iter_mut().find(|c| same(&c.name, name)) {
            Some(ours) => (ours.send, ours.own) = (send, true),
            None => all.push(Command { name: name.clone(), send, also: Vec::new(), hint: String::new(), own: true }),
        }
    }
    all
}

pub fn is_ours(name: &str) -> bool {
    ours().iter().any(|c| same(&c.name, name))
}

pub fn same(a: &str, b: &str) -> bool {
    plain(a) == plain(b)
}

/// Why this cannot be a command of the user's.
pub fn bad(name: &str, send: &str) -> Option<&'static str> {
    let words = plain(name);
    if words.is_empty() {
        Some("Needs a name")
    } else if name.chars().count() > 40 || name.contains(':') || name.contains('\n') {
        Some("At most 40 letters, no colon")
    } else if APP.iter().any(|(app, ..)| words == [*app]) || words.iter().all(|w| agent_word(w).is_some()) {
        Some("AIDE uses that word itself")
    } else if send.trim().is_empty() {
        Some("Needs a text to send")
    } else {
        None
    }
}

/// The words that matter, in small letters.
fn plain(text: &str) -> Vec<String> {
    let words = text.split(|c: char| c.is_whitespace() || c == ',').map(|w| w.trim_matches(['.', '!', '?', ':']).to_lowercase());
    words.filter(|w| !matches!(w.as_str(), "" | "the" | "all" | "your" | "please" | "a")).collect()
}

pub fn find(text: &str) -> Option<Command> {
    let words = plain(text);
    if words.is_empty() {
        return None;
    }
    let all = now();
    // The user's names go before our other ways to write one.
    all.iter().find(|c| plain(&c.name) == words).or_else(|| all.iter().find(|c| c.is(&words))).cloned()
}

pub fn vocabulary() -> Vec<String> {
    let all = now();
    let names = all.iter().flat_map(|c| c.also.iter().chain([&c.name])).flat_map(|name| name.split_whitespace());
    let words = names.chain(APP.iter().map(|app| app.0)).chain(["everyone", "please", "your"]);
    let mut words: Vec<String> = words.map(str::to_lowercase).chain((0..4).map(|i| agent::name(i).to_lowercase())).collect();
    words.sort_unstable();
    words.dedup();
    words
}

/// The agent with this name or number, or else the one whose colour this is.
pub fn agent_word(word: &str) -> Option<usize> {
    let number = word.parse::<usize>().ok().filter(|n| (1..=4).contains(n)).map(|n| n - 1);
    number.or_else(|| agent::named(word)).or_else(|| colored(word, &style::now().agents))
}

pub fn colored(word: &str, agents: &[Rgb8; 4]) -> Option<usize> {
    let hue = match word.to_lowercase().as_str() {
        "red" => 0.0,
        "orange" => 30.0,
        "yellow" | "gold" => 54.0,
        "green" | "lime" => 125.0,
        "teal" | "turquoise" => 172.0,
        "cyan" => 186.0,
        "blue" => 214.0,
        "purple" | "violet" | "lavender" => 268.0,
        "magenta" => 300.0,
        "pink" => 325.0,
        "white" | "gray" | "grey" => -1.0,
        _ => return None,
    };
    let far = agents.map(|c| {
        let (high, low) = (c.iter().max().unwrap_or(&0), c.iter().min().unwrap_or(&0));
        let (high, low) = (f32::from(*high), f32::from(*low));
        let pale = high - low < 0.16 * high.max(1.0);
        if pale || hue < 0.0 {
            return if pale && hue < 0.0 { 0.0 } else { 360.0 };
        }
        let [r, g, b] = c.map(f32::from);
        let span = high - low;
        let has = 60.0
            * if high == r {
                ((g - b) / span).rem_euclid(6.0)
            } else if high == g {
                (b - r) / span + 2.0
            } else {
                (r - g) / span + 4.0
            };
        let apart = (has - hue).abs();
        apart.min(360.0 - apart)
    });
    let mut order = [0, 1, 2, 3];
    order.sort_by(|&a, &b| far[a].total_cmp(&far[b]));
    // Two of nearly the same colour cannot be told apart by a word.
    (far[order[0]] < 45.0 && far[order[1]] - far[order[0]] > 12.0).then_some(order[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_commands_are_known_by_every_way_to_write_them() {
        for command in ours() {
            for text in command.also.iter().chain([&command.name]) {
                assert_eq!(find(text), Some(command.clone()), "{text}");
            }
        }
        assert_eq!(find("Run the tests, please!").unwrap().send, "Run all tests.");
        assert!(find("clear the cache").is_none() && find("all").is_none() && find("add tests").is_none());
    }

    #[test]
    fn the_user_can_change_ours_and_add_more() {
        let own = [("Review", "/code-review high"), ("ship it", " Commit and tag it. ")];
        let all = with(&own.map(|(a, b)| (a.to_owned(), b.to_owned())).into());
        assert_eq!(all.len(), ours().len() + 1);
        let sends = |name: &str| all.iter().find(|c| c.name == name).map(|c| (c.send.as_str(), c.own));
        assert_eq!(sends("review"), Some(("/code-review high", true)));
        assert_eq!(sends("ship it"), Some(("Commit and tag it.", true)));
        assert_eq!(sends("clear"), Some(("/clear", false)));
        assert!(is_ours("review") && !is_ours("ship it"));
    }

    #[test]
    fn colors_mean_the_agent_that_has_them() {
        let ours = [[0x5c, 0xba, 0xf4], [0xf0, 0x82, 0xd2], [0xff, 0xb4, 0x4d], [0xa8, 0x82, 0xff]];
        for (word, agent) in [("blue", 0), ("Pink", 1), ("orange", 2), ("yellow", 2), ("purple", 3)] {
            assert_eq!(colored(word, &ours), Some(agent), "{word}");
        }
        assert_eq!(colored("green", &ours), None);
        assert_eq!(colored("table", &ours), None);
        // Of two blue agents, neither is "the blue one".
        let two = [[80, 160, 255], [90, 165, 255], [255, 180, 70], [240, 240, 240]];
        assert_eq!(colored("blue", &two), None);
        assert_eq!(colored("white", &two), Some(3));
    }

    #[test]
    fn what_cannot_be_a_command() {
        assert!(bad("stop", "x").is_some() && bad("bravo", "x").is_some() && bad(" ", "x").is_some());
        assert!(bad("ship it", " ").is_some() && bad("ship it", "Commit and tag it.").is_none());
    }
}
