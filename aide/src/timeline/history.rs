//! Reads a Git repository and arranges it into stacked branch lines.
//!
//! Horizontal positions are in abstract "units"; the camera decides how many pixels a unit is.

use crate::steps::Step;
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// Something an agent did since its last commit.
    Step,
    Commit,
    Task,
    Milestone,
    /// Not a commit: where the project or an agent stands right now.
    Now,
}

#[derive(Debug, Clone)]
pub struct Commit {
    pub x: f64,
    pub level: Level,
    pub label: String,
    pub date: String,
    pub time: i64,
}

/// A run of commits along first parents, drawn as one line.
#[derive(Debug, Clone)]
pub struct Branch {
    pub agent: Option<usize>,
    pub lane: usize,
    /// Commit indices, oldest first.
    pub commits: Vec<usize>,
    /// The commit this left from, and the one it was merged into.
    pub fork: Option<usize>,
    pub merge: Option<usize>,
}

#[derive(Debug, Clone)]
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

fn git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// More than anyone scrolls through, and a limit on what a huge project costs.
const MOST: &str = "--max-count=20000";

/// `agents` have a branch to show, even before their first commit.
pub fn load(repo: &Path, agents: [bool; 4]) -> Result<History, String> {
    let head = git(repo, &["rev-parse", "HEAD"])?.trim().to_owned();
    let log = git(
        repo,
        &[
            "log",
            MOST,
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
    let mut tips = Vec::new();
    for i in (0..4).filter(|&i| agents[i]) {
        let name = format!("refs/heads/{}", crate::project::branch(i));
        let tip = git(repo, &["rev-parse", "--verify", "--quiet", &name]);
        tips.push((i, tip.map_or_else(|_| head.clone(), |t| t.trim().to_owned())));
    }
    arrange(raw, &head, &tips)
}

/// Lays out commits given oldest first. `head` becomes the top line, and the agents in `tips` get
/// the lines right below it. Each of these runs on to Now.
pub fn arrange(mut raw: Vec<Raw>, head: &str, tips: &[(usize, String)]) -> Result<History, String> {
    let real = raw.len();
    let time = raw.last().map_or(0, |c| c.time);
    let known: std::collections::HashSet<&str> = raw.iter().map(|c| c.id.as_str()).collect();
    if !known.contains(head) {
        return Err("HEAD is not in the history".into());
    }
    let tips: Vec<_> = tips.iter().filter(|(_, tip)| known.contains(tip.as_str())).collect();
    let now = std::iter::once(head).chain(tips.iter().map(|(_, tip)| tip.as_str()));
    let now: Vec<Raw> = now
        .enumerate()
        .map(|(i, tip)| Raw {
            id: format!("now {i}"),
            parents: vec![tip.to_owned()],
            time,
            date: String::new(),
            tag: None,
            subject: String::new(),
        })
        .collect();
    raw.extend(now);
    let n = raw.len();
    let index: HashMap<&str, usize> =
        raw.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    let parents: Vec<Vec<usize>> = raw
        .iter()
        .map(|c| c.parents.iter().filter_map(|p| index.get(p.as_str()).copied()).collect())
        .collect();

    // Long quiet gaps are compressed, or a holiday would be an empty screen.
    let mut x = 0.0;
    let mut xs = Vec::with_capacity(n);
    for i in 0..n {
        if i == real {
            x += 2.0;
        } else if i > 0 && i < real {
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
    for tip in (real..n).chain((0..real).rev()) {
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
        let agent = tip.checked_sub(real + 1).map(|k| tips[k].0);
        branches.push(Branch { agent, lane: 0, commits, fork: at, merge: merged_by[tip] });
    }

    // Each line takes the first lane that is free for its whole length.
    let span = |b: &Branch| {
        let first = b.fork.unwrap_or(b.commits[0]);
        let last = b.merge.unwrap_or(*b.commits.last().unwrap());
        (xs[first], xs[last])
    };
    // The agents' lines come first, in order. Older ones may use the room before they begin.
    let ours = tips.len() + 1;
    let begins: Vec<f64> = branches[1..ours].iter().map(|b| span(b).0).collect();
    for (k, b) in branches[1..ours].iter_mut().enumerate() {
        b.lane = k + 1;
    }
    branches[ours..].sort_by(|a, b| span(a).0.total_cmp(&span(b).0));
    let mut free_from: Vec<f64> = vec![-1.0; tips.len()];
    for b in &mut branches[ours..] {
        let (start, end) = span(b);
        let slot = free_from
            .iter()
            .enumerate()
            .position(|(k, &f)| f < start && begins.get(k).is_none_or(|&b| end < b))
            .unwrap_or_else(|| {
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
                _ if i >= real => Level::Now,
                (Some(_), _) => Level::Milestone,
                (None, 2..) => Level::Task,
                _ => Level::Commit,
            },
            label: shorten(&c.tag.unwrap_or(c.subject)),
            date: c.date,
            time: c.time,
        })
        .collect();
    Ok(History { commits, branches, lane_of, lanes: free_from.len() + 1, end: x })
}

impl History {
    /// Adds what the agents did since their last commits, between those and Now, in the order it
    /// happened. Now moves on with every step.
    pub fn with_steps(&self, steps: &[Vec<Step>; 4]) -> Self {
        let real = self.commits.iter().take_while(|c| c.level != Level::Now).count();
        let mut new: Vec<(usize, &Step)> = Vec::new();
        for b in &self.branches {
            let Some(agent) = b.agent else { continue };
            let last = b.commits.iter().rev().copied().find(|&c| c < real).or(b.fork);
            let since = last.map_or(0, |c| self.commits[c].time);
            new.extend(steps[agent].iter().filter(|s| s.time > since).map(|s| (agent, s)));
        }
        if new.is_empty() {
            return self.clone();
        }
        new.sort_by_key(|(_, s)| s.time);

        let mut h = self.clone();
        let now = h.commits.split_off(real);
        let now_lanes = h.lane_of.split_off(real);
        let mut x = h.commits.last().map_or(0.0, |c| c.x) + 1.0;
        for b in &mut h.branches {
            b.commits.iter_mut().filter(|c| **c >= real).for_each(|c| *c += new.len());
        }
        for (agent, step) in new {
            x += if step.task { 1.0 } else { 0.5 };
            let index = h.commits.len();
            let branch = h.branches.iter_mut().find(|b| b.agent == Some(agent)).expect("found above");
            // Before Now, which is always the last.
            branch.commits.insert(branch.commits.len() - 1, index);
            h.lane_of.push(branch.lane);
            h.commits.push(Commit {
                x,
                level: if step.task { Level::Task } else { Level::Step },
                label: shorten(&step.words),
                date: crate::usage::when(step.time, c"%b %d %H:%M"),
                time: step.time,
            });
        }
        h.end = x + 1.0;
        h.commits.extend(now.into_iter().map(|c| Commit { x: h.end, ..c }));
        h.lane_of.extend(now_lanes);
        h
    }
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
            &[],
        )
        .unwrap();
        assert_eq!(h.branches[0].commits, [0, 1, 3, 4]);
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
            &[],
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
            &[],
        )
        .unwrap();
        let mut all: Vec<_> = h.branches.iter().flat_map(|b| b.commits.clone()).collect();
        all.sort();
        assert_eq!(all, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn agents_sit_below_the_project_and_reach_now() {
        // main: a - b, alpha: a - c, bravo has nothing yet.
        let raws = vec![raw("a", &[]), raw("old", &["a"]), raw("b", &["a"]), raw("c", &["b"])];
        let h = arrange(raws, "b", &[(0, "c".into()), (1, "b".into())]).unwrap();
        let line = |agent| h.branches.iter().find(|b| b.agent == Some(agent)).unwrap();
        assert_eq!((line(0).lane, line(0).fork, line(0).commits[0]), (1, Some(2), 3));
        assert_eq!((line(1).lane, line(1).fork, line(1).commits.len()), (2, Some(2), 1));
        assert!(h.commits[4..].iter().all(|c| c.level == Level::Now && c.x == h.end));
        // The old branch ended before Alpha began, so it may use the same line.
        assert_eq!(h.lane_of[1], 1);
    }

    #[test]
    fn steps_go_between_the_last_commit_and_now() {
        let mut raws = vec![raw("a", &[]), raw("b", &["a"]), raw("c", &["b"])];
        raws.iter_mut().zip([10, 20, 30]).for_each(|(r, t)| r.time = t);
        // Alpha committed c at 30. Bravo has nothing yet and left from b at 20.
        let h = arrange(raws, "b", &[(0, "c".into()), (1, "b".into())]).unwrap();
        let step = |time, task| Step { time, words: format!("at {time}"), task };
        let mut steps: [Vec<Step>; 4] = Default::default();
        steps[0] = vec![step(25, true), step(40, false)];
        steps[1] = vec![step(35, true), step(50, false)];
        // Charlie is not on the timeline.
        steps[2] = vec![step(60, true)];
        let with = h.with_steps(&steps);
        let line = |agent| {
            let b = with.branches.iter().find(|b| b.agent == Some(agent)).unwrap();
            assert!(b.commits.iter().all(|&c| with.lane_of[c] == b.lane));
            b.commits.iter().map(|&c| with.commits[c].label.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(line(0), ["c", "at 40", ""], "what came before its commit is in the commit");
        assert_eq!(line(1), ["at 35", "at 50", ""]);
        assert!(with.commits.windows(2).all(|w| w[0].x <= w[1].x));
        assert!(with.end > h.end && with.commits.last().unwrap().x == with.end);
        assert_eq!(h.with_steps(&Default::default()).commits.len(), h.commits.len());
    }
}
