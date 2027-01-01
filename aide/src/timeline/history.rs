//! Reads a Git repository and arranges it into stacked branch lines.
//!
//! Horizontal positions are in abstract "units"; the camera decides how many pixels a unit is.

use crate::project::{self, Project};
use crate::github::{Checked, Checks};
use crate::steps::{Act, Step};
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
    /// Git's name for it. Steps have none.
    pub id: String,
    pub x: f64,
    pub level: Level,
    pub label: String,
    pub date: String,
    pub time: i64,
    /// What a step did, or a claim.
    pub act: Option<Act>,
    /// Its place in `History::people`. Steps have none.
    pub who: Option<usize>,
}

/// Someone who made commits: a person, or a person's agent.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    /// Such as "Sam", or "Sam:Alpha".
    pub name: String,
    /// One of the user's own agents.
    pub agent: Option<usize>,
}

/// A run of commits along first parents, drawn as one line.
#[derive(Debug, Clone)]
pub struct Branch {
    /// Whose work it is. An agent has one line up to Now, and one for all work of it that was accepted.
    pub agent: Option<usize>,
    /// An agent with nothing new since its last work was accepted. It has no line until it begins again.
    pub resting: bool,
    /// Where it leaves the line it came from.
    pub leaves: f64,
    pub lane: usize,
    /// Commit indices, oldest first.
    pub commits: Vec<usize>,
    /// Who made most of it.
    pub who: Option<usize>,
    /// The commit this left from, and the one it was merged into.
    pub fork: Option<usize>,
    pub merge: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct History {
    /// Oldest first, with parents before children, so `x` only grows.
    pub commits: Vec<Commit>,
    pub branches: Vec<Branch>,
    /// In the order of their first commits.
    pub people: Vec<Person>,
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
    author: String,
    /// The agent whose work it accepted, if it says so.
    by: String,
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
pub fn load(project: &Project, agents: [bool; 4]) -> Result<History, String> {
    let repo = project.root();
    // A folder can get Git while its agents work there.
    let begun = project.git || git(repo, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok();
    if !begun {
        // Only what the agents do is known, so their lines begin at the folder itself.
        let made = std::fs::metadata(repo).and_then(|m| m.created()).ok();
        let time = made.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64);
        let date = if time > 0 { crate::usage::when(time, c"%b %d %H:%M") } else { String::new() };
        let start = Raw { id: "start".into(), parents: Vec::new(), time, date, tag: None, author: String::new(), by: String::new(), subject: "Folder created".into() };
        let tips: Vec<_> = (0..4).filter(|&i| agents[i]).map(|i| (i, "start".to_owned())).collect();
        return arrange(vec![start], "start", &tips, project.second);
    }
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
            &format!("--format=%H%x1f%P%x1f%ct%x1f%cd%x1f%D%x1f%an%x1f%(trailers:key={},valueonly,separator=%x20)%x1f%s", project::TRAILER),
        ],
    )?;
    let raw = log
        .lines()
        .filter_map(|line| {
            let mut f = line.splitn(8, '\x1f');
            Some(Raw {
                id: f.next()?.to_owned(),
                parents: f.next()?.split_whitespace().map(str::to_owned).collect(),
                time: f.next()?.parse().ok()?,
                date: f.next()?.to_owned(),
                tag: f.next()?.split(", ").find_map(|r| {
                    r.strip_prefix("tag: refs/tags/").map(str::to_owned)
                }),
                author: f.next()?.to_owned(),
                by: f.next()?.to_owned(),
                subject: f.next()?.to_owned(),
            })
        })
        .collect();
    let mut tips = Vec::new();
    for i in (0..4).filter(|&i| agents[i]) {
        let name = format!("refs/heads/{}", project.branch(i));
        // Without a copy of its own, it is where the project is.
        let tip = if project.git { git(repo, &["rev-parse", "--verify", "--quiet", &name]).ok() } else { None };
        tips.push((i, tip.map_or_else(|| head.clone(), |t| t.trim().to_owned())));
    }
    let mut h = arrange(raw, &head, &tips, project.second)?;
    h.name_agents(git(repo, &["config", "user.name"]).unwrap_or_default().trim(), project.workspace, project.second);
    Ok(h)
}

