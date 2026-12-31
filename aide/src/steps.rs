//! What an agent does between commits: the tasks it was given and each tool it used. Read from the
//! session's own record, whose place Claude Code tells its status line. The record's format is not
//! promised to stay, so anything unexpected in it is skipped.

use serde_json::Value;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub time: i64,
    /// The words of a task, or the name of a tool.
    pub words: String,
    pub task: bool,
}

/// More than this is not worth a dot each.
const MOST: usize = 120;
/// How much of an old, long record is read at first.
const TAIL: u64 = 4 << 20;

/// Follows one session's record as it grows.
#[derive(Default)]
pub struct Follower {
    file: String,
    read: u64,
    pub steps: Vec<Step>,
}

impl Follower {
    /// Reads what is new in `file`. Returns whether that changed the steps. Cheap when nothing is new.
    pub fn follow(&mut self, file: &str) -> bool {
        let mut changed = false;
        if self.file != file {
            changed = !self.steps.is_empty();
            *self = Self { file: file.to_owned(), ..Self::default() };
        }
        let length = std::fs::metadata(file).map_or(0, |m| m.len());
        if length <= self.read {
            return changed;
        }
        let from = if self.read == 0 { length.saturating_sub(TAIL) } else { self.read };
        let mut new = Vec::new();
        let read = File::open(file).and_then(|mut f| {
            f.seek(SeekFrom::Start(from))?;
            f.take(length - from).read_to_end(&mut new)
        });
        // The last line may still be being written.
        let Some(end) = read.ok().and_then(|_| new.iter().rposition(|b| *b == b'\n')) else { return changed };
        self.read = from + end as u64 + 1;
        let before = self.steps.len();
        for line in new[..end].split(|b| *b == b'\n') {
            parse(line, &mut self.steps);
        }
        changed |= self.steps.len() != before;
        let extra = self.steps.len().saturating_sub(MOST);
        self.steps.drain(..extra);
        changed
    }
}

fn parse(line: &[u8], steps: &mut Vec<Step>) {
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return };
    let yes = |name: &str| v[name].as_bool() == Some(true);
    if yes("isSidechain") || yes("isMeta") || yes("isCompactSummary") {
        return;
    }
    let Some(time) = v["timestamp"].as_str().and_then(seconds) else { return };
    let content = &v["message"]["content"];
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let of = |kind: &'static str| blocks.iter().filter(move |b| b["type"] == kind);
    match v["type"].as_str() {
        Some("user") if of("tool_result").next().is_none() => {
            let words = content.as_str().or_else(|| of("text").next()?["text"].as_str()).unwrap_or_default();
            let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
            // Claude Code's own notes and commands are in angle brackets.
            if !words.is_empty() && !words.starts_with('<') && !words.starts_with("[Request interrupted") {
                steps.push(Step { time, words, task: true });
            }
        }
        Some("assistant") => {
            let tools = of("tool_use").filter_map(|b| b["name"].as_str());
            steps.extend(tools.map(|name| Step { time, words: name.to_owned(), task: false }));
        }
        _ => {}
    }
}

/// Seconds since 1970 of a time like 2026-12-30T18:13:02.123Z.
fn seconds(time: &str) -> Option<i64> {
    let part = |from: usize, to: usize| time.get(from..to)?.parse::<i64>().ok();
    let day = crate::facts::days(part(0, 4)?, part(5, 7)?, part(8, 10)?);
    Some(day * 86_400 + part(11, 13)? * 3600 + part(14, 16)? * 60 + part(17, 19)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn follows_a_record_as_it_grows() {
        let path = std::env::temp_dir().join(format!("aide-steps-{}", std::process::id()));
        let name = path.to_str().unwrap();
        let mut file = File::create(&path).unwrap();
        let mut follower = Follower::default();
        let at = r#""timestamp":"2026-12-30T00:00:05.1Z""#;
        write!(file, "{{\"type\":\"mode\"}}\nnot json\n").unwrap();
        writeln!(file, r#"{{"type":"user",{at},"message":{{"content":"fix  the\nprice"}}}}"#).unwrap();
        writeln!(file, r#"{{"type":"user",{at},"message":{{"content":"<command-name>/model</command-name>"}}}}"#).unwrap();
        assert!(follower.follow(name));
        assert_eq!(follower.steps, [Step { time: 1_798_588_805, words: "fix the price".into(), task: true }]);
        assert!(!follower.follow(name));

        let tool = r#""message":{"content":[{"type":"thinking"},{"type":"tool_use","name":"Edit"}]}"#;
        write!(file, r#"{{"type":"assistant",{at},{tool}}}"#).unwrap();
        assert!(!follower.follow(name), "half a line is not a step yet");
        write!(file, "\n{{\"type\":\"user\",{at},\"message\":{{\"content\":[{{\"type\":\"tool_result\"}}]}}}}\n").unwrap();
        assert!(follower.follow(name));
        assert_eq!((follower.steps.len(), follower.steps[1].words.as_str()), (2, "Edit"));
        assert!(follower.follow("/nowhere"));
        assert!(follower.steps.is_empty());
        std::fs::remove_file(path).unwrap();
    }
}
