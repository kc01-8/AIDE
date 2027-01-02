//! What an agent says about itself when it stops: that its work is ready, or that it waits for another agent.
//! Claude Code only tells that a turn is over, which is neither.

use crate::agent;
use crate::project::Project;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Says {
    /// Finished and tested.
    Ready,
    /// For which of the four, and what.
    Waits(usize, String),
}

impl Says {
    pub fn words(&self) -> String {
        match self {
            Self::Ready => "work ready".into(),
            Self::Waits(i, _) => format!("waits for {}", agent::name(*i)),
        }
    }

    /// With what it waits for, for other agents.
    pub fn whole(&self) -> String {
        match self {
            Self::Waits(_, what) if !what.is_empty() => format!("{}: {what}", self.words()),
            _ => self.words(),
        }
    }

    fn line(&self, commit: &str) -> String {
        match self {
            Self::Ready => format!("ready {commit}"),
            Self::Waits(i, what) => format!("waits {i} {what}"),
        }
    }

    /// `is_last` says whether that is still the agent's last commit. Once it made more, it is not ready any more.
    fn read(line: &str, is_last: impl FnOnce(&str) -> bool) -> Option<Self> {
        let (word, rest) = line.trim_end().split_once(' ')?;
        match word {
            "ready" => is_last(rest).then_some(Self::Ready),
            "waits" => {
                let (i, what) = rest.split_once(' ').unwrap_or((rest, ""));
                Some(Self::Waits(i.parse().ok().filter(|i| *i < 4)?, what.to_owned()))
            }
            _ => None,
        }
    }
}

fn file(project: &Project, agent: &str) -> Option<PathBuf> {
    Some(terminal::keep::using_file(&project.session_of(agent)).ok()?.with_extension("says"))
}

/// Cheap as long as the agent said nothing. Runs git if it said that it is ready.
pub fn of(project: &Project, agent: &str) -> Option<Says> {
    let line = std::fs::read_to_string(file(project, agent)?).ok()?;
    Says::read(&line, |commit| project.git(&["rev-parse", &format!("refs/heads/{}", project.branch_of(agent))]).is_ok_and(|now| now == commit))
}

/// It got a message, so it goes on.
pub fn goes_on(project: &Project, agent: &str) {
    if let Some(Says::Waits(..)) = of(project, agent)
        && let Some(file) = file(project, agent)
    {
        let _ = std::fs::remove_file(file);
    }
}

/// What the agent in `copy` says. Returns what to tell it.
pub fn say(project: &Project, me: &str, i: usize, copy: &Path, words: &[&str]) -> Result<String, String> {
    let (says, commit) = match words {
        ["ready"] if project.git => {
            if !Project::git_in(copy, &["status", "--porcelain"])?.is_empty() {
                return Err("Commit your changes first. What is not committed, the others cannot build on.".into());
            }
            (Says::Ready, project.git(&["rev-parse", &format!("refs/heads/{}", project.branch_of(me))])?)
        }
        ["ready"] => (Says::Ready, String::new()),
        ["waits", name, what @ ..] => {
            let who = agent::named(name).filter(|&w| w != i).ok_or_else(|| format!("No such agent: {name}. Ask the person in your answer if you wait for them."))?;
            let what: String = what.join(" ").split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
            (Says::Waits(who, what), String::new())
        }
        _ => return Err("Say ready, or waits NAME \"FOR WHAT\".".into()),
    };
    let file = file(project, me).ok_or("There is no place to keep that.")?;
    std::fs::write(&file, says.line(&commit)).map_err(|e| format!("could not write {}: {e}", file.display()))?;
    Ok(match says {
        Says::Ready => {
            // Reported done, so a job from agent 1 is over.
            crate::claim::end_job(project, me);
            "The others see that your work is ready, until you commit more.".into()
        }
        Says::Waits(who, _) => format!("The others see that you wait for {}. End your turn now, if nothing else is left to do.", agent::name(who)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_is_read_back() {
        let waits = Says::Waits(3, "the base of the walls".into());
        assert_eq!(Says::read(&waits.line(""), |_| false), Some(waits));
        assert_eq!(Says::read(&Says::Waits(0, String::new()).line(""), |_| false), Some(Says::Waits(0, String::new())));
        let ready = Says::Ready.line("abc");
        assert_eq!(Says::read(&ready, |c| c == "abc"), Some(Says::Ready));
        assert_eq!(Says::read(&ready, |c| c == "def"), None);
        assert!(Says::read("waits 7 x", |_| true).is_none() && Says::read("", |_| true).is_none());
    }
}