/// Two spans that only touch do not overlap.
fn overlap(a: (f64, f64), b: (f64, f64)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Lays out commits given oldest first. `head` becomes the top line, and the agents in `tips` get
/// the lines right below it. Each of these runs on to Now.
pub fn arrange(mut raw: Vec<Raw>, head: &str, tips: &[(usize, String)], second: bool) -> Result<History, String> {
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
            author: String::new(),
            by: String::new(),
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
        let merge = merged_by[tip];
        let agent = match tip.checked_sub(real + 1) {
            Some(k) => Some(tips[k].0),
            None => merge.and_then(|m| project::accepted(&raw[m].subject, &raw[m].by, second)),
        };
        let leaves = xs[at.unwrap_or(commits[0])];
        branches.push(Branch { agent, resting: false, leaves, lane: 0, commits, who: None, fork: at, merge });
    }

    // Each line takes the first lane that is free for its whole length.
    let span = |b: &Branch| {
        let first = b.fork.unwrap_or(b.commits[0]);
        let last = b.merge.unwrap_or(*b.commits.last().unwrap());
        (xs[first], xs[last])
    };
    // The agents' lines come first, in order. Older ones may use the room before they begin.
    let ours = tips.len() + 1;
    let mut taken: Vec<_> = branches[1..ours].iter().map(|b| vec![(span(b).0, f64::INFINITY)]).collect();
    for (k, b) in branches[1..ours].iter_mut().enumerate() {
        b.lane = k + 1;
    }
    // Work that was accepted stays on its agent's lane.
    for b in &mut branches[ours..] {
        let all = span(b);
        let lane = tips.iter().position(|(i, _)| b.agent == Some(*i));
        if let Some(k) = lane.filter(|&k| !taken[k].iter().any(|&t| overlap(t, all))) {
            taken[k].push(all);
            b.lane = k + 1;
        }
    }
    branches[ours..].sort_by(|a, b| span(a).0.total_cmp(&span(b).0));
    let mut free_from: Vec<f64> = vec![-1.0; tips.len()];
    for b in branches[ours..].iter_mut().filter(|b| b.lane == 0) {
        let (start, end) = span(b);
        let slot = free_from
            .iter()
            .enumerate()
            .position(|(k, &f)| f < start && taken.get(k).is_none_or(|t| t.iter().all(|t| end < t.0 || start > t.1)))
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
    let mut people: Vec<Person> = Vec::new();
    let mut who = vec![None; n];
    for (c, who) in raw.iter().zip(&mut who).filter(|(c, _)| !c.author.is_empty()) {
        *who = Some(people.iter().position(|p| p.name == c.author).unwrap_or_else(|| {
            people.push(Person { name: c.author.clone(), agent: None });
            people.len() - 1
        }));
    }
    for b in &mut branches {
        let made: Vec<usize> = b.commits.iter().filter_map(|&c| who[c]).collect();
        b.who = made.iter().copied().max_by_key(|p| made.iter().filter(|q| *q == p).count());
    }
    let act = |c: &Raw| c.subject.starts_with(crate::claim::MESSAGE).then_some(Act::Claim);
    let commits = raw
        .into_iter()
        .enumerate()
        .map(|(i, c)| Commit {
            id: c.id.clone(),
            x: xs[i],
            act: act(&c),
            level: match (&c.tag, parents[i].len()) {
                _ if i >= real => Level::Now,
                (Some(_), _) => Level::Milestone,
                (None, 2..) => Level::Task,
                _ => Level::Commit,
            },
            label: shorten(&c.tag.unwrap_or(c.subject)),
            date: c.date,
            time: c.time,
            who: who[i],
        })
        .collect();
    Ok(History { commits, branches, people, lane_of, lanes: free_from.len() + 1, end: x })
}

impl History {
    /// Finds which people are agents of `own`, the user's name in Git.
    fn name_agents(&mut self, own: &str, place: usize, second: bool) {
        for p in &mut self.people {
            let agent = p.name.strip_prefix(own).filter(|_| !own.is_empty()).and_then(|rest| rest.strip_prefix(':'));
            p.agent = agent.and_then(|name| {
                let is = |n: &str| n.eq_ignore_ascii_case(name);
                let named = (0..4).find(|&i| is(crate::agent::name_in(place, i)));
                // By their first names those of the first workspace are meant.
                named.or_else(|| (0..4).find(|&i| !second && is(project::AGENTS[i])))
            });
            if let Some(i) = p.agent {
                p.name = format!("{own}:{}", crate::agent::name_in(place, i));
            }
        }
        for c in self.commits.iter_mut().filter(|_| !second) {
            if let Some(new) = (0..4).find_map(|i| project::retitled(&c.label, i, crate::agent::name_in(place, i))) {
                c.label = new;
            }
        }
    }

    /// Whose name stands at a branch, and the agent whose colour it has. Work that was accepted before
    /// agents had names in Git is known by its merge.
    pub fn maker(&self, b: &Branch) -> Option<(String, Option<usize>)> {
        let person = &self.people[b.who?];
        match b.agent.filter(|_| b.merge.is_some() && !person.name.contains(':')) {
            Some(i) => Some((format!("{}:{}", person.name, crate::agent::name(i)), Some(i))),
            None => Some((person.name.clone(), person.agent.or(b.agent))),
        }
    }

    /// Adds what the agents did between commits, in the order it happened, and moves everything after
    /// it on. `loose` are those with changes in files that are not in a commit yet.
    pub fn with_steps(&self, steps: &[Vec<Step>; 4], loose: [bool; 4]) -> Self {
        let real = self.commits.iter().take_while(|c| c.level != Level::Now).count();
        let mut old = self.clone();
        for b in old.branches.iter_mut().filter(|b| b.merge.is_none() && b.fork.is_some() && self.commits[b.commits[0]].level == Level::Now) {
            // What it did before the last commit counts too, if that is not on an earlier line of its own.
            let merges = self.branches.iter().filter(|o| o.agent == b.agent).filter_map(|o| o.merge);
            let since = merges.map(|m| self.commits[m].time).max().unwrap_or(i64::MIN);
            let first = b.agent.and_then(|i| steps[i].iter().find(|s| s.time > since)).map(|s| s.time);
            if let Some(first) = first.filter(|&t| b.fork.is_some_and(|f| t <= self.commits[f].time)) {
                b.fork = (0..real).rev().find(|&c| self.lane_of[c] == 0 && self.commits[c].time < first);
            }
        }
        old.insert(steps, loose, real)
    }

    /// Colours the commits that GitHub's checks passed or failed on.
    pub fn check(&mut self, checked: &[Checked]) {
        for c in self.commits.iter_mut().filter(|c| c.act.is_none() && c.level != Level::Now && !c.id.is_empty()) {
            c.act = checked.iter().find(|k| k.id == c.id).and_then(|k| match k.checks {
                Checks::Passed => Some(Act::Passed),
                Checks::Failed => Some(Act::Failed),
                _ => None,
            });
        }
    }

    fn insert(&self, steps: &[Vec<Step>; 4], loose: [bool; 4], real: usize) -> Self {
        // Each step with its line, and the commit it comes before.
        let mut new: Vec<(usize, usize, &Step)> = Vec::new();
        for (line, b) in self.branches.iter().enumerate() {
            let Some(agent) = b.agent else { continue };
            let first = b.fork.map_or(0, |f| f + 1);
            let since = b.fork.map_or(i64::MIN, |f| self.commits[f].time);
            let (last, until) = b.merge.map_or((real, i64::MAX), |m| (m, self.commits[m].time));
            for step in steps[agent].iter().filter(|s| s.time > since && s.time <= until) {
                let later = self.commits[first..last].iter().rev().take_while(|c| c.time > step.time).count();
                new.push((last - later, line, step));
            }
        }
        new.sort_by_key(|(before, _, s)| (*before, s.time));

        let mut h = Self { commits: Vec::with_capacity(self.commits.len() + new.len()), lane_of: Vec::new(), ..self.clone() };
        let mut now_at = Vec::with_capacity(self.commits.len());
        let mut own = vec![Vec::new(); self.branches.len()];
        let mut moved = 0.0;
        let mut new = new.into_iter().peekable();
        for (i, c) in self.commits.iter().enumerate() {
            while let Some((_, line, step)) = new.next_if(|n| n.0 <= i) {
                let task = step.act == Act::Task;
                let by = if task { 1.0 } else { 0.5 };
                moved += by;
                own[line].push(h.commits.len());
                h.lane_of.push(self.branches[line].lane);
                h.commits.push(Commit {
                    id: String::new(),
                    x: h.commits.last().map_or(0.0, |c| c.x) + by,
                    level: if task { Level::Task } else { Level::Step },
                    label: shorten(&step.words),
                    date: crate::usage::when(step.time, c"%b %d %H:%M"),
                    time: step.time,
                    act: Some(step.act),
                    who: None,
                });
            }
            now_at.push(h.commits.len());
            h.lane_of.push(self.lane_of[i]);
            h.commits.push(Commit { x: c.x + moved, ..c.clone() });
        }
        h.end = self.end + moved;
        for (b, own) in h.branches.iter_mut().zip(own) {
            b.commits.iter_mut().chain(&mut b.fork).chain(&mut b.merge).for_each(|c| *c = now_at[*c]);
            b.commits.extend(own);
            b.commits.sort_unstable();
            let first = &h.commits[b.commits[0]];
            b.resting = b.agent.is_some_and(|i| !loose[i]) && first.level == Level::Now;
            b.leaves = h.commits[b.fork.unwrap_or(b.commits[0])].x;
            // It leaves when the work begins, not where the last work ended.
            if first.act.is_some() && b.fork.is_some_and(|f| h.lane_of[f] == 0) {
                b.leaves = b.leaves.max(first.x - 1.0);
            }
        }
        h
    }
}

pub fn shorten(s: &str) -> String {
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
            author: String::new(),
            by: String::new(),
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
            false,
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
            false,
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
            false,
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
        let h = arrange(raws, "b", &[(0, "c".into()), (1, "b".into())], false).unwrap();
        let line = |agent| h.branches.iter().find(|b| b.agent == Some(agent)).unwrap();
        assert_eq!((line(0).lane, line(0).fork, line(0).commits[0]), (1, Some(2), 3));
        assert_eq!((line(1).lane, line(1).fork, line(1).commits.len()), (2, Some(2), 1));
        assert!(h.commits[4..].iter().all(|c| c.level == Level::Now && c.x == h.end));
        // The old branch ended before Alpha began, so it may use the same line.
        assert_eq!(h.lane_of[1], 1);
    }

    #[test]
    fn steps_go_between_commits_and_before_now() {
        let mut raws = vec![raw("a", &[]), raw("b", &["a"]), raw("c", &["b"])];
        raws.iter_mut().zip([10, 20, 30]).for_each(|(r, t)| r.time = t);
        // Alpha committed c at 30. Bravo has nothing yet and left from b at 20.
        let h = arrange(raws, "b", &[(0, "c".into()), (1, "b".into())], false).unwrap();
        let step = |time, task| Step { time, words: format!("at {time}"), act: if task { Act::Task } else { Act::Tool } };
        let mut steps: [Vec<Step>; 4] = Default::default();
        steps[0] = vec![step(25, true), step(40, false)];
        steps[1] = vec![step(35, true), step(50, false)];
        // Charlie is not on the timeline.
        steps[2] = vec![step(60, true)];
        let with = h.with_steps(&steps, [false; 4]);
        let line = |agent| {
            let b = with.branches.iter().find(|b| b.agent == Some(agent)).unwrap();
            assert!(b.commits.iter().all(|&c| with.lane_of[c] == b.lane));
            b.commits.iter().map(|&c| with.commits[c].label.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(line(0), ["at 25", "c", "at 40", ""]);
        assert_eq!(line(1), ["at 35", "at 50", ""]);
        assert!(with.commits.windows(2).all(|w| w[0].x <= w[1].x));
        assert!(with.end > h.end && with.commits.last().unwrap().x == with.end);
        assert_eq!(h.with_steps(&Default::default(), [false; 4]).commits.len(), h.commits.len());
    }

    #[test]
    fn accepted_work_rejoins_and_new_work_breaks_off() {
        // a - m(accepts c) - e(yours), alpha: a - c, then back at m.
        let mut raws = vec![raw("a", &[]), raw("c", &["a"]), raw("m", &["a", "c"]), raw("e", &["m"])];
        raws.iter_mut().zip([10, 20, 30, 40]).for_each(|(r, t)| r.time = t);
        raws[2].subject = "Accept Alpha: prices".into();
        let h = arrange(raws, "e", &[(0, "m".into()), (1, "e".into())], false).unwrap();
        let step = |time, act| Step { time, words: format!("at {time}"), act };
        let mut steps: [Vec<Step>; 4] = Default::default();
        steps[0] = vec![step(15, Act::Task), step(18, Act::Failed), step(30, Act::Passed)];
        let lines = |h: &History| -> Vec<Branch> { h.branches.iter().filter(|b| b.agent == Some(0)).cloned().collect() };
        let names = |h: &History, b: &Branch| b.commits.iter().map(|&c| h.commits[c].label.clone()).collect::<Vec<_>>();

        let with = h.with_steps(&steps, [false; 4]);
        let [now, before] = &lines(&with)[..] else { panic!() };
        assert!(now.resting && with.branches.iter().any(|b| b.agent == Some(1) && b.resting));
        assert_eq!(names(&with, before), ["at 15", "at 18", "c", "at 30"]);
        assert_eq!((before.lane, before.resting), (now.lane, false));
        assert_eq!(with.commits[before.merge.unwrap()].label, "Accept Alpha: prices");
        assert!(with.commits.windows(2).all(|w| w[0].x <= w[1].x));

        // It begins again after your commit, and that is where its line leaves.
        steps[0].push(step(50, Act::Task));
        let with = h.with_steps(&steps, [false; 4]);
        let now = &lines(&with)[0];
        assert!(!now.resting);
        assert_eq!(names(&with, now), ["at 50", ""]);
        let yours = with.commits.iter().find(|c| c.label == "e").unwrap().x;
        assert!(now.leaves >= yours && now.leaves < with.commits[now.commits[0]].x);

        // Files changed by hand are work too.
        assert!(!h.with_steps(&Default::default(), [true, false, false, false]).branches.iter().any(|b| b.agent == Some(0) && b.resting));
    }

    #[test]
    fn every_branch_has_a_maker() {
        let by = |id: &str, parents: &[&str], author: &str| Raw { author: author.into(), ..raw(id, parents) };
        let all = vec![by("a", &[], "Kim"), by("b", &["a"], "Sam"), by("c", &["b"], "Sam"), by("d", &["a"], "Kim:Alpha"), by("e", &["a", "c"], "Kim"), by("f", &["e", "d"], "Kim")];
        let mut h = arrange(all, "f", &[], false).unwrap();
        h.name_agents("Kim", 0, false);
        assert_eq!(h.people.iter().map(|p| (p.name.as_str(), p.agent)).collect::<Vec<_>>(), [("Kim", None), ("Sam", None), ("Kim:Alpha", Some(0))]);
        let mut makers: Vec<_> = h.branches[1..].iter().filter_map(|b| h.maker(b)).collect();
        makers.sort();
        assert_eq!(makers, [("Kim:Alpha".to_owned(), Some(0)), ("Sam".to_owned(), None)]);
        // Somebody else's Alpha is not the user's.
        h.name_agents("Sam", 0, false);
        assert!(h.people.iter().all(|p| p.agent.is_none()));
    }

    #[test]
    fn work_before_the_last_commit_shows() {
        let at = |id: &str, parents: &[&str], time| Raw { time, ..raw(id, parents) };
        let h = arrange(vec![at("a", &[], 10), at("b", &["a"], 20), at("c", &["b"], 30)], "c", &[(0, "c".into())], false).unwrap();
        let step = |time| Step { time, words: "Bash".into(), act: Act::Tool };
        let mut steps: [Vec<Step>; 4] = Default::default();
        steps[0] = vec![step(15), step(25), step(35)];
        let h = h.with_steps(&steps, [false; 4]);
        let own = h.branches.iter().find(|b| b.agent == Some(0)).unwrap();
        assert_eq!(own.commits.iter().filter(|&&c| h.commits[c].act.is_some()).count(), 3);
        assert_eq!(h.commits[own.fork.unwrap()].time, 10);
        let times: Vec<_> = h.commits.iter().filter(|c| c.level != Level::Now).map(|c| c.time).collect();
        assert_eq!(times, [10, 15, 20, 25, 30, 35]);
        // Before the first commit there is nothing to leave from.
        steps[0].insert(0, step(5));
        let h = arrange(vec![at("a", &[], 10)], "a", &[(0, "a".into())], false).unwrap().with_steps(&steps, [false; 4]);
        assert_eq!(h.commits[0].time, 5);
    }
}
