//! Agent 1 leads the others. It runs a small command, `crew`, that asks the AIDE window it belongs to.
//! Only what the app knows and allows comes of it: an agent cannot accept, stop or close another one.

use crate::project::Project;
use serde_json::{Value, json};
use std::time::Duration;

pub const FLAG: &str = "--crew";
/// Who leads.
pub const LEAD: usize = 0;

/// What an agent asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Show,
    Send(String, String),
    Read(String),
    /// Takes back what it gave an agent.
    End(String),
    /// What is new since the last time. Empty if nothing is.
    News,
}

/// An agent's question to the app, and where the answer goes.
#[derive(Debug, Clone)]
pub struct Call {
    /// By its place among the four.
    pub from: usize,
    pub ask: Ask,
    pub answer: std::sync::mpsc::Sender<Result<String, String>>,
}

pub fn script() -> String {
    terminal::keep::crew_script().map_or("crew".into(), |f| f.display().to_string())
}

/// What goes with a line that agent 1 has to work out with the others.
pub fn task(line: &str) -> String {
    format!("{line}\n\nYou lead this. Run {} to see the other agents and how to work with them.", script())
}

/// What `crew` alone prints.
pub fn guide(me: &str, agents: &[String], git: bool) -> String {
    include_str!("../crew.md")
        .replace("{changes}", if git { include_str!("../crew-git.md") } else { include_str!("../crew-plain.md") }.trim_end())
        .replace("{me}", me)
        .replace("{agents}", &agents.join("\n"))
        .replace("{crew}", &script())
}

/// Why this must not be typed into an agent, if so. To Claude Code these are commands of its own and of
/// the shell, which only the person gives.
pub fn refused(text: &str) -> Option<&'static str> {
    match text.trim() {
        "" => Some("There is no text to send."),
        t if t.starts_with(['/', '!', '#']) => Some("Texts that start with / ! or # are commands, and only the person gives those."),
        _ => None,
    }
}

impl Ask {
    fn read(words: &[&str]) -> Option<Self> {
        match words {
            [] | ["help" | "list" | "status"] => Some(Self::Show),
            ["send", name, text @ ..] if !text.is_empty() => Some(Self::Send((*name).into(), text.join(" "))),
            ["end", name] => Some(Self::End((*name).into())),
            ["read", name] => Some(Self::Read((*name).into())),
            ["news"] => Some(Self::News),
            _ => None,
        }
    }
}

/// Reads what came through the window's socket.
pub fn call(text: &str, answer: std::sync::mpsc::Sender<Result<String, String>>) -> Option<Call> {
    let all: Value = serde_json::from_str(text).ok()?;
    let words: Vec<&str> = all["crew"].as_array()?.iter().filter_map(Value::as_str).collect();
    let from = usize::try_from(all["from"].as_u64()?).ok().filter(|i| *i < 4)?;
    Some(Call { from, ask: Ask::read(&words)?, answer })
}

/// The command itself, in an agent's session. None if this is not it.
pub fn run(args: &[String]) -> Option<i32> {
    let [flag, words @ ..] = args else { return None };
    if flag != FLAG {
        return None;
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let session = std::env::var("SHPOOL_SESSION_NAME").unwrap_or_default();
    // For every agent, and without the window.
    if let ["ready" | "waits", ..] = words[..] {
        let here = std::path::Path::new(".");
        crate::in_use::know_names(here);
        let found = crate::in_use::whose(here).ok_or("This works only for an agent in AIDE, in its own copy of the project.".to_owned());
        return Some(match found.and_then(|(project, me, i)| crate::says::say(&project, &me, i, here, &words)) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        });
    }
    let early = (words.first() == Some(&"send")).then(|| crate::claim::cannot_lend(std::path::Path::new("."))).flatten();
    if let Some(why) = early {
        eprintln!("{why}");
        return Some(1);
    }
    let done = match (Project::set_of(&session), Project::agent_of(&session)) {
        (Some(set), Some(from)) if words == ["wait"] => wait(&set, from),
        (Some(set), Some(from)) if Ask::read(&words).is_some() => ask(&set, from, &words),
        (Some(_), Some(_)) => Err(format!("Use: {0}   {0} send NAME \"TEXT\"   {0} read NAME   {0} end NAME   {0} wait   {0} ready   {0} waits NAME \"FOR WHAT\"", script())),
        _ => Err("This works only for agents in AIDE.".into()),
    };
    Some(match done {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    })
}

const AWAY: &str = "AIDE is not open.";

fn ask(set: &str, from: usize, words: &[&str]) -> Result<String, String> {
    let answer = crate::instance::ask(set, &json!({"crew": words, "from": from}).to_string()).ok_or(AWAY)?;
    let answer: Value = serde_json::from_str(&answer).map_err(|_| "AIDE gave no answer.")?;
    let text = |what: &str| answer[what].as_str().map(str::to_owned);
    match text("ok") {
        Some(done) => Ok(done),
        None => Err(text("no").unwrap_or_else(|| "AIDE gave no answer.".into())),
    }
}

/// Asks until there is something new. The window may be closed and opened again meanwhile.
fn wait(set: &str, from: usize) -> Result<String, String> {
    let parent = std::os::unix::process::parent_id();
    let mut away = false;
    loop {
        match ask(set, from, &["news"]) {
            // What happened meanwhile, it does not know.
            Ok(_) if away => return Ok(format!("AIDE was closed for a while. Run {} to see where everyone is.", script())),
            Ok(news) if news.is_empty() => {}
            Err(why) if why == AWAY => away = true,
            done => return done,
        }
        std::thread::sleep(Duration::from_secs(1));
        // Its session ended.
        if std::os::unix::process::parent_id() != parent {
            return Err("The agent is gone.".into());
        }
    }
}

/// What goes back through the socket.
pub fn answered(done: Result<String, String>) -> String {
    match done {
        Ok(text) => json!({"ok": text}),
        Err(why) => json!({"no": why}),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_agents_ask() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let read = |text: &str| call(text, tx.clone()).map(|c| (c.from, c.ask));
        assert_eq!(read(r#"{"crew":[],"from":0}"#), Some((0, Ask::Show)));
        assert_eq!(read(r#"{"crew":["send","bravo","Look","around"],"from":0}"#), Some((0, Ask::Send("bravo".into(), "Look around".into()))));
        for wrong in ["show", r#"{"crew":["send","bravo"],"from":0}"#, r#"{"crew":["accept","bravo"],"from":0}"#, r#"{"crew":[],"from":4}"#, r#"{"crew":[]}"#] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert!(refused(" /clear").is_some() && refused("!rm x").is_some() && refused("").is_some() && refused("Look at src/a.rs").is_none());
    }

    #[test]
    fn the_guide_has_no_gaps() {
        for git in [true, false] {
            let guide = guide("Alpha", &["- Bravo: free".into()], git);
            assert!(!guide.contains(['{', '}']) && guide.contains("You are Alpha") && guide.contains("ROADMAP") == git);
            assert!(guide.len() < 3600, "{}", guide.len());
        }
    }
}
