//! What an agent is doing, and what it has made.

use crate::project::AGENTS;
use crate::style;
use iced::Color;
use std::cell::Cell;
use std::sync::RwLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One colour per agent, used for everything that is about it. From the style, or the user's own.
pub fn color(i: usize) -> Color {
    style::color(style::now().agents[i])
}

/// For tests that change the names, or look for them.
#[cfg(test)]
pub static NAMING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Of both workspaces.
static NAMES: RwLock<[[&str; 4]; 2]> = RwLock::new([AGENTS; 2]);

/// The workspace on show.
static PLACE: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// What this thread is busy with, if that is not what is on show.
    static BEHIND: Cell<Option<usize>> = const { Cell::new(None) };
}

/// What the user calls the agent. Branches and folders keep the names in `AGENTS`.
pub fn name(i: usize) -> &'static str {
    name_in(BEHIND.get().unwrap_or_else(|| PLACE.load(Ordering::Relaxed)), i)
}

pub fn name_in(place: usize, i: usize) -> &'static str {
    NAMES.read().unwrap_or_else(|e| e.into_inner())[place][i]
}

pub fn visit(place: usize) {
    PLACE.store(place, Ordering::Relaxed);
}

/// Has the names be those of another workspace while `work` runs.
pub fn within<T>(place: usize, work: impl FnOnce() -> T) -> T {
    let before = BEHIND.replace(Some(place));
    let done = work();
    BEHIND.set(before);
    done
}

/// Whether that changed anything.
pub fn rename(place: usize, names: [&str; 4]) -> bool {
    let mut changed = false;
    let mut now = NAMES.write().unwrap_or_else(|e| e.into_inner());
    for (now, new) in now[place].iter_mut().zip(names) {
        if *now != new {
            // Never given back, which is fine for the few times anyone renames an agent.
            *now = String::from(new).leak();
            changed = true;
        }
    }
    changed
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

/// The key that goes on with the whole conversation, while Claude Code asks about that and nothing else. Takes the
/// screen without its spaces. The question is the last thing on it, so talk about the question is none. A small
/// terminal shows only the first choice.
pub fn resume_key(letters: &str) -> Option<&'static str> {
    let asks = |end: &str, choice: &str| {
        let Some(above) = letters.strip_suffix(end) else { return false };
        above.rfind(choice).is_some_and(|at| above[at..].chars().count() < 250)
    };
    if asks("entertoconfirm·esctoresume", "1.Resume") {
        Some("1")
    } else if asks("entertoconfirm·esctocancel", "1.Resumefromsummary") {
        Some("2")
    } else {
        None
    }
}

/// What the user chose when Claude Code asked what to do at the usage limit.
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Cancel,
    /// Its number, and its words as far as they could be read.
    Number(char, String),
}

/// The choices of that question, if it is the last thing on the screen: number, words, and whether it is marked.
fn limit_question(letters: &str) -> Option<Vec<(char, String, bool)>> {
    let waits = ["Stopandwaitforlimit", "Waithere,thencontinue", "Waitforlimittoreset", "Don'tcontinueautomatically", "Don\u{2019}tcontinueautomatically"];
    let from = letters.char_indices().rev().nth(700).map_or(0, |(at, _)| at);
    let end = &letters[from..];
    let starts: Vec<usize> = end.match_indices('.').filter(|(at, _)| end[..*at].ends_with(|c: char| c.is_ascii_digit())).map(|(at, _)| at).collect();
    let item = |n: usize| {
        let at = starts[n];
        let stop = starts.get(n + 1).map_or(end.len(), |next| next - 1);
        let number = end[..at].chars().next_back()?;
        let words = end[at + 1..stop.max(at + 1)].trim_end_matches('\u{276f}');
        let words = words.split("Enterto").next()?.split("enterto").next()?;
        Some((number, words.to_owned(), end[..at - 1].ends_with('\u{276f}')))
    };
    let all: Vec<_> = (0..starts.len()).filter_map(item).collect();
    // An earlier list in the conversation is none of it.
    let first = all.iter().rposition(|(_, _, marked)| *marked)?;
    let first = (0..=first).rev().take_while(|&n| n == first || all[n].0 < all[n + 1].0).last()?;
    let all = all[first..].to_vec();
    all.iter().any(|(_, words, _)| waits.iter().any(|w| words.starts_with(w))).then_some(all)
}

