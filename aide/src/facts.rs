//! What the graphs show, counted from the project's Git history and documents. Ported from Claude
//! Customizer's project-panel (MIT, by kc01-8), without its graphs about disk space.

use crate::board::{Board, document};
use crate::style::Hue;
use crate::usage::{local, when};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Line,
    Upright,
    Bars,
    Pie,
}

pub const FILE: &str = include_str!("../graphs.toml");

const COUNTS: [&str; 15] = [
    "size", "modules", "languages", "commits", "churn", "roadmap", "changelog", "biggest", "hotspots", "weekdays",
    "hours", "authors", "kinds", "docs", "folders",
];

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub name: String,
    pub title: String,
    pub form: Form,
    pub color: Hue,
    pub count: Option<String>,
    pub run: Option<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Specs {
    #[serde(default)]
    pub default: Vec<String>,
    #[serde(default, rename = "graph")]
    pub all: Vec<Spec>,
}

impl Default for Specs {
    fn default() -> Self {
        Self::parse(FILE).expect("a test reads it")
    }
}

impl Specs {
    pub fn parse(text: &str) -> Result<Self, String> {
        let specs: Self = toml::from_str(text).map_err(|e| {
            let before = e.span().and_then(|s| text.get(..s.start)).unwrap_or_default();
            let line = before.matches('\n').count() + 1;
            format!("graphs.toml, line {line}: {}", e.message().lines().next().unwrap_or_default())
        })?;
        for (i, g) in specs.all.iter().enumerate() {
            let wrong = |why: String| Err(format!("graphs.toml: {}: {why}", g.name));
            if g.name.is_empty() || g.name.contains(char::is_whitespace) {
                return wrong("a name is one word".into());
            }
            if specs.all[..i].iter().any(|o| o.name == g.name) {
                return wrong("two graphs have this name".into());
            }
            match (&g.count, &g.run) {
                (Some(count), None) if !COUNTS.contains(&count.as_str()) => {
                    return wrong(format!("AIDE cannot count \"{count}\", only {}", COUNTS.join(", ")));
                }
                (Some(_), None) | (None, Some(_)) => {}
                _ => return wrong("needs either count or run".into()),
            }
        }
        match specs.default.iter().find(|d| specs.at(d).is_none()) {
            Some(odd) => Err(format!("graphs.toml: default: there is no graph \"{odd}\"")),
            None => Ok(specs),
        }
    }

