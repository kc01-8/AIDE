//! What an agent does between commits: the tasks it was given and each tool it used. Read from the
//! session's own record, whose place Claude Code tells its status line. The record's format is not
//! promised to stay, so anything unexpected in it is skipped.

use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub time: i64,
    /// The words of a task, the name of a tool, or what came of it.
    pub words: String,
    pub act: Act,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Task,
    /// Anything without a colour of its own.
    Tool,
    Passed,
    Failed,
    Docs,
    Edit,
    /// A row of the roadmap. Known by its commit, not from the session's record.
    Claim,
}

impl Act {
    /// Those with a colour, in the order of the settings.
    pub const COLORED: [Self; 5] = [Self::Passed, Self::Failed, Self::Docs, Self::Edit, Self::Claim];
}

/// What the last tests say about the work as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tested {
    Never,
    Passed,
    Failed,
    /// Files changed after they ran.
    Old,
}

pub fn tested(steps: &[Step]) -> Tested {
    let last = steps.iter().rposition(|s| matches!(s.act, Act::Passed | Act::Failed));
    match last {
        None => Tested::Never,
        Some(i) if steps[i + 1..].iter().any(|s| s.act == Act::Edit) => Tested::Old,
        Some(i) if steps[i].act == Act::Passed => Tested::Passed,
        Some(_) => Tested::Failed,
    }
}

/// What a command that takes a while is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Tests,
    Build,
}

/// What an agent has begun or was told, but has not done.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Coming {
    pub running: Vec<Kind>,
    /// Messages that wait until it is done with this one.
    pub queued: Vec<String>,
}

/// Something to come, as the timeline shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ahead {
    pub words: String,
    /// It has begun.
    pub begun: bool,
}

const BUILD: &str = "Build";

/// What is known about an agent's work, to tell what it will do.
#[derive(Debug, Clone, Copy, Default)]
pub struct Due {
    /// The project has tests, and docs.
    pub tests: bool,
    pub docs: bool,
    pub git: bool,
    /// It has claimed something, so it is going to change something.
    pub claimed: bool,
    /// It has changes that are not committed.
    pub unsaved: bool,
    /// Who gave it this, if another agent did.
    pub lead: Option<&'static str>,
}

/// What a working agent most likely does next, soonest first: what it did after earlier changes and has
/// not done since the last one, and how its turn ends. Never empty.
pub fn ahead(steps: &[Step], coming: &Coming, due: Due) -> Vec<Ahead> {
    let is_test = |s: &Step| matches!(s.act, Act::Passed | Act::Failed);
    let is_build = |s: &Step| s.act == Act::Tool && s.words == BUILD;
    let is_docs = |s: &Step| s.act == Act::Docs;
    let edit = steps.iter().rposition(|s| s.act == Act::Edit);
    let given = steps.iter().rposition(|s| s.act == Act::Task);
    // It still has to begin with what it claimed.
    let edits = due.claimed && !steps[given.unwrap_or(0)..].iter().any(|s| matches!(s.act, Act::Edit | Act::Docs));
    let missing = |done: &dyn Fn(&Step) -> bool| edits || edit.is_some_and(|e| !steps[e..].iter().any(done));
    let runs = |kind| coming.running.contains(&kind);
    let mut all = Vec::new();
    for (kind, words) in [(Kind::Build, "Build running"), (Kind::Tests, "Tests running")] {
        if runs(kind) {
            all.push(Ahead { words: words.into(), begun: true });
        }
    }
    let mut later = |yes: bool, words: &str| if yes { all.push(Ahead { words: words.into(), begun: false }) };
    later(edits, "Edits");
    later(steps.iter().any(is_build) && missing(&is_build) && !runs(Kind::Build), BUILD);
    later((due.tests || steps.iter().any(is_test)) && missing(&is_test) && !runs(Kind::Tests), "Tests");
    later(due.docs && missing(&is_docs), "Docs");
    later(due.git && (edits || due.unsaved), "Commit");
    if let Some(lead) = due.lead {
        later(true, &format!("Report to {lead}"));
    }
    coming.queued.iter().for_each(|words| later(true, words));
    if all.is_empty() {
        all.push(Ahead { words: "Answer".into(), begun: false });
    }
    all
}