/// What a key chose in that question. None for what costs money: that is for the agent it was chosen in alone.
pub fn limit_choice(letters: &str, key: &[u8]) -> Option<Choice> {
    let all = limit_question(letters)?;
    let chosen = match key {
        [b'\r'] => all.into_iter().find(|(_, _, marked)| *marked)?,
        [digit @ b'1'..=b'9'] => all.into_iter().find(|(number, ..)| *number == *digit as char)?,
        _ => return Some(Choice::Cancel),
    };
    let free = ["Stop", "Wait", "Don", "Switch"].iter().any(|w| chosen.1.starts_with(w));
    free.then_some(Choice::Number(chosen.0, chosen.1))
}

/// The key that chooses the same in another agent, while it asks the same.
pub fn same_choice(letters: &str, choice: &Choice) -> Option<String> {
    let all = limit_question(letters)?;
    let Choice::Number(number, words) = choice else { return Some("\x1b".into()) };
    // A small terminal does not show them all.
    let seen = all.iter().find(|(_, w, _)| w == words).map(|(n, ..)| *n);
    let other = all.iter().any(|(n, w, _)| n == number && w != words);
    seen.or((!other).then_some(*number)).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_resume_question_gets_an_answer() {
        let ask = "Resumethisconversation?Thisconversationhasbeeninactivefor2h.❯1.Resume2.StartanewconversationClaudecanlookthisoneupentertoconfirm·esctoresume";
        let long = "Resumingfromasummaryusesless.❯1.Resumefromsummary(instant,recommended)2.Resumefullsessionas-is3.Don'taskagainentertoconfirm·esctocancel";
        assert_eq!((resume_key(ask), resume_key(long)), (Some("1"), Some("2")));
        let small = ["❯1.Resume↑1morelineentertoconfirm·esctoresume", "❯1.Resumefromsummary(instant,recommended)↑1morelineentertoconfirm·esctocancel"];
        assert_eq!(small.map(resume_key), [Some("1"), Some("2")]);
        // Said in a conversation, and another question with the same last line.
        assert_eq!(resume_key(&format!("{ask}❯automodeon")), None);
        assert_eq!(resume_key("Trustthisfolder?1.Yes2.Noentertoconfirm·esctocancel"), None);
        assert_eq!(resume_key(&format!("{long}{}1.Yes2.Noentertoconfirm·esctocancel", "x".repeat(300))), None);
    }

    #[test]
    fn a_choice_at_the_limit_goes_to_the_others() {
        let ask = "1.Read2.EditWhatdoyouwanttodo?❯1.Stopandwaitforlimittoreset2.Upgradeyourplan3.Switchtoanothermodel" ;
        let ask = &format!("{ask}Entertoconfirm·Esctocancel");
        let stop = Choice::Number('1', "Stopandwaitforlimittoreset".into());
        assert_eq!(limit_choice(ask, b"\r"), Some(stop.clone()));
        assert_eq!(limit_choice(ask, b"1"), Some(stop.clone()));
        assert_eq!(limit_choice(ask, b"2"), None);
        assert_eq!(limit_choice(ask, b"\x1b"), Some(Choice::Cancel));
        assert_eq!(limit_choice(&ask.replace("❯1", "1").replace("2.U", "❯2.U"), b"\r"), None);
        assert_eq!(same_choice(ask, &stop).as_deref(), Some("1"));
        let moved = "❯1.Upgradeyourplan2.StopandwaitforlimittoresetEntertoconfirm";
        assert_eq!(same_choice(moved, &stop).as_deref(), Some("2"));
        for other in ["❯1.Yes2.NoEntertoconfirm", "1.Stopandwaitforlimittoreset", ""] {
            assert_eq!((limit_choice(other, b"\r"), same_choice(other, &stop)), (None, None), "{other}");
        }
    }
}