    pub fn at(&self, name: &str) -> Option<usize> {
        self.all.iter().position(|g| g.name == name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Graph {
    None(String),
    Columns { note: String, values: Vec<f64>, ticks: [String; 3] },
    Items { note: String, items: Vec<(String, f64)> },
}

/// Items in one graph, and moments in one over time.
const ROWS: usize = 7;
const MOMENTS: usize = 28;
/// A longer history than this is read only in part.
const MOST: usize = 5000;

struct Commit {
    time: i64,
    author: String,
    /// Path, lines added, lines removed.
    changes: Vec<(String, f64, f64)>,
}

struct Facts {
    files: Vec<(String, f64)>,
    commits: Vec<Commit>,
    whole: bool,
    board: Board,
    changelog: String,
    modules: String,
    now: i64,
}

fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("--no-optional-locks").arg("-C").arg(root).args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Whether a folder has more in it than one project, such as the home folder. Reading it all could take
/// minutes.
fn vast(root: &Path) -> bool {
    let (mut left, mut folders) = (50_000, vec![root.to_owned()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            left -= 1;
            if left == 0 {
                return true;
            }
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(entry.path());
            }
        }
    }
    false
}

/// How many commits there are on this branch.
pub fn commits_in(root: &Path) -> usize {
    git(root, &["rev-list", "--count", "HEAD"]).trim().parse().unwrap_or(0)
}

/// All graphs, in the order of `specs`. Slow: reads the whole history and runs the user's commands.
pub fn load(root: &Path, specs: &Specs) -> Vec<Graph> {
    let most = format!("--max-count={MOST}");
    let format = "--format=%x01%ct%x09%an";
    let log = git(root, &["-c", "core.quotepath=off", "log", &most, "--no-renames", "--numstat", format]);
    let files = match git(root, &["rev-parse", "--git-dir"]).is_empty() {
        true if vast(root) => String::new(),
        true => git(root, &["-c", "core.quotepath=off", "grep", "--no-index", "--exclude-standard", "-cI", ""]),
        false => git(root, &["-c", "core.quotepath=off", "grep", "-cI", ""]),
    };
    let commits = commits(&log);
    let facts = Facts {
        files: files.lines().filter_map(|l| l.rsplit_once(':')).filter_map(|(f, n)| Some((f.to_owned(), n.parse().ok()?))).collect(),
        whole: commits.len() < MOST,
        commits,
        board: Board::read(root),
        changelog: document(root, "CHANGELOG.md"),
        modules: document(root, "MODULE_MAP.md"),
        now: crate::usage::now(),
    };
    // Commands run next to each other, or the slowest would hold up the page many times.
    std::thread::scope(|s| {
        let all = specs.all.iter().map(|g| (g, g.run.as_ref().map(|run| s.spawn(|| output(root, run)))));
        let all: Vec<_> = all.collect();
        let one = |(g, run): (&Spec, Option<std::thread::ScopedJoinHandle<Result<String, String>>>)| match run {
            Some(run) => match run.join().unwrap_or_else(|_| Err("failed".into())) {
                Ok(text) => own(g, &text),
                Err(why) => Graph::None(why),
            },
            None => facts.graph(g.count.as_deref().unwrap_or_default()),
        };
        all.into_iter().map(one).collect()
    })
}

const PATIENCE: Duration = Duration::from_secs(10);

/// Output of a user's command, limited in time and size. Kills whatever it leaves running.
fn output(root: &Path, run: &str) -> Result<String, String> {
    let mut command = terminal::path::command("sh");
    command.args(["-c", run]).current_dir(root).process_group(0);
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run sh: {e}"))?;
    let read = |from: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = from.map(|f| f.take(1 << 20).read_to_end(&mut bytes));
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let said = read(child.stdout.take().map(|o| Box::new(o) as _));
    let complaint = read(child.stderr.take().map(|o| Box::new(o) as _));
    let until = Instant::now() + PATIENCE;
    let ended = loop {
        match child.try_wait() {
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(15)),
            other => break other.ok().flatten(),
        }
    };
    // The whole group, also what the command left behind, which would keep its output open.
    // SAFETY: sends a signal to the group this child leads, and nothing else.
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
    let _ = child.wait();
    let (said, complaint) = (said.join().unwrap_or_default(), complaint.join().unwrap_or_default());
    match ended {
        None => Err("Took longer than 10 seconds".into()),
        Some(status) if !status.success() && said.trim().is_empty() => {
            Err(complaint.lines().next().map_or("Printed nothing".into(), |l| l.chars().take(80).collect()))
        }
        Some(_) => Ok(said),
    }
}

fn own(g: &Spec, text: &str) -> Graph {
    let number = |w: &str| w.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n.max(0.0));
    let read = |line: &str| {
        let line = line.trim();
        if let Some(n) = number(line) {
            return Some((String::new(), n));
        }
        let last = line.rsplit_once(char::is_whitespace).and_then(|(name, n)| Some((name, number(n)?)));
        let first = || line.split_once(char::is_whitespace).and_then(|(n, name)| Some((name, number(n)?)));
        last.or_else(first).map(|(name, n)| (name.trim().to_owned(), n))
    };
    let items: Vec<_> = text.lines().filter_map(read).take(2000).collect();
    let note = g.note.clone();
    match g.form {
        _ if items.is_empty() => Graph::None("Its command printed no numbers".into()),
        Form::Pie => parts(items, note),
        Form::Bars => Graph::Items { note, items: items.into_iter().take(ROWS).collect() },
        Form::Upright if items.len() <= 12 => Graph::Items { note, items },
        _ => {
            let ticks = [0, items.len() / 2, items.len() - 1].map(|i| items[i].0.clone());
            Graph::Columns { note, values: items.iter().map(|i| i.1).collect(), ticks }
        }
    }
}