/// More than this is not worth a dot each.
const MOST: usize = 1500;
/// How much of an old, long record is read at first.
const TAIL: u64 = 4 << 20;

/// Follows an agent's records as they grow. After /clear it goes on in another one.
#[derive(Default)]
pub struct Follower {
    file: String,
    /// How far each of them was read.
    read: HashMap<String, u64>,
    pub steps: Vec<Step>,
    /// Its last words to the user.
    pub said: String,
    /// Tools without a result yet: their id, and whether they run tests.
    waiting: Vec<(String, Option<Test>, i64)>,
    /// The waiting ones that build.
    building: Vec<String>,
    queue: VecDeque<String>,
}

/// A command that runs tests. `sure` if its exit code is that of the tests.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Test {
    sure: bool,
}

impl Follower {
    /// Reads what is new in `file`. Returns whether that changed the steps. Cheap when nothing is new.
    pub fn follow(&mut self, file: &str) -> bool {
        if self.file != file {
            self.file = file.to_owned();
            self.waiting.clear();
            self.building.clear();
            self.queue.clear();
        }
        let done = self.read.get(file).copied().unwrap_or(0);
        let length = std::fs::metadata(file).map_or(0, |m| m.len());
        if length <= done {
            return false;
        }
        let from = if done == 0 { length.saturating_sub(TAIL) } else { done };
        let mut new = Vec::new();
        let read = File::open(file).and_then(|mut f| {
            f.seek(SeekFrom::Start(from))?;
            f.take(length - from).read_to_end(&mut new)
        });
        // The last line may still be being written.
        let Some(end) = read.ok().and_then(|_| new.iter().rposition(|b| *b == b'\n')) else { return false };
        self.read.insert(file.to_owned(), from + end as u64 + 1);
        let (mut changed, before) = (false, (self.coming(), self.said.clone()));
        for line in new[..end].split(|b| *b == b'\n') {
            changed |= self.parse(line);
        }
        let extra = self.steps.len().saturating_sub(MOST);
        self.steps.drain(..extra);
        changed || (self.coming(), self.said.clone()) != before
    }

    pub fn coming(&self) -> Coming {
        let tests = self.waiting.iter().any(|w| w.1.is_some()).then_some(Kind::Tests);
        let build = (!self.building.is_empty()).then_some(Kind::Build);
        // Claude Code queues its own notes too, in angle brackets.
        let queued = self.queue.iter().filter(|w| !w.is_empty() && !w.starts_with('<')).cloned().collect();
        Coming { running: build.into_iter().chain(tests).collect(), queued }
    }

