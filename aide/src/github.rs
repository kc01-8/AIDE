//! Pull requests from agents' work, and what GitHub's checks say, through GitHub's own program `gh`.
//! Nothing is asked for projects that are not on GitHub, or when `gh` is not there.

use crate::claim::{self, Server};
use crate::project::Project;
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static ON: AtomicBool = AtomicBool::new(true);

/// Whether to look at GitHub at all.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Checks {
    /// There are none, or they were cancelled.
    #[default]
    None,
    Running,
    Passed,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub name: String,
    /// How to see what went wrong.
    pub show: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    pub number: u64,
    pub url: String,
    pub merged: bool,
    pub closed: bool,
    /// Its last commit.
    pub head: String,
    pub checks: Checks,
    pub failed: Vec<Failure>,
}

impl Pull {
    pub fn words(&self) -> String {
        let how = match self.checks {
            _ if self.merged => " merged",
            _ if self.closed => " closed",
            Checks::None => "",
            Checks::Running => " checks running",
            Checks::Passed => " checks passed",
            Checks::Failed => " checks failed",
        };
        format!("#{}{how}", self.number)
    }

    pub fn open(&self) -> bool {
        !self.merged && !self.closed
    }
}

/// A commit on the project's own branch, and how its checks went.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub id: String,
    pub checks: Checks,
    pub failed: Vec<Failure>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct News {
    pub pulls: [Option<Pull>; 4],
    /// Newest first.
    pub commits: Vec<Checked>,
}

/// Where the project is on GitHub: the server's name, the branch there, and "owner/name".
struct Place {
    server: Server,
    repo: String,
}

fn repo(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, rest)| rest);
    let rest = rest.strip_prefix("github.com").or(rest.strip_prefix("www.github.com"))?;
    let name = rest.strip_prefix([':', '/'])?.trim_end_matches('/').trim_end_matches(".git");
    let fine = |c: char| c.is_ascii_alphanumeric() || "-_./".contains(c);
    (name.split('/').count() == 2 && name.chars().all(fine) && !name.starts_with(['-', '/'])).then(|| name.to_owned())
}

impl Place {
    fn of(project: &Project) -> Option<Self> {
        if !project.git {
            return None;
        }
        let server = Server::of(project)?;
        // As the user wrote it, before Git puts anything else in its place.
        let url = project.git(&["config", &format!("remote.{}.url", server.name)]).ok()?;
        Some(Self { repo: repo(&url)?, server })
    }

    /// Asks `gh` something, which answers with JSON or an address.
    fn ask(&self, project: &Project, args: &[&str]) -> Result<String, String> {
        let mut command = terminal::path::command("gh");
        command.current_dir(project.root()).args(args).args(["-R", &self.repo]).stdin(Stdio::null());
        command.envs([("GH_PROMPT_DISABLED", "1"), ("GH_NO_UPDATE_NOTIFIER", "1"), ("NO_COLOR", "1")]);
        let out = command.output().map_err(|_| "GitHub's program gh is needed for this. Install it, then run: gh auth login")?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        Err(why.lines().find(|l| !l.trim().is_empty()).unwrap_or("gh failed").chars().take(200).collect())
    }

    fn json(&self, project: &Project, args: &[&str]) -> Result<Vec<Value>, String> {
        serde_json::from_str(&self.ask(project, args)?).map_err(|_| "gh gave no answer that can be read".into())
    }
}

/// Sums up single checks: what each says, or None while it runs.
fn sum<'a>(all: impl Iterator<Item = Option<&'a str>>) -> Checks {
    let mut sum = Checks::None;
    for one in all {
        let one = match one.map(str::to_uppercase).as_deref() {
            None => Checks::Running,
            Some("SUCCESS") => Checks::Passed,
            Some("FAILURE" | "ERROR" | "TIMED_OUT" | "STARTUP_FAILURE" | "ACTION_REQUIRED") => Checks::Failed,
            _ => continue,
        };
        sum = match (sum, one) {
            (Checks::Failed, _) | (_, Checks::Failed) => Checks::Failed,
            (Checks::Running, _) | (_, Checks::Running) => Checks::Running,
            _ => Checks::Passed,
        };
    }
    sum
}

fn text<'a>(of: &'a Value, what: &str) -> &'a str {
    of[what].as_str().unwrap_or_default()
}