fn commits(log: &str) -> Vec<Commit> {
    let one = |block: &str| {
        let mut lines = block.lines();
        let (time, author) = lines.next()?.split_once('\t')?;
        let changes = lines.filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            let mut number = || parts.next().map(|n| n.parse().unwrap_or(0.0));
            let (added, removed) = (number()?, number()?);
            Some((parts.next()?.to_owned(), added, removed))
        });
        Some(Commit { time: time.parse().ok()?, author: author.to_owned(), changes: changes.collect() })
    };
    log.split('\x01').skip(1).filter_map(one).collect()
}

/// A number that stays short: 9,999, 12.3k, 4.5M.
pub fn short(n: f64) -> String {
    match n {
        1e6.. => format!("{:.1}M", n / 1e6).replace(".0M", "M"),
        1e4.. => format!("{:.1}k", n / 1e3).replace(".0k", "k"),
        1e3.. => format!("{:.0},{:03.0}", (n / 1e3).floor(), n % 1e3),
        _ => format!("{n:.0}"),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", short(n as f64), if n == 1 { one } else { many })
}

fn totals(pairs: impl Iterator<Item = (String, f64)>) -> Vec<(String, f64)> {
    let mut all: HashMap<String, f64> = HashMap::new();
    pairs.for_each(|(name, n)| *all.entry(name).or_default() += n);
    largest_first(all.into_iter().collect())
}

fn largest_first(mut all: Vec<(String, f64)>) -> Vec<(String, f64)> {
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all
}

/// Parts of a whole: what does not fit is summed into Other.
fn parts(mut items: Vec<(String, f64)>, note: String) -> Graph {
    if items.len() > ROWS {
        let rest = items.split_off(ROWS - 1);
        items.push(("Other".into(), rest.iter().map(|i| i.1).sum()));
    }
    Graph::Items { note, items }
}

fn ranking(items: Vec<(String, f64)>, note: &str) -> Graph {
    let mut items: Vec<_> = items.into_iter().take(ROWS).collect();
    let name = |path: &str, from: usize| {
        let parts: Vec<_> = path.split('/').collect();
        parts[parts.len().saturating_sub(from)..].join("/")
    };
    let short: Vec<_> = items.iter().map(|i| name(&i.0, 2)).collect();
    for (item, own) in items.iter_mut().zip(&short) {
        // Two that would read the same get the folder above as well.
        let shared = short.iter().filter(|s| *s == own).count() > 1;
        item.0 = if shared { name(&item.0, 3) } else { own.clone() };
    }
    Graph::Items { note: note.into(), items }
}

fn language(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let Some((_, end)) = file.trim_start_matches('.').rsplit_once('.') else { return "Other".into() };
    let end = end.to_lowercase();
    match end.as_str() {
        "rs" => "Rust",
        "ts" | "tsx" | "mts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "md" => "Markdown",
        "json" => "JSON",
        "sh" | "bash" => "Shell",
        "java" => "Java",
        "kt" => "Kotlin",
        "cs" => "C#",
        "c" | "h" => "C",
        "cpp" | "hpp" | "cc" => "C++",
        "go" => "Go",
        "rb" => "Ruby",
        "php" => "PHP",
        "swift" => "Swift",
        "html" => "HTML",
        "css" | "scss" => "CSS",
        "yml" | "yaml" => "YAML",
        "toml" => "TOML",
        "xml" => "XML",
        "lua" => "Lua",
        "sql" => "SQL",
        "gd" => "GDScript",
        "vue" => "Vue",
        "svelte" => "Svelte",
        _ => return format!(".{end}"),
    }
    .into()
}

/// Lock files are generated.
fn generated(path: &str) -> bool {
    [".lock", "-lock.json", "-lock.yaml"].iter().any(|end| path.ends_with(end))
}

fn kind(path: &str) -> &'static str {
    let path = path.to_lowercase();
    let (folders, file) = path.rsplit_once('/').unwrap_or(("", &path));
    let tests = folders.split('/').any(|f| matches!(f, "test" | "tests" | "__tests__" | "spec"));
    if tests || file.starts_with("test_") || [".test.", "_test.", ".spec.", "_spec."].iter().any(|t| file.contains(t)) {
        "Tests"
    } else if [".md", ".mdx", ".rst", ".txt", ".adoc"].iter().any(|e| file.ends_with(e)) {
        "Docs"
    } else {
        "Code"
    }
}