    /// Keeps the messages that wait the way Claude Code does.
    fn queued(&mut self, v: &Value) {
        let words = v["content"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        match v["operation"].as_str() {
            Some("enqueue") => self.queue.push_back(words),
            Some("dequeue") => drop(self.queue.pop_front()),
            Some("remove") => {
                let at = self.queue.iter().position(|w| *w == words).unwrap_or(0);
                self.queue.remove(at);
            }
            Some("popAll") => self.queue.clear(),
            _ => {}
        }
    }

    fn parse(&mut self, line: &[u8]) -> bool {
        let Ok(v) = serde_json::from_slice::<Value>(line) else { return false };
        if v["type"] == "queue-operation" {
            self.queued(&v);
            return false;
        }
        let yes = |name: &str| v[name].as_bool() == Some(true);
        if yes("isSidechain") || yes("isMeta") || yes("isCompactSummary") {
            return false;
        }
        let Some(time) = v["timestamp"].as_str().and_then(seconds) else { return false };
        let content = &v["message"]["content"];
        let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
        let of = |kind: &'static str| blocks.iter().filter(move |b| b["type"] == kind);
        let before = self.steps.len();
        match v["type"].as_str() {
            Some("user") if of("tool_result").next().is_some() => {
                return of("tool_result").fold(false, |changed, b| self.result(b, &v["toolUseResult"]) | changed);
            }
            Some("user") => {
                let words = content.as_str().or_else(|| of("text").next()?["text"].as_str()).unwrap_or_default();
                let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
                // Claude Code's own notes and commands are in angle brackets.
                if !words.is_empty() && !words.starts_with('<') && !words.starts_with("[Request interrupted") {
                    self.steps.push(Step { time, words, act: Act::Task });
                }
            }
            Some("assistant") => {
                let words: Vec<&str> = of("text").filter_map(|b| b["text"].as_str()).filter(|t| !t.trim().is_empty()).collect();
                if !words.is_empty() {
                    self.said = words.join("\n\n");
                }
                for b in of("tool_use") {
                    let Some(name) = b["name"].as_str() else { continue };
                    let command = b["input"]["command"].as_str().filter(|_| name == "Bash");
                    let (test, build) = (command.and_then(test), command.is_some_and(builds));
                    if let Some(id) = b["id"].as_str() {
                        if build {
                            self.building.push(id.to_owned());
                        }
                        self.waiting.push((id.to_owned(), test, time));
                    }
                    let words = if build && test.is_none() { BUILD } else { name };
                    self.steps.push(Step { time, words: words.to_owned(), act: Act::Tool });
                }
            }
            _ => {}
        }
        self.steps.len() != before
    }

    /// Gives a tool's step its colour, now that it is known what came of it.
    fn result(&mut self, block: &Value, more: &Value) -> bool {
        let Some(at) = self.waiting.iter().position(|w| block["tool_use_id"] == w.0.as_str()) else { return false };
        self.building.retain(|id| block["tool_use_id"] != id.as_str());
        // The steps of the waiting tools are the last plain ones, in the same order.
        let behind = self.waiting.len() - at;
        let (_, test, time) = self.waiting.remove(at);
        let plain = self.steps.iter().enumerate().rev().filter(|(_, s)| s.act == Act::Tool && s.time >= time);
        let Some(step) = plain.map(|(i, _)| i).nth(behind - 1).or_else(|| self.steps.iter().rposition(|s| s.time == time)) else {
            return false;
        };
        let mut found = Vec::new();
        if let Some(passed) = test.and_then(|t| outcome(t, block, more)) {
            let (act, words) = if passed { (Act::Passed, "Tests passed") } else { (Act::Failed, "Tests failed") };
            found.push((act, words.to_owned()));
        }
        let failed = block["is_error"].as_bool() == Some(true);
        let one = more["filePath"].as_str().filter(|_| more["structuredPatch"].is_array() || more["oldString"].is_string());
        let many = more["bashEditDiff"]["changedFiles"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let files: Vec<&str> = one.into_iter().chain(many).filter(|_| !failed).collect();
        let name = |f: &&str| f.rsplit('/').next().unwrap_or(f).to_owned();
        if let Some(doc) = files.iter().find(|f| is_doc(f)) {
            found.push((Act::Docs, name(doc)));
        } else if let Some(file) = files.first().filter(|_| found.is_empty()) {
            found.push((Act::Edit, name(file)));
        }
        let changed = !found.is_empty();
        for (k, (act, words)) in found.into_iter().enumerate() {
            let new = Step { time, words, act };
            if k == 0 { self.steps[step] = new } else { self.steps.insert(step + k, new) }
        }
        changed
    }
}

fn is_doc(file: &str) -> bool {
    let file = file.to_lowercase();
    file.contains("/docs/") || [".md", ".rst", ".adoc"].iter().any(|end| file.ends_with(end))
}

/// A shell command without what it writes into a file or another program.
fn code(command: &str) -> String {
    let mut lines = Vec::new();
    let mut until: Option<String> = None;
    for line in command.lines() {
        if let Some(end) = &until {
            if line.trim() == end { until = None }
            continue;
        }
        if let Some((_, rest)) = line.split_once("<<") {
            let end = rest.trim_start_matches('-').trim_start().trim_start_matches(['\'', '"']);
            let end: String = end.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            until = Some(end).filter(|e| !e.is_empty());
        }
        lines.push(line);
    }
    lines.join("\n")
}

fn parts(code: &str) -> Vec<&str> {
    code.split(['\n', ';', '|', '&', '(', ')']).map(str::trim).filter(|p| !p.is_empty()).collect()
}

/// Whether a shell command runs tests.
fn test(command: &str) -> Option<Test> {
    let all = code(command);
    let parts = parts(&all);
    let at = parts.iter().rposition(|p| runs_tests(p))?;
    Some(Test { sure: at + 1 == parts.len() || !all.contains(['|', ';', '\n']) })
}

/// Whether a shell command builds the project.
fn builds(command: &str) -> bool {
    parts(&code(command)).iter().any(|part| {
        let words = program(part);
        let Some(first) = words.first() else { return false };
        let named = first.contains('.') && first.split(['-', '_', '.']).any(|p| p == "build");
        let asked = words[1..].iter().any(|w| ["build", "assemble", "package"].contains(&w.as_str()) || w.starts_with("build:"));
        named || first == "tsc" || first == "make" && words.len() == 1 || asked && (RUNNERS.contains(&first.as_str()) || first == "vite")
    })
}

const RUNNERS: [&str; 22] = [
    "cargo", "npm", "pnpm", "yarn", "bun", "npx", "go", "make", "just", "dotnet", "gradle", "gradlew", "mvn", "mvnw",
    "deno", "swift", "zig", "python", "python3", "uv", "poetry", "bundle",
];

/// The first words of a part, from the program's name on.
fn program(part: &str) -> Vec<String> {
    let base = |w: &str| w.rsplit('/').next().unwrap_or(w).to_owned();
    let words = part.split_whitespace().skip_while(|w| {
        w.contains('=') || ["timeout", "time", "env", "nice", "exec", "sudo"].contains(w) || w.starts_with(|c: char| c.is_ascii_digit())
    });
    words.take(6).map(base).collect()
}

fn runs_tests(part: &str) -> bool {
    const TESTERS: [&str; 10] =
        ["pytest", "jest", "vitest", "ctest", "rspec", "phpunit", "mocha", "tox", "unittest", "nextest"];
    let words = program(part);
    let Some(first) = words.first() else { return false };
    // A script of the project's own, such as run-tests.sh.
    let script = part.contains('/') || first.contains('.');
    let named = |w: &str| w.split(['-', '_', '.']).any(|p| p == "test" || p == "tests" || p == "check");
    let runner = RUNNERS.contains(&first.as_str());
    TESTERS.contains(&first.as_str())
        || script && named(first)
        || runner && words[1..].iter().any(|w| TESTERS.contains(&w.as_str()) || w == "test" || w == "tests" || w.starts_with("test:"))
}

/// Whether the tests passed. None if that cannot be told, because red and green have to be true.
fn outcome(test: Test, block: &Value, more: &Value) -> Option<bool> {
    let parts = block["content"].as_array().map(Vec::as_slice).unwrap_or_default();
    let text = block["content"].as_str().or_else(|| parts.iter().find_map(|p| p["text"].as_str())).unwrap_or_default();
    if more["backgroundTaskId"].is_string() || more["interrupted"].as_bool() == Some(true) || text.contains("Command timed out") {
        return None;
    }
    if block["is_error"].as_bool() == Some(true) {
        // Otherwise it was refused, and never ran.
        return text.trim_start().starts_with("Exit code").then_some(false);
    }
    if more["hiddenRunFailure"] == "tests" {
        return Some(false);
    }
    let count = |word: &str| {
        let before = text.match_indices(word).map(|(i, _)| text[..i].trim_end());
        before.filter_map(|b| b.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok()).any(|n| n > 0)
    };
    let bad = ["test result: FAILED", "FAILED", "could not compile", "--- FAIL"].iter().any(|w| text.contains(w));
    if bad || count(" failed") || count(" failures") || count(" failing") {
        return Some(false);
    }
    let good = text.contains("test result: ok") || count(" passed") || count(" passing") || text.lines().any(|l| l.starts_with("ok ") || l.starts_with("PASS"));
    (test.sure || good).then_some(true)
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

    const AT: &str = r#""timestamp":"2026-12-30T00:00:05.1Z""#;

    fn uses(id: &str, name: &str, input: Value) -> String {
        let tool = serde_json::json!({"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]});
        format!(r#"{{"type":"assistant",{AT},"message":{tool}}}"#)
    }

    fn gives(id: &str, text: &str, wrong: bool, more: Value) -> String {
        let result = serde_json::json!({"content": [{"type": "tool_result", "tool_use_id": id, "content": text, "is_error": wrong}]});
        format!(r#"{{"type":"user",{AT},"message":{result},"toolUseResult":{more}}}"#)
    }

    #[test]
    fn follows_a_record_as_it_grows() {
        let path = std::env::temp_dir().join(format!("aide-steps-{}", std::process::id()));
        let name = path.to_str().unwrap();
        let mut file = File::create(&path).unwrap();
        let mut follower = Follower::default();
        write!(file, "{{\"type\":\"mode\"}}\nnot json\n").unwrap();
        writeln!(file, r#"{{"type":"user",{AT},"message":{{"content":"fix  the\nprice"}}}}"#).unwrap();
        writeln!(file, r#"{{"type":"user",{AT},"message":{{"content":"<command-name>/model</command-name>"}}}}"#).unwrap();
        assert!(follower.follow(name));
        assert_eq!(follower.steps, [Step { time: 1_798_588_805, words: "fix the price".into(), act: Act::Task }]);
        assert!(!follower.follow(name));

        write!(file, "{}", uses("a", "Edit", Value::Null)).unwrap();
        assert!(!follower.follow(name), "half a line is not a step yet");
        writeln!(file).unwrap();
        assert!(follower.follow(name));
        assert_eq!((follower.steps.len(), follower.steps[1].words.as_str()), (2, "Edit"));
        // After /clear it goes on in another record, and what was done stays done.
        assert!(!follower.follow("/nowhere"));
        assert!(!follower.follow(name));
        assert_eq!(follower.steps.len(), 2);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_step_says_what_came_of_it() {
        use serde_json::json;
        let mut f = Follower::default();
        let bash = |id, command: &str| uses(id, "Bash", json!({"command": command}));
        let none = || json!({});
        let lines = [
            bash("1", "cargo test"),
            uses("2", "Edit", none()),
            uses("3", "Read", none()),
            // Out of order, as with several tools at once.
            gives("2", "", false, json!({"filePath": "/x/src/main.rs", "structuredPatch": []})),
            gives("1", "test result: ok. 3 passed; 0 failed", false, none()),
            gives("3", "", false, json!({"type": "text", "file": {"filePath": "/x/DOCS/A.md"}})),
            bash("4", "cargo test 2>&1 | tail -3"),
            gives("4", "tail", false, json!({"hiddenRunFailure": "tests"})),
            bash("5", "./edit.py && npm test"),
            gives("5", "", false, json!({"bashEditDiff": {"changedFiles": ["/x/a.rs", "/x/DOCS/CHANGELOG.md"]}})),
            bash("6", "ls"),
            gives("6", "", false, none()),
        ];
        for line in &lines {
            f.parse(line.as_bytes());
        }
        let all: Vec<_> = f.steps.iter().map(|s| (s.act, s.words.as_str())).collect();
        let wanted = [
            (Act::Passed, "Tests passed"),
            (Act::Edit, "main.rs"),
            (Act::Tool, "Read"),
            (Act::Failed, "Tests failed"),
            (Act::Passed, "Tests passed"),
            (Act::Docs, "CHANGELOG.md"),
            (Act::Tool, "Bash"),
        ];
        assert_eq!(all, wanted);
    }

    #[test]
    fn knows_a_command_that_runs_tests() {
        for yes in [
            "cargo test", "cd aide && cargo test --release", "RUST_LOG=1 timeout 90 cargo nextest run", "npm run test", "pytest -q",
            "python3 -m unittest", "./run-tests.sh", "./check.py use", "go test ./...", "npm run test:unit",
            "cat > a <<'E'\nx\nE\ncargo test",
        ] {
            assert!(test(yes).is_some(), "{yes}");
        }
        for no in [
            "cargo build", "git commit -m 'cargo test'", "ls test", "cat tests/a.rs", "test -f x", "cargo check", "grep test src",
            "cat > a <<E\ncargo test\nE", "mkdir tests",
        ] {
            assert!(test(no).is_none(), "{no}");
        }
    }

    #[test]
    fn red_and_green_only_when_it_is_known() {
        use serde_json::json;
        let of = |command: &str, text: &str, wrong: bool, more: Value| {
            outcome(test(command).unwrap(), &json!({"content": text, "is_error": wrong}), &more)
        };
        assert_eq!(of("make test", "", false, json!({})), Some(true));
        assert_eq!(of("make test", "Exit code 2", true, json!({})), Some(false));
        assert_eq!(of("make test", "The user doesn't want to proceed", true, json!({})), None);
        assert_eq!(of("make test", "", false, json!({"backgroundTaskId": "b"})), None);
        // The exit code is that of tail.
        assert_eq!(of("make test | tail -1", "bye", false, json!({})), None);
        assert_eq!(of("pytest | tail -1", "12 passed in 1s", false, json!({})), Some(true));
        assert_eq!(of("pytest | tail -1", "2 failed, 12 passed", false, json!({})), Some(false));
        assert_eq!(of("pytest | tail -1", "0 failed, 12 passed", false, json!({})), Some(true));
    }

    /// What it makes of a real record: AIDE_RECORD=file cargo test real_record -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_record() {
        let text = std::fs::read_to_string(std::env::var("AIDE_RECORD").unwrap()).unwrap();
        let mut f = Follower::default();
        text.lines().for_each(|l| drop(f.parse(l.as_bytes())));
        for act in Act::COLORED.into_iter().chain([Act::Task, Act::Tool]) {
            println!("{act:?} {}", f.steps.iter().filter(|s| s.act == act).count());
        }
    }

    #[test]
    fn knows_what_is_still_to_come() {
        for (command, build) in [("cargo build --release 2>&1 | tail", true), ("cd app && npm run build", true), ("make", true), ("./build.sh", true), ("cargo test", false), ("echo build", false), ("git log build", false), ("cat <<E\ncargo build\nE", false)] {
            assert_eq!(builds(command), build, "{command}");
        }
        let step = |act, words: &str| Step { time: 0, words: words.into(), act };
        let words = |steps: &[Step], coming: &Coming| ahead(steps, coming, Due { tests: true, docs: true, ..Due::default() }).into_iter().map(|a| a.words).collect::<Vec<_>>();
        let mut steps = vec![step(Act::Task, "Do it")];
        assert_eq!(words(&steps, &Coming::default()), ["Answer"], "nothing else is known before a change");
        let all = Due { tests: true, docs: true, git: true, claimed: true, unsaved: false, lead: Some("Alpha") };
        let known = |due: Due, steps: &[Step]| ahead(steps, &Coming::default(), due).into_iter().map(|a| a.words).collect::<Vec<_>>();
        assert_eq!(known(all, &steps), ["Edits", "Tests", "Docs", "Commit", "Report to Alpha"]);
        let changed = [step(Act::Task, "Do it"), step(Act::Edit, "a.rs"), step(Act::Passed, "Tests passed")];
        assert_eq!(known(Due { unsaved: true, lead: None, ..all }, &changed), ["Docs", "Commit"]);
        steps.extend([step(Act::Tool, BUILD), step(Act::Edit, "a.rs")]);
        assert_eq!(words(&steps, &Coming::default()), ["Build", "Tests", "Docs"]);
        let coming = Coming { running: vec![Kind::Tests], queued: vec!["and the icon".into()] };
        assert_eq!(words(&steps, &coming), ["Tests running", "Build", "Docs", "and the icon"]);
        steps.extend([step(Act::Tool, BUILD), step(Act::Passed, "Tests passed"), step(Act::Docs, "CHANGELOG.md")]);
        assert_eq!(words(&steps, &Coming::default()), ["Answer"]);

        let mut f = Follower::default();
        let queue = |operation: &str, content: &str| serde_json::json!({"type": "queue-operation", "operation": operation, "timestamp": "2026-12-30T18:13:02.123Z", "content": content}).to_string();
        for (operation, content, left) in [("enqueue", "<task-notification>x", 0), ("enqueue", "one", 1), ("enqueue", "two", 2), ("dequeue", "", 2), ("remove", "two", 1), ("dequeue", "", 0)] {
            f.parse(queue(operation, content).as_bytes());
            assert_eq!(f.coming().queued.len(), left, "{operation} {content}");
        }
    }
}