/// What one check of a pull request says. There are two kinds.
fn said(check: &Value) -> Option<&str> {
    match text(check, "state") {
        "" if text(check, "status") == "COMPLETED" => Some(text(check, "conclusion")),
        "" | "PENDING" | "EXPECTED" => None,
        state => Some(state),
    }
}

fn read_pull(v: &Value, repo: &str) -> Option<Pull> {
    let checks = v["statusCheckRollup"].as_array().map(Vec::as_slice).unwrap_or_default();
    let failed = checks.iter().filter(|c| sum(std::iter::once(said(c))) == Checks::Failed);
    let failed = failed.map(|c| {
        let name = [text(c, "name"), text(c, "context")].into_iter().find(|n| !n.is_empty()).unwrap_or("a check");
        let url = [text(c, "detailsUrl"), text(c, "targetUrl")].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        let job = url.rsplit_once("/job/").map(|(_, job)| job).filter(|j| !j.is_empty() && j.chars().all(|c| c.is_ascii_digit()));
        let show = job.map_or(url.to_owned(), |job| format!("gh run view -R {repo} --job {job} --log-failed"));
        Failure { name: name.to_owned(), show }
    });
    Some(Pull {
        number: v["number"].as_u64()?,
        url: Some(text(v, "url")).filter(|u| u.starts_with("https://"))?.to_owned(),
        merged: text(v, "state") == "MERGED",
        closed: text(v, "state") == "CLOSED",
        head: text(v, "headRefOid").to_owned(),
        checks: sum(checks.iter().map(said)),
        failed: failed.collect(),
    })
}

/// Runs of GitHub's workflows, newest first, by commit.
fn read_runs(runs: &[Value], repo: &str) -> Vec<Checked> {
    let mut all: Vec<(String, Vec<&Value>)> = Vec::new();
    for run in runs {
        let id = text(run, "headSha");
        let at = all.iter().position(|(other, _)| other == id).unwrap_or_else(|| {
            all.push((id.to_owned(), Vec::new()));
            all.len() - 1
        });
        // Only the last of each kind counts.
        if !all[at].1.iter().any(|r| r["name"] == run["name"]) {
            all[at].1.push(run);
        }
    }
    let said = |run: &Value| (text(run, "status") == "completed").then(|| text(run, "conclusion").to_owned());
    let one = |(id, runs): (String, Vec<&Value>)| {
        let answers: Vec<_> = runs.iter().map(|r| said(r)).collect();
        let failed = runs.iter().zip(&answers).filter(|(_, a)| sum(std::iter::once(a.as_deref())) == Checks::Failed);
        let failed = failed.map(|(r, _)| Failure {
            name: text(r, "name").to_owned(),
            show: format!("gh run view {} -R {repo} --log-failed", r["databaseId"].as_u64().unwrap_or_default()),
        });
        Checked { id, checks: sum(answers.iter().map(Option::as_deref)), failed: failed.collect() }
    };
    all.into_iter().map(one).collect()
}

fn key(project: &Project, i: usize) -> String {
    format!("branch.{}.aidePull", project.branch(i))
}

/// The branch on GitHub that has the agent's pull request.
fn branch_of(project: &Project, i: usize) -> Option<String> {
    project.git(&["config", &key(project, i)]).ok().filter(|b| !b.is_empty())
}

/// The agent's work is in the project or thrown away, so its next one gets another pull request.
pub fn forget(project: &Project, i: usize) {
    let _ = project.git(&["config", "--unset-all", &key(project, i)]);
}

fn look_at(project: &Project, place: &Place, i: usize) -> Result<Option<Pull>, String> {
    let Some(branch) = branch_of(project, i) else { return Ok(None) };
    let what = "number,url,state,headRefOid,statusCheckRollup";
    let found = place.json(project, &["pr", "list", "--head", &branch, "--state", "all", "--limit", "1", "--json", what])?;
    Ok(found.first().and_then(|v| read_pull(v, &place.repo)))
}