/// The time from the first moment to now, in equal parts.
struct Span {
    start: i64,
    length: i64,
}

impl Span {
    fn new(first: i64, now: i64) -> Self {
        let start = first.min(now - 3600);
        Self { start, length: now - start }
    }

    fn part(&self, time: i64) -> usize {
        ((time - self.start).max(0) as usize * MOMENTS / self.length as usize).min(MOMENTS - 1)
    }

    fn ticks(&self) -> [String; 3] {
        let format = match self.length / 86_400 {
            0 => c"%H:%M",
            1 => c"%m-%d %H:%M",
            2..300 => c"%b %-d",
            _ => c"%Y-%m",
        };
        [when(self.start, format), when(self.start + self.length / 2, format), "now".into()]
    }
}

impl Facts {
    fn over(&self, points: &[(i64, f64)], note: String) -> Graph {
        let Some(first) = points.iter().map(|p| p.0).min() else { return Graph::None("Nothing to count yet".into()) };
        let span = Span::new(first, self.now);
        let mut values = vec![0.0; MOMENTS];
        points.iter().for_each(|&(time, n)| values[span.part(time)] += n);
        Graph::Columns { note, values, ticks: span.ticks() }
    }

    fn by_lines(&self, name: impl Fn(&str) -> String) -> Vec<(String, f64)> {
        totals(self.files.iter().map(|(path, n)| (name(path), *n)))
    }

    fn size(&self) -> Graph {
        let current: f64 = self.files.iter().map(|f| f.1).sum();
        let first = self.commits.iter().map(|c| c.time).min().unwrap_or(self.now);
        let span = Span::new(first, self.now);
        let mut values = vec![0.0; MOMENTS];
        for c in &self.commits {
            values[span.part(c.time)] += c.changes.iter().map(|(_, a, r)| a - r).sum::<f64>();
        }
        // A history read to its start adds up from nothing. One cut short is worked back from now.
        let mut total = if self.whole { 0.0 } else { current - values.iter().sum::<f64>() };
        for v in &mut values {
            total += *v;
            *v = total.max(0.0);
        }
        values[MOMENTS - 1] = current;
        Graph::Columns { note: plural(current as usize, "line", "lines"), values, ticks: span.ticks() }
    }

    /// The headings of MODULE_MAP that name a folder or file, by their lines.
    fn modules(&self) -> Graph {
        let path = |heading: &str| {
            let heading = heading.replace('`', "");
            let end = [" — ", " – ", " - ", " ("].iter().filter_map(|s| heading.find(s)).min();
            heading[..end.unwrap_or(heading.len())].trim().trim_end_matches('/').to_owned()
        };
        let paths = self.modules.lines().filter_map(|l| l.strip_prefix("## ")).map(path);
        let sized = paths.map(|p| {
            let inside = |f: &str| match p.as_str() {
                "Root" => !f.contains('/'),
                _ => f == p || f.strip_prefix(&p).is_some_and(|rest| rest.starts_with('/')),
            };
            let lines = self.files.iter().filter(|f| inside(&f.0)).map(|f| f.1).sum();
            (p.rsplit('/').next().unwrap_or(&p).to_owned(), lines)
        });
        let sized = largest_first(sized.filter(|(_, n)| *n > 0.0).collect());
        match sized.len() {
            0 => Graph::None("Needs a DOCS/MODULE_MAP.md".into()),
            n => parts(sized, format!("{}, by lines", plural(n, "module", "modules"))),
        }
    }

