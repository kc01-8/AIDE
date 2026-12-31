//! The commands the master prompt knows, and the words that mean an agent. A command is a name and the
//! exact text it sends: see `commands.toml`. The agents' names and colours are looked up at the moment
//! someone types.

use crate::agent;
use crate::style::{self, Rgb8};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub name: String,
    pub send: String,
}

impl Command {
    /// Is for Claude Code itself, which has to be at rest for it.
    pub fn is_slash(&self) -> bool {
        self.send.starts_with('/')
    }
}

#[derive(Deserialize)]
struct File {
    command: Vec<Command>,
}

pub static ALL: LazyLock<Vec<Command>> =
    LazyLock::new(|| toml::from_str::<File>(include_str!("../commands.toml")).expect("a test reads it").command);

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
    ALL.iter().find(|c| plain(&c.name) == words).cloned().or_else(|| choice(&words))
}

pub const EFFORTS: [&str; 6] = ["low", "medium", "high", "xhigh", "max", "auto"];
/// Those that Claude Code has a short name for.
pub const MODELS: [&str; 6] = ["opus", "sonnet", "haiku", "fable", "best", "default"];

/// "effort high" and "model opus", also with "to" in them.
fn choice(words: &[String]) -> Option<Command> {
    let words: Vec<&str> = words.iter().map(String::as_str).filter(|w| *w != "to").collect();
    let words = words.strip_prefix(&["set"]).unwrap_or(&words);
    let (&[what, value] | &[_, what, value]) = words else { return None };
    if words.len() == 3 && !matches!(words[0], "change" | "switch") {
        return None;
    }
    let whole = |v: &str| v.starts_with("claude-") && v.chars().all(|c| c.is_ascii_alphanumeric() || "-.[]".contains(c));
    let known = match what {
        "effort" => EFFORTS.contains(&value),
        "model" => MODELS.contains(&value) || whole(value),
        _ => false,
    };
    known.then(|| Command { name: format!("{what} {value}"), send: format!("/{what} {value}") })
}

/// The agent with this name or number, or else the one whose colour this is.
pub fn agent_word(word: &str) -> Option<usize> {
    let number = word.parse::<usize>().ok().filter(|n| (1..=4).contains(n)).map(|n| n - 1);
    number.or_else(|| agent::named(word)).or_else(|| colored(word, &style::now().agents))
}

/// The word that means agent `i`'s colour, if one does.
pub fn color_word(i: usize) -> Option<&'static str> {
    const WORDS: [&str; 13] =
        ["blue", "pink", "orange", "purple", "green", "red", "yellow", "cyan", "teal", "magenta", "lime", "gold", "white"];
    let agents = style::now().agents;
    WORDS.into_iter().find(|word| colored(word, &agents) == Some(i))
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
    fn effort_and_model_take_a_value() {
        let sends = |text: &str| find(text).map(|c| c.send);
        assert_eq!(sends("effort high").as_deref(), Some("/effort high"));
        assert_eq!(sends("Set effort to xhigh").as_deref(), Some("/effort xhigh"));
        assert_eq!(sends("switch model to opus").as_deref(), Some("/model opus"));
        assert_eq!(sends("model claude-opus-5-6[1m]").as_deref(), Some("/model claude-opus-5-6[1m]"));
        for no in ["effort", "effort much", "model x", "model claude-x;ls", "the model opus", "effort high now"] {
            assert_eq!(sends(no), None, "{no}");
        }
    }

    #[test]
    fn our_commands_are_known_by_name() {
        for command in ALL.iter() {
            assert_eq!(find(&command.name), Some(command.clone()));
        }
        assert_eq!(find("Run the tests, please!").unwrap().send, "Run all tests.");
        assert!(find("clear the cache").is_none() && find("all").is_none() && find("add tests").is_none());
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
}
