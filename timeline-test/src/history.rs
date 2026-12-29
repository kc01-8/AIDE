//! Reads a Git repository and arranges it into stacked branch lines.
//!
//! Horizontal positions are in abstract "units"; the camera decides how many pixels a unit is.

use std::collections::HashMap;
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Commit,
    Task,
    Milestone,
}

pub struct Commit {
    pub x: f64,
    pub level: Level,
    pub label: String,
    pub date: String,
}

/// A run of commits along first parents, drawn as one line.
#[derive(Debug)]
pub struct Branch {
    pub lane: usize,
    /// Commit indices, oldest first.
    pub commits: Vec<usize>,
    /// The commit this left from, and the one it was merged into.
    pub fork: Option<usize>,
    pub merge: Option<usize>,
}

pub struct History {
    /// Oldest first, with parents before children, so `x` only grows.
    pub commits: Vec<Commit>,
    pub branches: Vec<Branch>,
    /// The lane of each commit's branch.
    pub lane_of: Vec<usize>,
    pub lanes: usize,
    pub end: f64,
}

pub struct Raw {
    pub id: String,
    pub parents: Vec<String>,
    pub time: i64,
    pub date: String,
    pub tag: Option<String>,
    pub subject: String,
}

fn git(repo: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(["-C", repo])
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn load(repo: &str) -> Result<History, String> {
    let head = git(repo, &["rev-parse", "HEAD"])?.trim().to_owned();
    let log = git(
        repo,
        &[
            "log",
            "--branches",
            "--remotes",
            "--tags",
            "HEAD",
            "--date-order",
            "--reverse",
            "--decorate=full",
            "--date=format-local:%b %d %H:%M",
            "--format=%H%x1f%P%x1f%ct%x1f%cd%x1f%D%x1f%s",
        ],
    )?;
    let raw = log
        .lines()
        .filter_map(|line| {
            let mut f = line.splitn(6, '\x1f');
            Some(Raw {
                id: f.next()?.to_owned(),
                parents: f.next()?.split_whitespace().map(str::to_owned).collect(),
                time: f.next()?.parse().ok()?,
                date: f.next()?.to_owned(),
                tag: f.next()?.split(", ").find_map(|r| {
                    r.strip_prefix("tag: refs/tags/").map(str::to_owned)
                }),
                subject: f.next()?.to_owned(),
            })
        })
        .collect();
    arrange(raw, &head)
}

/// Lays out commits given oldest first. `head` becomes the top line.
pub fn arrange(raw: Vec<Raw>, head: &str) -> Result<History, String> {
    let n = raw.len();
    let index: HashMap<&str, usize> =
        raw.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    let head = *index.get(head).ok_or("HEAD is not in the history")?;
    let parents: Vec<Vec<usize>> = raw
        .iter()
        .map(|c| c.parents.iter().filter_map(|p| index.get(p.as_str()).copied()).collect())
        .collect();

    // Long quiet gaps are compressed, or a holiday would be an empty screen.
    let mut x = 0.0;
    let mut xs = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 {
            let hours = (raw[i].time - raw[i - 1].time).max(0) as f64 / 3600.0;
            x += 1.0 + hours.ln_1p().min(4.0);
        }
        xs.push(x);
    }

    let mut merged_by = vec![None; n];
    for (child, ps) in parents.iter().enumerate() {
        for &p in ps.iter().skip(1) {
            merged_by[p].get_or_insert(child);
        }
    }

    // Seen newest first, an unclaimed commit is always the tip of its line.
    let mut claimed = vec![false; n];
    let mut branches = Vec::new();
    for tip in std::iter::once(head).chain((0..n).rev()) {
        if claimed[tip] {
            continue;
        }
        let mut commits = Vec::new();
        let mut at = Some(tip);
        while let Some(i) = at.filter(|&i| !claimed[i]) {
            claimed[i] = true;
            commits.push(i);
            at = parents[i].first().copied();
        }
        commits.reverse();
        branches.push(Branch { lane: 0, commits, fork: at, merge: merged_by[tip] });
    }

    // Each line takes the first lane that is free for its whole length.
    let span = |b: &Branch| {
        let first = b.fork.unwrap_or(b.commits[0]);
        let last = b.merge.unwrap_or(*b.commits.last().unwrap());
        (xs[first], xs[last])
    };
    branches[1..].sort_by(|a, b| span(a).0.total_cmp(&span(b).0));
    let mut free_from: Vec<f64> = Vec::new();
    for b in &mut branches[1..] {
        let (start, end) = span(b);
        let slot = free_from.iter().position(|&f| f < start).unwrap_or_else(|| {
            free_from.push(0.0);
            free_from.len() - 1
        });
        free_from[slot] = end;
        b.lane = slot + 1;
    }

    let mut lane_of = vec![0; n];
    for b in &branches {
        for &c in &b.commits {
            lane_of[c] = b.lane;
        }
    }
    let commits = raw
        .into_iter()
        .enumerate()
        .map(|(i, c)| Commit {
            x: xs[i],
            level: match (&c.tag, parents[i].len()) {
                (Some(_), _) => Level::Milestone,
                (None, 2..) => Level::Task,
                _ => Level::Commit,
            },
            label: shorten(&c.tag.unwrap_or(c.subject)),
            date: c.date,
        })
        .collect();
    Ok(History { commits, branches, lane_of, lanes: free_from.len() + 1, end: x })
}

fn shorten(s: &str) -> String {
    if s.chars().count() <= 30 {
        return s.to_owned();
    }
    let cut: String = s.chars().take(29).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(id: &str, parents: &[&str]) -> Raw {
        Raw {
            id: id.into(),
            parents: parents.iter().map(|p| p.to_string()).collect(),
            time: 0,
            date: String::new(),
            tag: None,
            subject: id.into(),
        }
    }

    #[test]
    fn merged_branch_forks_and_rejoins() {
        // a - b - d(merge)
        //  \- c -/
        let h = arrange(
            vec![raw("a", &[]), raw("b", &["a"]), raw("c", &["a"]), raw("d", &["b", "c"])],
            "d",
        )
        .unwrap();
        assert_eq!(h.branches[0].commits, [0, 1, 3]);
        assert_eq!(h.branches[1].commits, [2]);
        assert_eq!((h.branches[1].fork, h.branches[1].merge), (Some(0), Some(3)));
        assert_eq!(h.commits[3].level, Level::Task);
        assert_eq!(h.lanes, 2);
    }

    #[test]
    fn overlapping_branches_never_share_a_lane() {
        let h = arrange(
            vec![
                raw("a", &[]),
                raw("b", &["a"]),
                raw("c", &["a"]),
                raw("d", &["b"]),
                raw("e", &["c"]),
                raw("f", &["a"]),
            ],
            "f",
        )
        .unwrap();
        assert_eq!(h.lanes, 3);
        assert_ne!(h.lane_of[1], h.lane_of[2]);
        assert_eq!(h.lane_of[5], 0);
    }

    #[test]
    fn every_commit_is_on_exactly_one_line() {
        let h = arrange(
            vec![raw("a", &[]), raw("x", &[]), raw("b", &["a", "x"]), raw("c", &["x"])],
            "b",
        )
        .unwrap();
        let mut all: Vec<_> = h.branches.iter().flat_map(|b| b.commits.clone()).collect();
        all.sort();
        assert_eq!(all, [0, 1, 2, 3]);
    }
}