    fn graph(&self, name: &str) -> Graph {
        let count = plural(self.commits.len(), "commit", "commits");
        match name {
            "modules" => return self.modules(),
            "roadmap" => {
                let b = &self.board;
                let items = [("To do", b.todo.len()), ("In progress", b.doing.len()), ("To check", b.check.len()), ("Done", b.done)];
                let all = items.iter().map(|i| i.1).sum();
                let items = items.iter().filter(|i| i.1 > 0).map(|i| (i.0.to_owned(), i.1 as f64)).collect();
                return if all == 0 { Graph::None("Needs a DOCS/ROADMAP.md".into()) } else { parts(items, plural(all, "item", "items")) };
            }
            "changelog" => {
                let days = self.changelog.lines().filter_map(|l| day(l.strip_prefix("## ")?));
                let days: Vec<_> = days.map(|t| (t.min(self.now), 1.0)).collect();
                if days.is_empty() {
                    return Graph::None("Needs dates in DOCS/CHANGELOG.md".into());
                }
                return self.over(&days, plural(days.len(), "entry", "entries"));
            }
            _ if self.files.is_empty() => return Graph::None("No files yet".into()),
            _ if self.commits.is_empty() => return Graph::None("No commits yet".into()),
            _ => {}
        }
        match name {
            "size" => self.size(),
            "languages" => {
                let written = self.files.iter().filter(|f| !generated(&f.0));
                parts(totals(written.map(|(path, n)| (language(path), *n))), "by lines".into())
            }
            "commits" => self.over(&self.commits.iter().map(|c| (c.time, 1.0)).collect::<Vec<_>>(), count),
            "churn" => {
                let changed = |c: &Commit| c.changes.iter().map(|(_, a, r)| a + r).sum::<f64>();
                let points: Vec<_> = self.commits.iter().map(|c| (c.time, changed(c))).collect();
                let all = points.iter().map(|p| p.1).sum();
                self.over(&points, format!("{} added or removed", short(all)))
            }
            "biggest" => {
                let written = self.files.iter().filter(|f| !generated(&f.0)).cloned();
                ranking(largest_first(written.collect()), "lines")
            }
            "hotspots" => {
                let touched = self.commits.iter().flat_map(|c| &c.changes).map(|c| (c.0.clone(), 1.0));
                ranking(totals(touched), "commits")
            }
            "weekdays" => {
                let mut days = [0.0; 7];
                self.commits.iter().for_each(|c| days[(local(c.time).tm_wday as usize + 6) % 7] += 1.0);
                let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                Graph::Items { note: count, items: names.iter().map(|n| n.to_string()).zip(days).collect() }
            }
            "hours" => {
                let mut values = vec![0.0; 24];
                self.commits.iter().for_each(|c| values[local(c.time).tm_hour as usize % 24] += 1.0);
                Graph::Columns { note: count, values, ticks: ["00:00", "12:00", "23:00"].map(String::from) }
            }
            "authors" => {
                let all = totals(self.commits.iter().map(|c| (c.author.clone(), 1.0)));
                let note = plural(all.len(), "person", "people");
                parts(all, note)
            }
            "kinds" => parts(self.by_lines(|f| kind(f).into()), "by lines".into()),
            "docs" => {
                let docs = self.files.iter().filter(|f| f.0.rsplit('/').nth(1) == Some("DOCS")).cloned();
                let docs: Vec<_> = docs.collect();
                if docs.is_empty() { Graph::None("Needs a DOCS folder in Git".into()) } else { ranking(largest_first(docs), "lines") }
            }
            _ => parts(self.by_lines(|f| f.split_once('/').map_or("top level", |f| f.0).into()), "by lines".into()),
        }
    }
}

/// Noon on the first date like 2026-12-30 in a heading, so that no time zone moves it to another day.
fn day(heading: &str) -> Option<i64> {
    let at = |i: usize| heading.get(i..i + 10);
    let date = (0..heading.len()).filter_map(at).find(|d| {
        d.bytes().enumerate().all(|(i, b)| if matches!(i, 4 | 7) { b == b'-' } else { b.is_ascii_digit() })
    })?;
    let part = |from: usize, to: usize| date[from..to].parse::<i64>().ok();
    let (y, m, d) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    Some(days(y, m, d) * 86_400 + 43_200)
}

