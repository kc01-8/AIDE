//! The project's roadmap and recent changes, read from its `DOCS` folder. The rules are those of
//! Claude Customizer's project panel.

use crate::claim::{self, Claim};
use crate::project::Project;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Board {
    pub changes: Vec<String>,
    pub doing: Vec<String>,
    /// Built, and waiting for the user to look at it.
    pub check: Vec<String>,
    pub todo: Vec<String>,
    pub done: usize,
    /// Whether there is a roadmap or a change log at all.
    pub docs: bool,
    pub claims: Vec<Claim>,
    /// Whether the project has tests, going by its files.
    pub tests: bool,
}

pub fn document(root: &Path, name: &str) -> String {
    std::fs::read_to_string(file(root, name)).unwrap_or_default()
}

pub fn file(root: &Path, name: &str) -> PathBuf {
    root.join("DOCS").join(name)
}

fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let end = rest[at..].find(')').map_or(rest.len(), |e| at + e + 1);
        out += &rest[..at].replacen('[', "", 1);
        rest = &rest[end..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().to_owned()
}

/// What a title starts with, apart from the rest: the date of a change in short, or the number of a
/// roadmap item.
pub fn split(title: &str) -> (String, &str) {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let part = |t: &str| t.parse::<usize>().ok();
    if let Some((date, rest)) = title.split_once(' ') {
        let mut parts = date.split('-');
        if let (Some(_), Some(month), Some(day), None) =
            (parts.next().and_then(part), parts.next().and_then(part), parts.next().and_then(part), parts.next())
            && let Some(month) = month.checked_sub(1).and_then(|m| MONTHS.get(m))
        {
            return (format!("{month} {day}"), rest.trim_start_matches(['—', '–', '-', ':', ' ']));
        }
        let number = date.strip_suffix('.').filter(|n| n.len() < 4 && n.starts_with(|c: char| c.is_ascii_digit()));
        if let Some(number) = number {
            return (number.to_owned(), rest.trim_start());
        }
    }
    (String::new(), title)
}

impl Board {
    pub fn load(project: &Project) -> Self {
        let root = project.root();
        let mut board = Self::read(root);
        // The claims know it before the roadmap here does.
        board.claims = claim::all(project);
        board.tests = !crate::master::tests(root).is_empty();
        let free = |title: &String| !board.claims.iter().any(|c| c.is(title));
        board.doing.retain(free);
        board.todo.retain(free);
        board
    }

    /// The documents alone.
    pub fn read(root: &Path) -> Self {
        let docs = ["ROADMAP.md", "CHANGELOG.md"].iter().any(|name| file(root, name).exists());
        Self { docs, ..Self::parse(&document(root, "ROADMAP.md"), &document(root, "CHANGELOG.md")) }
    }

    fn parse(roadmap: &str, changes: &str) -> Self {
        let mut board = Self::default();
        // Only versions and dates, not headings that explain the file.
        let dated = |t: &String| t.starts_with(|c: char| c == '[' || c == 'v' || c.is_ascii_digit());
        let titles = changes.lines().filter_map(|l| l.strip_prefix("## ")).map(plain);
        board.changes = titles.filter(dated).take(6).collect();
        for line in roadmap.lines().filter(|l| l.starts_with('|')) {
            let mut cells = line.split('|').skip(1);
            let (Some(title), Some(status)) = (cells.next(), cells.next()) else { continue };
            let (title, status) = (plain(title), status.trim());
            if status.starts_with('✅') {
                board.done += 1;
            } else if status.starts_with('🚧') || status.starts_with('🟡') {
                let words = status.to_lowercase();
                let waits = ["to check", "to verify", "verify"].iter().any(|w| words.contains(w));
                if waits { board.check.push(title) } else { board.doing.push(title) }
            } else if status.starts_with('🔲') {
                board.todo.push(title);
            }
        }
        board
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows_by_their_mark() {
        let roadmap = "| Item | Status | Owner |\n|---|---|---|\n| **One** | 🚧 | kim |\n| Two | 🚧 built, to check | kim |\n\
            | `Three` | 🔲 | — |\n| Four | ✅ | kim |\n| Five | 🧊 | — |\n";
        let changes = "# Log\n## How to use\n## 2026-12-30 — [Graphs](x.md) added\n## v1.0\n";
        let b = Board::parse(roadmap, changes);
        assert_eq!((b.doing, b.check, b.todo, b.done), (vec!["One".into()], vec!["Two".into()], vec!["Three".into()], 1));
        assert_eq!(b.changes, ["2026-12-30 — Graphs added", "v1.0"]);
    }

    #[test]
    fn titles_come_apart() {
        for (title, mark, rest) in [
            ("2026-12-03 — Graphs added", "Dec 3", "Graphs added"),
            ("7b. Tray", "7b", "Tray"),
            ("v1.0 the first", "", "v1.0 the first"),
            ("Tray", "", "Tray"),
            ("2026-13-40 odd", "", "2026-13-40 odd"),
        ] {
            assert_eq!(split(title), (mark.to_owned(), rest));
        }
    }
}