/// Keeps `tell` up to date for as long as it is heard. Asks GitHub only while something is open there, or
/// when the project's branch there is another one than last time.
pub fn follow(project: &Project, asked: &std::sync::mpsc::Receiver<()>, tell: impl Fn(News) -> bool) {
    // How often the newest commit was looked up. Its checks begin a little after the push.
    const ENOUGH: u32 = 5;
    let (mut last, mut head, mut looks) = (News::default(), String::new(), 0);
    loop {
        let mut wait = 60;
        let place = Some(()).filter(|()| ON.load(Ordering::Relaxed) && terminal::path::find("gh").is_some()).and_then(|()| Place::of(project));
        if let Some(place) = place {
            let mut news = last.clone();
            let now = project.git(&["rev-parse", "--verify", "--quiet", &place.server.tracking()]).unwrap_or_default();
            if now != head {
                (head, looks) = (now, 0);
            }
            let runs = |c: &[Checked]| c.iter().any(|c| c.checks == Checks::Running);
            let mut done = Ok(());
            if !head.is_empty() && (looks < ENOUGH || runs(&last.commits)) {
                let what = "databaseId,headSha,status,conclusion,name";
                done = place.json(project, &["run", "list", "--branch", &place.server.branch, "--limit", "60", "--json", what]).map(|all| {
                    news.commits = read_runs(&all, &place.repo);
                    let known = news.commits.iter().any(|c| c.id == head && c.checks != Checks::Running);
                    looks = if known { ENOUGH } else { looks + 1 };
                });
            }
            for i in 0..4 {
                match look_at(project, &place, i) {
                    Ok(pull) => news.pulls[i] = pull,
                    Err(why) => done = Err(why),
                }
            }
            let running = looks < ENOUGH && !head.is_empty() || runs(&news.commits) || news.pulls.iter().flatten().any(|p| p.open() && p.checks == Checks::Running);
            wait = if done.is_err() { 600 } else if running { 20 } else { 60 };
            if news != last && !tell(news.clone()) {
                return;
            }
            last = news;
        } else if last != News::default() {
            (last, head) = (News::default(), String::new());
            if !tell(News::default()) {
                return;
            }
        }
        if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = asked.recv_timeout(Duration::from_secs(wait)) {
            return;
        }
        while asked.try_recv().is_ok() {}
    }
}

/// "Fix the menu!" is "fix-the-menu".
fn short(about: &str) -> String {
    let mut name = String::new();
    for c in about.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
        if name.len() >= 40 {
            break;
        }
    }
    let name = name.trim_end_matches('-');
    if name.is_empty() { "work".into() } else { name.into() }
}

/// Puts the agent's work on GitHub and opens a pull request, or adds what is new to the one it has.
pub fn pull(project: &Project, i: usize, about: &str) -> Result<String, String> {
    let place = Place::of(project).ok_or("This project is not on GitHub")?;
    let Server { name: server, branch: base } = &place.server;
    // Before anything leaves this computer.
    place.ask(project, &["pr", "list", "--limit", "1", "--json", "number"]).map(drop)?;
    let own = format!("{}..HEAD", place.server.tracking());
    let ahead = project.git(&["rev-list", "--count", &own]).map_err(|_| format!("Push your branch {base} first"))?;
    if ahead != "0" {
        return Err(format!("Push your own branch first. It has {ahead} commits that are not on GitHub, and they would be in the pull request"));
    }
    project.save_loose(i, about)?;
    let from = project.branch(i);
    let helper = ["-c", "credential.https://github.com.helper=!gh auth git-credential"];
    let push = |args: &[&str]| claim::net_for(project, &[&helper[..], &["push", "-q"], args].concat(), Duration::from_secs(180));
    let known = look_at(project, &place, i)?;
    if let Some(pull) = known.as_ref().filter(|p| p.merged && has_all(project, i, p)) {
        return Ok(format!("Pull request #{} is merged. Type accept and the agent's name to bring it into your branch", pull.number));
    }
    let known = known.filter(Pull::open);
    if let (Some(pull), Some(branch)) = (&known, branch_of(project, i)) {
        push(&[server, &format!("{from}:refs/heads/{branch}")])?;
        return Ok(format!("Pull request #{} updated", pull.number));
    }
    let wanted = format!("{}/{}", crate::project::branch_owner(), short(about));
    let mut result = Err(String::new());
    for n in 1..=6 {
        let branch = if n == 1 { wanted.clone() } else { format!("{wanted}-{n}") };
        // Only if nobody has a branch with that name.
        result = push(&[&format!("--force-with-lease=refs/heads/{branch}:"), server, &format!("{from}:refs/heads/{branch}")]).map(|()| branch);
        match &result {
            Err(why) if why.contains("stale info") || why.contains("already exists") => {}
            _ => break,
        }
    }
    let branch = result?;
    project.git(&["config", &key(project, i), &branch])?;
    let range = format!("{}..{from}", place.server.tracking());
    let commits = project.git(&["log", "--reverse", "--no-merges", "--format=- %s", &range]).unwrap_or_default();
    let body: Vec<&str> = commits.lines().filter(|l| !l.starts_with("- Claim: ")).collect();
    let url = place.ask(project, &["pr", "create", "--head", &branch, "--base", base, "--title", about, "--body", &body.join("\n")])?;
    Ok(format!("Pull request #{} opened", url.rsplit('/').next().unwrap_or_default()))
}