/// Days since 1970, by the usual trick of starting the year in March.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        let now = 1_800_000_000;
        let log = format!(
            "\x01{}\tAnn\n\n10\t0\tsrc/a.rs\n5\t0\tDOCS/README.md\n\x01{}\tBen\n\n4\t2\tsrc/a.rs\n-\t-\tlogo.png\n",
            now - 200_000,
            now - 100
        );
        Facts {
            files: vec![("src/a.rs".into(), 12.0), ("DOCS/README.md".into(), 5.0)],
            commits: commits(&log),
            whole: true,
            board: Board::default(),
            changelog: "## 2026-12-30 — One\n## Not dated\n".into(),
            modules: "## src/ — code\n## `DOCS` (docs)\n## gone/\n".into(),
            now,
        }
    }

    #[test]
    fn counts_the_history() {
        let f = facts();
        let Graph::Columns { values, note, .. } = f.graph("size") else { panic!() };
        assert_eq!((values[0], values[MOMENTS - 1], note.as_str()), (15.0, 17.0, "17 lines"));
        let items = |name| match f.graph(name) {
            Graph::Items { items, .. } => items.into_iter().map(|(n, v)| format!("{n} {v}")).collect::<Vec<_>>(),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(items("modules"), ["src 12", "DOCS 5"]);
        assert_eq!(items("languages"), ["Rust 12", "Markdown 5"]);
        assert_eq!(items("hotspots"), ["src/a.rs 2", "DOCS/README.md 1", "logo.png 1"]);
        assert_eq!(items("kinds"), ["Code 12", "Docs 5"]);
        assert!(matches!(f.graph("roadmap"), Graph::None(_)));
        assert!(matches!(f.graph("changelog"), Graph::Columns { .. }));
    }

    #[test]
    fn dates_and_names() {
        assert_eq!(day("v1 — 1970-01-02"), Some(86_400 + 43_200));
        assert_eq!(day("2026-12-30 — x"), Some(1_798_588_800 + 43_200));
        assert!(generated("a/Cargo.lock") && generated("package-lock.json") && !generated("src/lock.rs"));
        assert_eq!(day("no date — here"), None);
        assert_eq!((short(9999.0), short(12_345.0), short(4.5e6)), ("9,999".into(), "12.3k".into(), "4.5M".into()));
        let long = (0..9).map(|i| (i.to_string(), 1.0)).collect();
        let Graph::Items { items, .. } = parts(long, String::new()) else { panic!() };
        assert_eq!((items.len(), &items[6]), (7, &("Other".to_string(), 3.0)));
    }

    #[test]
    fn the_file_describes_every_count_and_mistakes_are_named() {
        let specs = Specs::default();
        assert_eq!((specs.default.len(), specs.all.len()), (9, COUNTS.len()));
        // What it offers works once uncommented.
        let offered = FILE.replace("#: ", "");
        assert_eq!(Specs::parse(&offered).unwrap().all[0].name, "todos");
        let one = "[[graph]]\nname = 'a'\ntitle = 'A'\nform = 'pie'\ncolor = 'blue'\n";
        for (text, says) in [
            (one.to_owned(), "a: needs either"),
            (format!("{one}count = 'size'\nrun = 'ls'"), "a: needs either"),
            (format!("{one}count = 'sheep'"), "cannot count \"sheep\""),
            (format!("{one}run = 'ls'\n{one}run = 'ls'"), "two graphs"),
            (format!("default = ['b']\n{one}run = 'ls'"), "no graph \"b\""),
            (one.replace("pie", "cake"), "line 4"),
        ] {
            let why = Specs::parse(&text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn commands_of_the_users_own() {
        let here = Path::new("/");
        let g = |form| Spec {
            name: "x".into(),
            title: "X".into(),
            form,
            color: Hue::Cyan,
            count: None,
            run: None,
            note: "n".into(),
        };
        let text = output(here, "printf '  12 TODO\\nFIX ME 3\\nnothing\\n7\\n'").unwrap();
        let Graph::Items { items, .. } = own(&g(Form::Bars), &text) else { panic!() };
        assert_eq!(items, [("TODO".into(), 12.0), ("FIX ME".into(), 3.0), (String::new(), 7.0)]);
        let Graph::Columns { values, ticks, .. } = own(&g(Form::Line), "Mon 1\nTue 2\nWed 4") else { panic!() };
        assert_eq!((values, ticks), (vec![1.0, 2.0, 4.0], ["Mon", "Tue", "Wed"].map(String::from)));
        assert!(matches!(own(&g(Form::Pie), "hello"), Graph::None(_)));
        assert!(output(here, "echo oh no >&2; exit 3").unwrap_err().contains("oh no"));
        // Something left behind does not hold it up.
        let start = Instant::now();
        assert_eq!(output(here, "sleep 30 & echo 5").unwrap().trim(), "5");
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
