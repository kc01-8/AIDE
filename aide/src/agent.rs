//! What an agent is doing, and what it has made.

use crate::project::AGENTS;
use crate::style;
use iced::Color;
use std::sync::RwLock;

/// One colour per agent, used for everything that is about it. From the style, or the user's own.
pub fn color(i: usize) -> Color {
    style::color(style::now().agents[i])
}

/// For tests that change the names, or look for them.
#[cfg(test)]
pub static NAMING: std::sync::Mutex<()> = std::sync::Mutex::new(());

static NAMES: RwLock<[&str; 4]> = RwLock::new(AGENTS);

/// What the user calls the agent. Branches and folders keep the names in `AGENTS`.
pub fn name(i: usize) -> &'static str {
    NAMES.read().unwrap_or_else(|e| e.into_inner())[i]
}

pub fn rename(names: [&str; 4]) {
    let mut now = NAMES.write().unwrap_or_else(|e| e.into_inner());
    for (i, new) in names.into_iter().enumerate() {
        if now[i] != new {
            // Never given back, which is fine for the few times anyone renames an agent.
            now[i] = String::from(new).leak();
        }
    }
}

/// The agent someone means by this word: its name, or else the one it has without settings.
pub fn named(word: &str) -> Option<usize> {
    let is = |name: &str| name.to_lowercase() == word.to_lowercase();
    (0..4).find(|&i| is(name(i))).or_else(|| AGENTS.iter().position(|a| is(a)))
}

/// Why this cannot be an agent's name, because the prompt could not tell it apart.
pub fn bad_name(name: &str) -> Option<&'static str> {
    const TAKEN: [&str; 7] = ["all", "everyone", "everything", "and", "stop", "tell", "ask"];
    if name.is_empty() || name.chars().count() > 16 {
        Some("has 1 to 16 letters")
    } else if !name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        Some("is one word")
    } else if name.parse::<u64>().is_ok() || TAKEN.contains(&name.to_lowercase().as_str()) {
        Some("cannot be a number or a word the prompt uses")
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    /// Not Claude Code, or it has not said anything yet.
    #[default]
    Unknown,
    Ready,
    Working,
    /// It asked something and cannot go on without an answer.
    Waiting,
    Finished,
}

impl State {
    pub fn read(word: &str) -> Self {
        match word.trim() {
            "ready" => Self::Ready,
            "working" => Self::Working,
            "waiting" => Self::Waiting,
            "finished" => Self::Finished,
            _ => Self::Unknown,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Unknown => "open",
            Self::Ready => "ready",
            Self::Working => "working",
            Self::Waiting => "needs you",
            Self::Finished => "finished",
        }
    }

    pub fn busy(self) -> bool {
        matches!(self, Self::Working | Self::Waiting)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    pub commits: usize,
    pub files: usize,
}

impl Work {
    pub fn any(self) -> bool {
        self != Self::default()
    }

    pub fn words(self) -> String {
        let count = |n: usize, one: &str| match n {
            0 => None,
            1 => Some(format!("1 {one}")),
            n => Some(format!("{n} {one}s")),
        };
        let parts = [count(self.commits, "commit"), count(self.files, "changed file")];
        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}