/// Brings a pull request that was merged on GitHub into the user's branch, and the agent's copy level with it.
pub fn bring(project: &Project, i: usize, claims: claim::Mode) -> Result<(), String> {
    let place = Place::of(project).ok_or("This project is not on GitHub")?;
    place.server.fetch(project)?;
    project.git(&["merge", "-q", "--ff-only", &place.server.tracking()]).map_err(|why| {
        let first = why.lines().next().unwrap_or_default();
        format!("could not bring in {}/{} without merging: {first}", place.server.name, place.server.branch)
    })?;
    project.renew(i, claims)
}

/// Whether everything the agent has is in this pull request.
pub fn has_all(project: &Project, i: usize, pull: &Pull) -> bool {
    let Ok(copy) = project.place(i) else { return false };
    let on = |folder: &Path, args: &[&str]| Project::git_in(folder, args).unwrap_or("?".into());
    on(&copy, &["status", "--porcelain"]).is_empty() && on(&copy, &["rev-parse", "HEAD"]) == pull.head
}

/// What an agent is told about checks that failed.
pub fn fix(failed: &[Failure], what: &str) -> String {
    let list: Vec<String> = failed.iter().map(|f| format!("- {}: {}", f.name, f.show)).collect();
    format!("GitHub's checks failed on {what}. See why, fix it and commit. Do not push, the person does that.\n{}", list.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn knows_projects_on_github() {
        for url in ["https://github.com/sam/shop.git", "git@github.com:sam/shop.git", "ssh://git@github.com/sam/shop", "https://sam:x@github.com/sam/shop/"] {
            assert_eq!(repo(url).as_deref(), Some("sam/shop"), "{url}");
        }
        for url in ["https://gitlab.com/sam/shop.git", "/srv/github.com/sam/shop", "https://github.com.example/sam/shop", "https://github.com/sam"] {
            assert_eq!(repo(url), None, "{url}");
        }
        assert_eq!(short("Fix the menu, and: prices!"), "fix-the-menu-and-prices");
        assert_eq!(short("メニュー"), "work");
    }

    #[test]
    fn sums_up_checks() {
        let pull = |checks: Value| read_pull(&json!({"number": 12, "url": "https://github.com/sam/shop/pull/12", "state": "OPEN", "statusCheckRollup": checks}), "sam/shop").unwrap();
        let unit = |status: &str, conclusion: &str| json!({"name": "unit", "status": status, "conclusion": conclusion, "detailsUrl": "https://github.com/sam/shop/actions/runs/7/job/99"});
        assert_eq!(pull(json!([])).words(), "#12");
        assert_eq!(pull(json!([unit("IN_PROGRESS", "")])).checks, Checks::Running);
        assert_eq!(pull(json!([unit("COMPLETED", "SUCCESS"), {"context": "ci", "state": "PENDING"}])).checks, Checks::Running);
        assert_eq!(pull(json!([unit("COMPLETED", "SUCCESS"), unit("COMPLETED", "SKIPPED")])).words(), "#12 checks passed");
        let failed = pull(json!([unit("COMPLETED", "FAILURE"), {"context": "ci", "state": "SUCCESS"}]));
        assert_eq!(failed.checks, Checks::Failed);
        assert_eq!(failed.failed, [Failure { name: "unit".into(), show: "gh run view -R sam/shop --job 99 --log-failed".into() }]);
    }

    #[test]
    fn sums_up_runs_by_commit() {
        let run = |sha: &str, name: &str, status: &str, conclusion: &str| json!({"databaseId": 5, "headSha": sha, "name": name, "status": status, "conclusion": conclusion});
        let runs = [
            run("b", "Test", "in_progress", ""),
            run("a", "Test", "completed", "success"),
            run("a", "Test", "completed", "failure"),
            run("a", "Lint", "completed", "success"),
            run("0", "Test", "completed", "cancelled"),
        ];
        let all: Vec<_> = read_runs(&runs, "sam/shop").into_iter().map(|c| (c.id, c.checks)).collect();
        assert_eq!(all, [("b".into(), Checks::Running), ("a".into(), Checks::Passed), ("0".into(), Checks::None)]);
    }
}
