//! Roadmap claims: who works on what. An agent has to claim a row of `DOCS/ROADMAP.md` before it can
//! change anything, and nobody else gets that row until its work is in the project.
//!
//! A claim is a commit on the agent's branch that marks the row, and a ref in `refs/aide/claims/`
//! named after the row's title. Git makes a ref only once, on this PC and on the server, so two people
//! or agents never get the same row. What is shared holds the title and the name of who has it, and
//! none of the project's own commits.

use crate::agent::State;
use crate::project::{AGENTS, Project};
use crate::says::{self, Says};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Begins the message of a claim's commit, which is how the timeline knows it.
pub const MESSAGE: &str = "Claim: ";
const HERE: &str = "refs/aide/claims/";
/// What the server had when it was last asked.
const SHARED: &str = "refs/aide/shared/";
/// The commit that brought in the work of a claim, until the server has that too.
const DONE: &str = "refs/aide/accepted/";
const PATIENCE: Duration = Duration::from_secs(25);
const ROADMAP: &str = "DOCS/ROADMAP.md";
/// Nobody writes a longer title.
const LONG: usize = 1000;
/// Said on with what an agent still has after its work was accepted. Without it, `settle` takes what rests for done.
const KEPT: &str = "refs/aide/going/";
/// Stands in for the user's address.
const NOBODY: &str = "claims@aide.invalid";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// With everyone who uses the same Git server.
    #[default]
    Shared,
    /// Only between the agents on this PC.
    Local,
    Off,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub title: String,
    pub owner: String,
    /// The agent's folder.
    pub agent: String,
    /// What its user calls it.
    called: String,
    /// Made in this clone of the project.
    pub mine: bool,
    /// Its work was accepted, and is not on the server yet.
    pub done: bool,
    time: i64,
    key: String,
    id: String,
}

impl Claim {
    pub fn is_of(&self, agent: &str) -> bool {
        self.mine && !self.done && self.agent == agent
    }

    /// Whether this is about the row with that title.
    pub fn is(&self, title: &str) -> bool {
        key(title) == self.key
    }

    /// For people and agents. The words come from others, so they stay on one short line.
    pub fn words(&self) -> String {
        format!("\"{}\" ({} / {})", self.title, self.owner, self.called)
    }
}

/// One line without anything that could upset a table or a terminal.
fn plain(text: &str, most: usize) -> String {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else if c == '|' { '/' } else { c }).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

/// The same for everyone who claims this title, so it must never change.
fn key(title: &str) -> String {
    let title = same(title);
    let hash = title.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

/// A title without what does not tell it apart: formatting, capitals and spaces.
fn same(title: &str) -> String {
    // Longer ones are cut in claims, and have to match there too.
    plain(&title.replace(['*', '`'], ""), 120).trim_end().to_lowercase()
}

/// Git that asks nothing, does not wait forever, and leaves the project's own hooks alone.
fn net(project: &Project, args: &[&str]) -> Result<(), String> {
    net_for(project, args, PATIENCE)
}

/// The same with another limit.
pub fn net_for(project: &Project, args: &[&str], patience: Duration) -> Result<(), String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(project.root()).args(args);
    command.envs([("GIT_TERMINAL_PROMPT", "0"), ("GIT_ASKPASS", "true"), ("SSH_ASKPASS_REQUIRE", "never"), ("LC_ALL", "C")]);
    if std::env::var_os("GIT_SSH_COMMAND").is_none() && project.git(&["config", "core.sshCommand"]).is_err() {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10");
    }
    command.process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("could not run git: {e}"))?;
    let end = Instant::now() + patience;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if Instant::now() > end => {
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.wait();
                return Err("the Git server did not answer".into());
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    };
    if status.success() {
        return Ok(());
    }
    let mut why = String::new();
    if let Some(mut out) = child.stderr.take() {
        let _ = out.read_to_string(&mut why);
    }
    let line = why.lines().find(|l| ["fatal: ", "error: ", "! [", "ERROR: "].iter().any(|w| l.trim_start().starts_with(w)));
    Err(plain(line.or(why.lines().next()).unwrap_or("git failed"), 160))
}

/// The server and the branch there that the project follows.
pub struct Server {
    pub name: String,
    pub branch: String,
}

impl Server {
    pub fn of(project: &Project) -> Option<Self> {
        let own = project.git(&["branch", "--show-current"]).ok()?;
        let config = |what: &str| project.git(&["config", &format!("branch.{own}.{what}")]).ok();
        let all = project.git(&["remote"]).ok()?;
        let all: Vec<&str> = all.lines().collect();
        let name = config("remote").filter(|r| all.contains(&r.as_str()));
        let name = name.or_else(|| all.iter().find(|r| **r == "origin").or(all.first().filter(|_| all.len() == 1)).map(|r| r.to_string()))?;
        let branch = config("merge").and_then(|m| Some(m.strip_prefix("refs/heads/")?.to_owned())).unwrap_or(own);
        Some(Self { name, branch })
    }

    pub fn tracking(&self) -> String {
        format!("refs/remotes/{}/{}", self.name, self.branch)
    }

    /// Brings the claims and the project's branch up to date, and nothing of the user's.
    pub fn fetch(&self, project: &Project) -> Result<(), String> {
        let claims = format!("+{HERE}*:{SHARED}*");
        let branch = format!("+refs/heads/{}:{}", self.branch, self.tracking());
        let quiet = ["fetch", "-q", "--prune", "--no-tags", "--no-write-fetch-head", "--no-auto-maintenance", "--recurse-submodules=no", &self.name];
        match net(project, &[&quiet[..], &[&claims, &branch]].concat()) {
            // Nobody has pushed it yet.
            Err(why) if why.contains("couldn't find remote ref") => net(project, &[&quiet[..], &[&claims]].concat()),
            result => result,
        }
    }

    /// Makes the ref on the server, unless there is one.
    fn put(&self, project: &Project, claim: &Claim) -> Result<(), String> {
        let there = format!("{HERE}{}", claim.key);
        net(project, &["push", "-q", "--no-verify", &format!("--force-with-lease={there}:"), &self.name, &format!("{}:{there}", claim.id)])?;
        project.git(&["update-ref", &format!("{SHARED}{}", claim.key), &claim.id]).map(drop)
    }

    fn remove(&self, project: &Project, claim: &Claim) -> Result<(), String> {
        let there = format!("{HERE}{}", claim.key);
        net(project, &["push", "-q", "--no-verify", &format!("--force-with-lease={there}:{}", claim.id), &self.name, &format!(":{there}")])?;
        project.git(&["update-ref", "-d", &format!("{SHARED}{}", claim.key)]).map(drop)
    }
}

/// Tells this clone's claims from those of others.
fn place(project: &Project) -> Result<String, String> {
    let file = project.shared().join("aide-place");
    if let Ok(place) = std::fs::read_to_string(&file) {
        return Ok(place.trim().to_owned());
    }
    let mut bytes = [0; 8];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).map_err(|e| e.to_string())?;
    let place: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(&file, &place).map_err(|e| format!("could not write {}: {e}", file.display()))?;
    Ok(place)
}

/// Every claim, by its key: those made here, and those of the server.
fn read(project: &Project) -> Result<[HashMap<String, Claim>; 2], String> {
    let place = place(project)?;
    let format = "--format=%(refname)%1f%(objectname)%1f%(contents:subject)%1f%(contents:body)%1f%(committerdate:unix)%1e";
    let out = project.git(&["for-each-ref", format, HERE, SHARED, DONE])?;
    let done: Vec<&str> = out.split('\x1e').filter_map(|r| r.trim_start().strip_prefix(DONE)?.split('\x1f').next()).collect();
    let mut all = [HashMap::new(), HashMap::new()];
    for record in out.split('\x1e') {
        let parts: Vec<&str> = record.trim_start().split('\x1f').collect();
        let [name, id, title, body, time] = parts[..] else { continue };
        let (at, key) = match (name.strip_prefix(HERE), name.strip_prefix(SHARED)) {
            (Some(key), _) => (0, key),
            (_, Some(key)) => (1, key),
            _ => continue,
        };
        let of = |what: &str| plain(body.lines().find_map(|l| l.strip_prefix(what)).unwrap_or_default(), 60);
        let claim = Claim {
            title: plain(title.strip_prefix(MESSAGE).unwrap_or(title), 120),
            owner: of("owner: "),
            agent: of("agent: "),
            called: Some(of("name: ")).filter(|n| !n.is_empty()).unwrap_or_else(|| of("agent: ")),
            mine: of("place: ") == place,
            done: done.contains(&key),
            time: time.parse().unwrap_or(0),
            key: key.to_owned(),
            id: id.to_owned(),
        };
        all[at].insert(key.to_owned(), claim);
    }
    Ok(all)
}

/// Every claim that holds now, oldest first. Cheap: asks Git once, and never the server.
pub fn all(project: &Project) -> Vec<Claim> {
    if !project.git {
        return Vec::new();
    }
    let Ok([here, shared]) = read(project) else { return Vec::new() };
    // One of ours that is only on the server was given back, and that is still to be told there.
    let others = shared.into_iter().filter(|(key, c)| !c.mine && !here.contains_key(key)).map(|(_, c)| c);
    let mut all: Vec<Claim> = others.chain(here.values().cloned()).collect();
    all.sort_by(|a, b| (a.time, &a.title).cmp(&(b.time, &b.title)));
    all
}

/// The one that leads this agent, if that is another one.
fn lead_of(agent: &str) -> Option<String> {
    let lead = AGENTS[crate::crew::LEAD].to_lowercase();
    let lead = if agent.ends_with("-2") { format!("{lead}-2") } else { lead };
    (lead != agent).then_some(lead)
}

/// Holds the keys of agent 1's claims that the job it gave to this session belongs to.
fn job_file(session: &str) -> Option<PathBuf> {
    Some(terminal::keep::claims_file(session).ok()?.with_extension("job"))
}

/// Agent `i` was given something by agent 1, so it works under agent 1's claims of now and needs none of its own.
/// Until it says that it is ready, agent 1 takes the job back, or those claims are closed.
pub fn lend(project: &Project, i: usize) {
    let agent = project.agent(i);
    let (Some(file), Some(lead)) = (job_file(&project.session_of(&agent)), lead_of(&agent)) else { return };
    let keys: Vec<String> = all(project).into_iter().filter(|c| c.is_of(&lead)).map(|c| c.key).collect();
    let _ = std::fs::write(file, keys.join("\n"));
    note(project, &agent);
}

/// It is done with the job from agent 1, or that one took it back.
pub fn end_job(project: &Project, agent: &str) {
    let Some(file) = job_file(&project.session_of(agent)) else { return };
    if std::fs::remove_file(file).is_ok() {
        note(project, agent);
    }
}

/// Whether a claim with this key is among those of a job. Before 0.1.13 the job's text was there.
fn covers(job: &str, key: &str) -> bool {
    let is_key = |l: &str| l.len() == 16 && l.bytes().all(|b| b.is_ascii_hexdigit());
    job.lines().any(|l| l == key) || !job.is_empty() && !job.lines().all(is_key)
}

/// What an agent may work on: its own claims, or for a job from agent 1 those of agent 1.
fn held(project: &Project, agent: &str) -> Vec<String> {
    let all = all(project);
    let own: Vec<String> = all.iter().filter(|c| c.is_of(agent)).map(|c| c.title.clone()).collect();
    let job = || std::fs::read_to_string(job_file(&project.session_of(agent))?).ok();
    match lead_of(agent) {
        Some(lead) if own.is_empty() && let Some(job) = job() => all.iter().filter(|c| c.is_of(&lead) && covers(&job, &c.key)).map(|c| c.title.clone()).collect(),
        _ => own,
    }
}

/// Where a hook can see without running anything whether an agent has a claim.
fn note(project: &Project, agent: &str) {
    let mut agents = vec![agent.to_owned()];
    if lead_of(agent).is_none() {
        let end = if agent.ends_with("-2") { "-2" } else { "" };
        agents.extend(AGENTS.iter().skip(1).map(|a| format!("{}{end}", a.to_lowercase())));
    }
    for agent in agents {
        if let Ok(file) = terminal::keep::claims_file(&project.session_of(&agent)) {
            let _ = std::fs::write(file, held(project, &agent).join("\n"));
        }
    }
}

/// A row of a table that has a status.
#[derive(Debug, PartialEq)]
struct Row {
    line: usize,
    title: String,
    status: String,
    owner: String,
    /// Which cells hold the status and the owner.
    at: (usize, Option<usize>),
}

/// Also returns the line after the first such table, with its header.
fn rows(text: &str) -> (Vec<Row>, Option<(usize, Vec<String>)>) {
    let mut rows = Vec::new();
    let mut first = None;
    let mut table: Option<(Vec<String>, usize, Option<usize>)> = None;
    let lines: Vec<&str> = text.lines().collect();
    for (n, line) in lines.iter().enumerate() {
        if !line.starts_with('|') {
            table = None;
            continue;
        }
        let cells: Vec<String> = line.trim_end().trim_end_matches('|').split('|').skip(1).map(|c| c.trim().to_owned()).collect();
        let begins = lines.get(n + 1).is_some_and(|l| l.starts_with('|') && l.contains("--") && l.chars().all(|c| "|-: ".contains(c)));
        if begins {
            let find = |name: &str| cells.iter().position(|c| c.eq_ignore_ascii_case(name));
            table = find("status").filter(|&s| s > 0).map(|s| (cells.clone(), s, find("owner")));
            if let (Some((header, ..)), None) = (&table, &first) {
                first = Some((n + 2, header.clone()));
            }
            continue;
        }
        let Some((header, status, owner)) = &table else { continue };
        if let Some((end, of)) = &mut first
            && *end == n
            && of == header
            && !cells.iter().all(|c| c.is_empty())
        {
            *end = n + 1;
        }
        if cells.len() <= *status || cells[0].chars().all(|c| "-: ".contains(c)) {
            continue;
        }
        let cell = |i: usize| cells.get(i).cloned().unwrap_or_default();
        rows.push(Row { line: n, title: cell(0), status: cell(*status), owner: owner.map(cell).unwrap_or_default(), at: (*status, *owner) });
    }
    (rows, first)
}

/// Whether there is anything to claim in this roadmap.
fn claimable(text: &str) -> bool {
    rows(text).1.is_some()
}

/// Whether a row's work is done, as far as its status says.
fn finished(status: &str) -> bool {
    status.starts_with('✅') || status.contains("check") || status.contains("verify")
}

/// The titles after "After:" in a row, each in quotes.
fn needs(line: &str) -> Vec<String> {
    let mut titles = Vec::new();
    for part in line.split("After:").skip(1) {
        let mut rest = part.trim_start_matches([' ', '`', '*']);
        while let Some((title, more)) = rest.strip_prefix('"').and_then(|r| r.split_once('"')) {
            titles.push(plain(title, LONG));
            rest = more.trim_start_matches([' ', ',', '`']);
            rest = rest.strip_prefix("and ").unwrap_or(rest);
        }
    }
    titles
}

/// Which of the rows that have to come first is not in the project yet. `roadmap` is the project's own. What is `ready`
/// can be built on before that.
fn blocked(line: &str, roadmap: &str, claims: &[Claim], ready: impl Fn(&Claim) -> bool) -> Option<String> {
    let rows = rows(roadmap).0;
    needs(line).into_iter().find(|title| {
        if let Some(going) = claims.iter().find(|c| c.is(title) && !c.done) {
            return !ready(going);
        }
        // Those that are done may be gone. An agent's mark is only there once its work was accepted.
        let is_in = |r: &Row| finished(&r.status) || r.status.starts_with('🚧') && of_agent(&r.owner);
        rows.iter().find(|r| same(&r.title) == same(title)).is_some_and(|r| !is_in(r))
    })
}

/// Marks the row, or adds one where the table ends.
fn mark(text: &str, title: &str, owner: &str) -> Option<String> {
    let (rows, first) = rows(text);
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if let Some(row) = rows.iter().find(|r| same(&r.title) == same(title)) {
        let mut cells: Vec<String> = lines[row.line].split('|').map(str::to_owned).collect();
        cells[row.at.0 + 1] = " 🚧 ".into();
        if let Some(cell) = row.at.1.and_then(|at| cells.get_mut(at + 1)) {
            *cell = format!(" {owner} ");
        }
        lines[row.line] = cells.join("|");
    } else {
        let (end, header) = first?;
        let cell = |name: &String| match name.to_lowercase().as_str() {
            "status" => "🚧",
            "owner" => owner,
            _ => "",
        };
        let cells: Vec<&str> = header.iter().enumerate().map(|(i, name)| if i == 0 { title } else { cell(name) }).collect();
        lines.insert(end, format!("| {} |", cells.join(" | ")));
    }
    Some(lines.join("\n") + "\n")
}

/// Whether an agent wrote this owner. It is the branch alone, as in `sam/alpha`, and was `Sam / aide/alpha` before 0.1.10.
fn of_agent(owner: &str) -> bool {
    let branch = |o: &str| !o.contains(char::is_whitespace) && o.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty());
    owner.contains("aide/") || branch(owner.trim().trim_matches('`'))
}

/// Who has this row according to a roadmap, if that is somebody else. `me` is every name the user goes by.
fn taken(roadmap: &str, title: &str, me: &[String]) -> Option<String> {
    let row = rows(roadmap).0.into_iter().find(|r| same(&r.title) == same(title))?;
    let who = row.owner.split('/').next().unwrap_or_default().trim_matches([' ', '`']).to_owned();
    let nobody = who.chars().all(|c| !c.is_alphanumeric());
    (row.status.starts_with(['🚧', '🟡']) && !nobody && !me.iter().any(|m| who.eq_ignore_ascii_case(m))).then(|| plain(&row.owner, 60))
}

/// What the user calls the agent with that folder.
fn called(agent: &str) -> String {
    let i = crate::project::AGENTS.iter().position(|a| agent.trim_end_matches("-2").eq_ignore_ascii_case(a));
    i.map_or(agent.to_owned(), |i| plain(crate::agent::name(i), 40))
}

fn me() -> String {
    plain(&crate::project::person(), 40)
}

/// What the user may be called in a roadmap: also by the name in Git, which claims had before 0.1.10.
fn names_of_mine(project: &Project) -> Vec<String> {
    let git = project.git(&["config", "user.name"]).map(|n| plain(&n.replace('/', " "), 40)).ok();
    [me(), crate::project::branch_owner()].into_iter().chain(git).collect()
}

/// Claims a row for the agent whose copy this is: makes sure nobody else has it, and commits it to the
/// roadmap there. Returns what to tell the agent.
fn claim(project: &Project, agent: &str, copy: &Path, mode: Mode, title: &str, new: bool) -> Result<String, String> {
    let title = plain(title, LONG);
    if title.is_empty() {
        return Err("Give the title of the row.".into());
    }
    let server = Server::of(project).filter(|_| mode == Mode::Shared);
    let offline = server.as_ref().and_then(|s| s.fetch(project).err());

    // Its rows may be old, if the others were busy since.
    let clean = Project::git_in(copy, &["status", "--porcelain"]).is_ok_and(|s| s.is_empty());
    if clean && let Ok(head) = project.git(&["rev-parse", "HEAD"]) {
        let _ = Project::git_in(copy, &["merge", "-q", "--ff-only", &head]);
    }
    let file = copy.join(ROADMAP);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("Could not read {ROADMAP}: {e}"))?;
    let rows = rows(&text).0;
    let row = rows.iter().find(|r| same(&r.title) == same(&title));
    if row.is_none() && !new {
        let words = same(&title);
        let near = |r: &&Row| {
            let other = same(&r.title);
            other.contains(&words) || words.contains(&other)
                || words.split(' ').filter(|w| w.chars().count() > 3 && other.contains(*w)).count() > 1
        };
        let near: Vec<String> = rows.iter().filter(near).take(6).map(|r| format!("  {}", plain(&r.title, 120))).collect();
        let near = if near.is_empty() { String::new() } else { format!(" Similar ones:\n{}", near.join("\n")) };
        return Err(format!("There is no row called \"{title}\".{near}\nUse the exact title of a row, or add one with: claim --new \"TITLE\""));
    }
    let title = row.map_or(title, |r| plain(&r.title, LONG));

    let (me, mine) = (me(), names_of_mine(project));
    let mut elsewhere = vec![std::fs::read_to_string(project.root().join(ROADMAP)).unwrap_or_default()];
    if let Some(server) = &server {
        elsewhere.push(project.git(&["show", &format!("{}:{ROADMAP}", server.tracking())]).unwrap_or_default());
    }
    if let Some(who) = elsewhere.iter().find_map(|text| taken(text, &title, &mine)) {
        return Err(format!("\"{title}\" is taken: the roadmap says {who} has it. Pick another row, or ask the user."));
    }
    settle(project, mode);
    let line = row.and_then(|r| text.lines().nth(r.line)).unwrap_or_default();
    let claims = all(project);
    let ready = |c: &Claim| c.mine && c.agent != agent && says::of(project, &c.agent) == Some(Says::Ready);
    if let Some(first) = blocked(line, &elsewhere[0], &claims, ready) {
        let why = match claims.iter().find(|c| c.is(&first) && !c.done) {
            Some(c) if c.mine => format!("{}'s work on it is not ready yet. It says so with: {} ready", c.called, crate::crew::script()),
            Some(c) => format!("{} / {} still has it", c.owner, c.called),
            None => "its row in the project's roadmap is not finished".into(),
        };
        return Err(format!("\"{title}\" waits for \"{first}\": {why}. Pick another row, or ask the user."));
    }
    let needed = needs(line);
    let bases: Vec<Claim> = claims.iter().filter(|c| !c.done && needed.iter().any(|t| c.is(t))).cloned().collect();
    let own = |c: &Claim| c.is_of(agent);
    let holder = |key: &str| all(project).into_iter().find(|c| c.key == key);
    let key = key(&title);
    match holder(&key) {
        Some(c) if own(&c) => return Ok(format!("You have \"{title}\" already. Go ahead.")),
        // More work on what was accepted a moment ago.
        Some(c) if c.mine && c.done => drop_here(project, &c)?,
        Some(c) => return Err(format!("Taken: {}. Pick another row, or ask the user.", c.words())),
        None => {}
    }

    // What it builds on comes into the copy first.
    for base in &bases {
        if !Project::git_in(copy, &["status", "--porcelain"])?.is_empty() {
            return Err(format!("\"{title}\" builds on {}'s work, which has to come into your copy first. Commit your own changes, then claim it again.", base.called));
        }
        let branch = project.branch_of(&base.agent);
        project.merge_into(copy, &branch).map_err(|_| format!("\"{title}\" builds on {}'s work, which changes the same lines as yours. Merge {branch} into your branch, solve that, then claim it again.", base.called))?;
    }
    let text = if bases.is_empty() { text } else { std::fs::read_to_string(&file).map_err(|e| format!("Could not read {ROADMAP}: {e}"))? };

    let short = plain(&title, 120).trim_end().to_owned();
    // Without the user's address, because everyone who can read the project sees it.
    let tree = project.git_with(&["mktree"], &[])?;
    let message = format!("{MESSAGE}{short}\n\nowner: {me}\nagent: {agent}\nname: {}\nplace: {}\n", called(agent), place(project)?);
    let who = [("GIT_AUTHOR_NAME", me.as_str()), ("GIT_AUTHOR_EMAIL", NOBODY), ("GIT_COMMITTER_NAME", &me), ("GIT_COMMITTER_EMAIL", NOBODY)];
    let id = project.git_with(&["commit-tree", "--no-gpg-sign", "-m", &message, &tree], &who)?;
    if project.git(&["update-ref", &format!("{HERE}{key}"), &id, ""]).is_err() {
        let who = holder(&key).map_or("another agent".into(), |c| c.words());
        return Err(format!("Taken: {who}. Pick another row, or ask the user."));
    }
    let made = holder(&key).ok_or("The claim could not be read back.")?;
    let mut shared = String::new();
    if let Some(server) = &server {
        let sent = match offline {
            Some(why) => Err(why),
            None => server.put(project, &made),
        };
        if let Err(why) = sent {
            let _ = server.fetch(project);
            let [_, there] = read(project)?;
            match there.get(&key) {
                Some(c) if c.id == made.id => {}
                Some(c) => {
                    drop_here(project, &made)?;
                    return Err(format!("Taken a moment ago: {}. Pick another row, or ask the user.", c.words()));
                }
                None => shared = format!(" Others cannot see it yet ({why}). AIDE keeps trying."),
            }
        }
    }

    let branch = project.branch_of(agent);
    let owner = if branch.starts_with("aide/") { format!("{me} / {branch}") } else { branch };
    let committed = mark(&text, &title, &owner).ok_or("The roadmap has no table with a Status column.".to_owned()).and_then(|text| {
        std::fs::write(&file, text).map_err(|e| format!("Could not write {ROADMAP}: {e}"))?;
        // Empty if the row said so already.
        Project::git_in(copy, &["commit", "-q", "--no-verify", "--allow-empty", "-m", &format!("{MESSAGE}{short}"), "--", ROADMAP])
    });
    if let Err(why) = committed {
        give_back(project, &made, server.as_ref());
        return Err(format!("Not claimed. {why}"));
    }
    note(project, agent);
    let on: Vec<&str> = bases.iter().map(|b| b.called.as_str()).collect();
    let on = if on.is_empty() { String::new() } else { format!(" It builds on the work of {}, which is in your copy now and has to be accepted before yours.", on.join(" and ")) };
    Ok(format!("Claimed \"{title}\" and committed it to {ROADMAP}.{shared}{on} Go ahead."))
}

fn drop_here(project: &Project, claim: &Claim) -> Result<(), String> {
    let _ = project.git(&["update-ref", "-d", &format!("{DONE}{}", claim.key)]);
    let _ = project.git(&["update-ref", "-d", &format!("{KEPT}{}", claim.key)]);
    project.git(&["update-ref", "-d", &format!("{HERE}{}", claim.key), &claim.id]).map(drop)
}

/// What the server does not hear now, it hears at the next `sync`.
fn give_back(project: &Project, claim: &Claim, server: Option<&Server>) {
    let _ = drop_here(project, claim);
    if let Some(server) = server {
        let _ = server.remove(project, claim);
    }
}

/// Gives back what an agent has: all of it, or one row.
fn release(project: &Project, agent: &str, mode: Mode, title: Option<&str>) -> Vec<String> {
    let server = Server::of(project).filter(|_| mode == Mode::Shared);
    let mine = all(project).into_iter().filter(|c| c.is_of(agent) && title.is_none_or(|t| c.key == key(t)));
    let given = mine.map(|c| {
        give_back(project, &c, server.as_ref());
        c.title
    });
    let given = given.collect();
    note(project, agent);
    given
}

/// Agent's work was thrown away.
pub fn discarded(project: &Project, agent: &str, mode: Mode) {
    release(project, agent, mode, None);
}

/// Agent's work is in the project now. Others need to know that somebody did it until the server has
/// it too, or they would begin again.
pub fn accepted(project: &Project, agent: &str, mode: Mode) {
    let own: Vec<Claim> = all(project).into_iter().filter(|c| c.is_of(agent)).collect();
    close(project, &roadmap(project), &own, &own, mode);
    note(project, agent);
    settle(project, mode);
}

/// The titles an agent still has.
pub fn of(project: &Project, agent: &str) -> Vec<String> {
    all(project).into_iter().filter(|c| c.is_of(agent)).map(|c| c.title).collect()
}

/// The project's own roadmap, as it is committed.
fn roadmap(project: &Project) -> Vec<Row> {
    rows(&project.git(&["show", &format!("HEAD:{ROADMAP}")]).unwrap_or_default()).0
}

/// Whether the row says that the work is done. Its claim added it, so if it is gone, it was taken off as done.
fn over(rows: &[Row], c: &Claim) -> bool {
    rows.iter().find(|r| key(&r.title) == c.key).is_none_or(|r| finished(&r.status))
}

/// Closes `some` of an agent's claims, whose work is in the project. If its roadmap tells which are finished, it goes
/// on with the others. If it tells of none, all are.
fn close(project: &Project, rows: &[Row], some: &[Claim], own: &[Claim], mode: Mode) {
    let tells = own.iter().any(|c| over(rows, c));
    for c in some {
        if over(rows, c) || !tells {
            done(project, c, mode);
        } else {
            let _ = project.git(&["update-ref", &format!("{KEPT}{}", c.key), &c.id]);
        }
    }
}

fn done(project: &Project, c: &Claim, mode: Mode) {
    let _ = match mode == Mode::Shared && Server::of(project).is_some() {
        true => project.git(&["update-ref", &format!("{DONE}{}", c.key), "HEAD"]).map(drop),
        false => drop_here(project, c),
    };
}

/// Closes the claims whose work came into the project without the agent being accepted itself: agent 1 merged it
/// and was accepted, or someone merged the branch by hand. Otherwise the rows after it would stay locked.
pub fn settle(project: &Project, mode: Mode) {
    let open: Vec<Claim> = all(project).into_iter().filter(|c| c.mine && !c.done).collect();
    if open.is_empty() {
        return;
    }
    let rows = roadmap(project);
    let kept = project.git(&["for-each-ref", "--format=%(refname)", KEPT]).unwrap_or_default();
    let within: Vec<Claim> = open.into_iter().filter(|c| is_in(project, c)).collect();
    let (mut agents, mut closing): (Vec<&str>, Vec<Claim>) = (Vec::new(), Vec::new());
    for c in &within {
        // Before its row is finished the agent may still be at it.
        let busy = || terminal::keep::status_file(&project.session_of(&c.agent)).ok().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|s| State::read(&s).busy());
        let goes_on = || kept.lines().any(|k| k.strip_prefix(KEPT) == Some(&c.key)) || matches!(says::of(project, &c.agent), Some(Says::Waits(..))) || busy();
        if over(&rows, c) || !goes_on() {
            closing.push(c.clone());
            if !agents.contains(&c.agent.as_str()) {
                agents.push(&c.agent);
            }
        }
    }
    for agent in agents {
        let of = |all: &[Claim]| all.iter().filter(|c| c.agent == agent).cloned().collect::<Vec<_>>();
        close(project, &rows, &of(&closing), &of(&within), mode);
        note(project, agent);
    }
}

/// Agent `i`'s claimed row comes after one that is not accepted yet, and that one's work is in its branch. Accepting it
/// would bring that along without the user having said so. Returns who has to come first, and with what.
pub fn comes_first(project: &Project, i: usize) -> Option<(String, String)> {
    if i == crate::crew::LEAD {
        // Collects the others' work on purpose.
        return None;
    }
    let (me, branch) = (project.agent(i), project.branch(i));
    let all = all(project);
    let text = project.git(&["show", &format!("{branch}:{ROADMAP}")]).ok()?;
    let own = rows(&text).0.into_iter().filter(|r| all.iter().any(|c| c.is_of(&me) && c.is(&r.title)));
    let first: Vec<String> = own.filter_map(|r| text.lines().nth(r.line)).flat_map(needs).collect();
    let mut open = all.iter().filter(|c| c.mine && !c.done && c.agent != me && first.iter().any(|t| c.is(t))).peekable();
    open.peek()?;
    let log = project.git(&["log", "--format=%s", &format!("HEAD..{branch}")]).ok()?;
    open.find(|c| log.lines().any(|l| l.strip_prefix(MESSAGE) == Some(&c.title))).map(|c| (c.called.clone(), c.title.clone()))
}

/// Whether all the agent did since it made this claim is in the project.
fn is_in(project: &Project, c: &Claim) -> bool {
    // A claim begins with a commit of its name, so one that was only just made is not in.
    let name = format!("{MESSAGE}{}", c.title);
    let begun = project.git(&["log", "-F", &format!("--grep={name}"), &format!("--since={}", c.time - 1), "--format=%s", "HEAD"]);
    let in_head = || project.git(&["merge-base", "--is-ancestor", &format!("refs/heads/{}", project.branch_of(&c.agent)), "HEAD"]).is_ok();
    let clean = || project.copy_of(&c.agent).is_some_and(|copy| !copy.is_dir() || Project::git_in(&copy, &["status", "--porcelain"]).is_ok_and(|s| s.is_empty()));
    begun.is_ok_and(|log| log.lines().any(|l| l == name)) && in_head() && clean()
}

/// Tells the server what is new here and the other way round. Returns what the user should know.
/// Slow: uses the network.
pub fn sync(project: &Project) -> Result<Option<String>, String> {
    if !project.git {
        return Ok(None);
    }
    let Some(server) = Server::of(project) else { return Ok(None) };
    let known = std::fs::read_to_string(project.root().join(ROADMAP)).is_ok_and(|t| claimable(&t));
    if !known {
        return Ok(None);
    }
    let before = read(project)?[1].clone();
    server.fetch(project)?;
    let [here, shared] = read(project)?;
    let mut news = None;
    for c in here.values().filter(|c| c.mine) {
        match shared.get(&c.key) {
            Some(there) if there.id == c.id => {}
            Some(there) => news = Some(format!("{} also has \"{}\"", there.owner, c.title)),
            None if before.get(&c.key).is_some_and(|b| b.id == c.id) => {
                drop_here(project, c)?;
                note(project, &c.agent);
                news = Some(format!("The claim on \"{}\" was given back by someone else", c.title));
            }
            None => server.put(project, c)?,
        }
    }
    for c in shared.values().filter(|c| c.mine && !here.contains_key(&c.key)) {
        server.remove(project, c)?;
    }
    let there = project.git(&["show", &format!("{}:{ROADMAP}", server.tracking())]).unwrap_or_default();
    for c in here.values().filter(|c| c.mine && c.done) {
        let merged = ["merge-base", "--is-ancestor", &format!("{DONE}{}", c.key), &server.tracking()].map(str::to_owned);
        let merged = project.git(&merged.each_ref().map(String::as_str)).is_ok();
        // It may have got there as a commit of its own.
        if merged || rows(&there).0.iter().any(|r| key(&r.title) == c.key && finished(&r.status)) {
            give_back(project, c, Some(&server));
        }
    }
    Ok(news)
}

pub fn mode() -> Mode {
    crate::settings_path().map(|file| crate::look::Settings::load(&file).unwrap_or_default().claims).unwrap_or_default()
}

/// Whether agents in this copy have to claim. Those that work in the user's own folder do not, also when
/// it got Git after they were opened.
fn needed(copy: &Path) -> bool {
    let known = || std::fs::read_to_string(copy.join(ROADMAP)).is_ok_and(|text| claimable(&text));
    mode() != Mode::Off && known() && !Project::find(copy).is_ok_and(|p| !p.git || p.agent_in(copy).is_none())
}

/// Whether agent has to claim something before it may change anything.
pub fn lacks(copy: &Path, project: &Project, agent: &str) -> bool {
    needed(copy) && held(project, agent).is_empty()
}

/// Why agent 1 cannot give out work yet: the others would work under its claim. `folder` is within its copy.
pub fn cannot_lend(folder: &Path) -> Option<String> {
    let (project, agent, copy) = whose(folder).ok()?;
    lacks(&copy, &project, &agent).then(|| format!("First claim the row of {ROADMAP} this is about, so that the others can work under it: {}\nWithout a fitting row, put --new before the title.", how()))
}

/// The project and the agent's name, from a folder within its copy.
fn whose(folder: &Path) -> Result<(Project, String, PathBuf), String> {
    let project = Project::find(folder)?;
    if !project.git {
        return Err("Claims need Git, which this project does not use. Go ahead without one.".into());
    }
    let copy = PathBuf::from(Project::git_in(folder, &["rev-parse", "--show-toplevel"])?);
    let agent = project.agent_in(&copy).ok_or("This is not an agent's copy of a project. Run it from your working folder.")?;
    Ok((project, agent, copy))
}

fn how() -> String {
    let claim = terminal::keep::claim_script().map_or("claim".into(), |f| f.display().to_string());
    format!("{claim} \"TITLE\"")
}

/// The claims of others that an agent was told of already.
fn taken_file(project: &Project, agent: &str) -> Option<PathBuf> {
    Some(terminal::keep::claims_file(&project.session_of(agent)).ok()?.with_extension("taken"))
}

/// Has the next message tell it of all claims, because its conversation begins or was shortened.
pub fn forget_told(project: &Project, agent: &str) {
    taken_file(project, agent).into_iter().for_each(|f| drop(std::fs::remove_file(f)));
}

/// What changed about the claims of others since `before`, which has one per line.
fn taken_now(before: &str, now: &[String]) -> Option<String> {
    let new: Vec<&str> = now.iter().map(String::as_str).filter(|n| !before.lines().any(|b| b == *n)).collect();
    let free: Vec<&str> = before.lines().filter(|b| !now.iter().any(|n| n == b)).collect();
    let more = if new.len() > 12 { format!(" and {} more", new.len() - 12) } else { String::new() };
    let new = (!new.is_empty()).then(|| format!("Taken by others, so leave these alone: {}{more}", new[..new.len().min(12)].join(", ")));
    let free = (!free.is_empty()).then(|| format!("Not taken any more: {}", free.join(", ")));
    Some(new.into_iter().chain(free).collect::<Vec<_>>().join("\n")).filter(|t| !t.is_empty())
}

/// What an agent is told with each message from the user.
fn brief(project: &Project, agent: &str) -> String {
    let (own, others): (Vec<Claim>, Vec<Claim>) = all(project).into_iter().partition(|c| c.is_of(agent));
    let titles = |claims: &[Claim]| claims.iter().map(Claim::words).collect::<Vec<_>>().join(", ");
    let job = if own.is_empty() { held(project, agent) } else { Vec::new() };
    let mut text = match own.is_empty() {
        true if !job.is_empty() => format!("This is part of \"{}\", which agent 1 has claimed. You need no claim for it, also to run or change something. If this is about something else, first claim its row of {ROADMAP}: {}", job.join("\", \""), how()),
        true => format!("Before you change anything, claim a row of {ROADMAP} by its exact title: {}\nWithout a fitting row, add one: put --new before the title. You can read and answer questions without a claim.", how()),
        false => format!("You claimed {}. If this is about something else, first claim its row of {ROADMAP}: {}", titles(&own), how()),
    };
    // Its own that were accepted are not anybody else's.
    let now: Vec<String> = others.iter().filter(|c| !(c.mine && c.agent == agent)).map(Claim::words).collect();
    if let Some(file) = taken_file(project, agent) {
        let before = std::fs::read_to_string(&file).unwrap_or_default();
        if let Some(words) = taken_now(&before, &now) {
            let _ = std::fs::write(&file, now.join("\n"));
            text += &format!("\n{words}");
        }
    }
    text
}

/// Whether this can be done without a claim, because it changes nothing.
fn harmless(tool: &str, input: &Value) -> bool {
    const READING: [&str; 21] = [
        "Read", "Glob", "Grep", "LS", "LSP", "WebFetch", "WebSearch", "ToolSearch", "AskUserQuestion", "EnterPlanMode", "ExitPlanMode",
        "Agent", "Task", "TaskCreate", "TaskUpdate", "TaskList", "TaskGet", "TaskOutput", "TaskStop", "TodoWrite", "Skill",
    ];
    READING.contains(&tool) || tool == "Bash" && input["command"].as_str().is_some_and(reads)
}

/// Whether a shell command only reads, or makes a claim. Says no when in doubt.
pub fn reads(command: &str) -> bool {
    const READERS: [&str; 24] = [
        "ls", "cat", "head", "tail", "wc", "grep", "rg", "egrep", "fgrep", "tree", "stat", "file", "pwd", "echo", "cd", "uniq", "cut",
        "diff", "jq", "true", "basename", "dirname", "realpath", "which",
    ];
    const GIT: [&str; 9] = ["status", "log", "diff", "show", "rev-parse", "ls-files", "blame", "describe", "shortlog"];
    let command = ["2>/dev/null", "2> /dev/null", "2>&1", ">/dev/null"].iter().fold(command.to_owned(), |c, w| c.replace(w, ""));
    let mut parts = vec![String::new()];
    let mut quote = None;
    let mut chars = command.trim().chars().peekable();
    while let Some(c) = chars.next() {
        let inside = quote;
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            _ => {}
        }
        match c {
            '`' if inside != Some('\'') => return false,
            '$' if inside != Some('\'') && chars.peek() == Some(&'(') => return false,
            '\\' if inside != Some('\'') => {
                parts.last_mut().unwrap().extend(chars.next());
            }
            '<' | '>' if inside.is_none() => return false,
            '|' | ';' | '&' | '\n' if inside.is_none() => parts.push(String::new()),
            _ => parts.last_mut().unwrap().push(c),
        }
    }
    let ours = terminal::keep::scripts();
    let reads = |part: &str| {
        let words: Vec<&str> = part.split_whitespace().collect();
        let has = |bad: &[&str]| words.iter().any(|w| bad.iter().any(|b| w.starts_with(b)));
        match words[..] {
            [first, ..] if ours.iter().any(|o| first.trim_matches(['"', '\'']) == o) => true,
            ["git", ..] => {
                let rest = if words.get(1) == Some(&"-C") { &words[3.min(words.len())..] } else { &words[1..] };
                rest.first().is_some_and(|w| GIT.contains(w)) && !has(&["--output", "--ext-diff"])
            }
            ["find", ..] => !has(&["-exec", "-ok", "-delete", "-fprint", "-fls"]),
            ["sort", ..] => !has(&["-o", "--output", "--compress"]),
            ["rg", ..] => !has(&["--pre"]),
            ["sed", "-n", range, ..] => {
                let range = range.trim_matches(['\'', '"']);
                range.ends_with('p') && range[..range.len() - 1].chars().all(|c| c.is_ascii_digit() || c == ',' || c == '$') && !has(&["-i", "-e", "-f", "--in"])
            }
            [first, ..] => READERS.contains(&first),
            [] => true,
        }
    };
    quote.is_none() && parts.iter().any(|p| !p.trim().is_empty()) && parts.iter().all(|p| reads(p))
}

/// The parts of the program that Claude Code and the agents run: see `keep::Claims`. None if this is
/// not one of them.
pub fn run(args: &[String]) -> Option<i32> {
    let [flag, rest @ ..] = args else { return None };
    let code = match (flag.as_str(), rest) {
        // Before a tool, unless the agent is known to have a claim. 2 stops the tool.
        ("--guard", [copy]) => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            let call: Value = serde_json::from_str(&text).unwrap_or_default();
            let copy = Path::new(copy);
            if harmless(call["tool_name"].as_str().unwrap_or_default(), &call["tool_input"]) || !needed(copy) {
                return Some(0);
            }
            crate::in_use::know_names(copy);
            match whose(copy) {
                Ok((project, agent, _)) => {
                    note(&project, &agent);
                    if !held(&project, &agent).is_empty() {
                        return Some(0);
                    }
                    eprintln!("Not yet. {}", brief(&project, &agent));
                }
                Err(why) => eprintln!("AIDE could not check your roadmap claim: {why}"),
            }
            2
        }
        ("--brief", [copy]) => {
            let copy = Path::new(copy);
            crate::in_use::know_names(copy);
            if needed(copy) && let Ok((project, agent, _)) = whose(copy) {
                println!("{}", brief(&project, &agent));
            }
            if let Some(words) = crate::in_use::briefing(copy) {
                println!("{words}");
            }
            let session = std::env::var("SHPOOL_SESSION_NAME").unwrap_or_default();
            if Project::agent_of(&session) == Some(crate::crew::LEAD) {
                println!("To plan, research or share out work with the other agents, run {}", crate::crew::script());
            }
            0
        }
        ("--claim", rest) => {
            let words: Vec<&str> = rest.iter().map(String::as_str).collect();
            crate::in_use::know_names(Path::new("."));
            let done = whose(Path::new(".")).and_then(|(project, agent, copy)| match words[..] {
                [] | ["--list"] => {
                    let all: Vec<String> = all(&project).iter().map(Claim::words).collect();
                    Ok(if all.is_empty() { "No claims.".into() } else { all.join("\n") })
                }
                ["--release", ref title @ ..] => {
                    let title = title.join(" ");
                    let given = release(&project, &agent, mode(), Some(title.as_str()).filter(|t| !t.is_empty()));
                    Ok(if given.is_empty() { "You had no such claim.".into() } else { format!("Given back: {}", given.join(", ")) })
                }
                _ if mode() == Mode::Off => Ok("Claims are switched off. Go ahead.".into()),
                ["--new", ref title @ ..] => claim(&project, &agent, &copy, mode(), &title.join(" "), true),
                ref title => claim(&project, &agent, &copy, mode(), &title.join(" "), false),
            });
            match done {
                Ok(words) => {
                    println!("{words}");
                    0
                }
                Err(why) => {
                    eprintln!("{why}");
                    1
                }
            }
        }
        _ => return None,
    };
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROADMAP: &str = "# Roadmap\n\n| Item | Status | Owner | Notes |\n|------|--------|-------|-------|\n| **Tea** | 🔲 | — | hot |\n| Coffee | 🚧 | Sam / feat | |\n\nText\n\n| What | Else |\n|---|---|\n| a | b |\n";

    #[test]
    fn a_row_is_marked_and_the_rest_stays() {
        let new = mark(ROADMAP, "tea", "kim/alpha").unwrap();
        assert_eq!(new, ROADMAP.replace("| **Tea** | 🔲 | — | hot |", "| **Tea** | 🚧 | kim/alpha | hot |"));
        let new = mark(ROADMAP, "Cake", "kim/alpha").unwrap();
        assert_eq!(new, ROADMAP.replace("Sam / feat | |\n", "Sam / feat | |\n| Cake | 🚧 | kim/alpha |  |\n"));
        assert_eq!(mark("nothing here\n", "Cake", "kim"), None);
        assert!(claimable(ROADMAP) && !claimable("| What | Else |\n|---|---|\n| a | b |\n"));
    }

    #[test]
    fn rows_wait_for_others() {
        assert_eq!(needs("| B | 🔲 | — | src/a.rs. After: \"Tea\", \"Coffee\" |"), ["Tea", "Coffee"]);
        assert!(needs("| B | 🔲 | — | After lunch |").is_empty());
        let after = |title: &str| format!("| B | 🔲 | — | After: \"{title}\" |");
        let held = |roadmap: &str, title: &str| blocked(&after(title), roadmap, &[], |_| false).is_some();
        assert!(held(ROADMAP, "tea") && held(ROADMAP, "Coffee") && !held(ROADMAP, "Gone"));
        assert!(!held(&ROADMAP.replace("Sam / feat", "Sam / aide/bravo"), "Coffee"));
        assert!(!held(&ROADMAP.replace("Sam / feat", "sam/bravo"), "Coffee"));
        assert!(!held(&ROADMAP.replace("🔲", "✅"), "Tea") && !held(&ROADMAP.replace("🚧", "🚧 to check"), "Coffee"));
    }

    fn claimed(title: &str, agent: &str) -> Claim {
        let text = String::new;
        Claim { title: title.into(), owner: text(), agent: agent.into(), called: text(), mine: true, done: false, time: 0, key: key(title), id: text() }
    }

    #[test]
    fn ready_work_can_be_built_on() {
        let (line, going) = ("| B | 🔲 | — | After: \"Coffee\", \"Tea\" |", [claimed("Coffee", "bravo")]);
        let tea = ROADMAP.replace("🔲", "✅");
        assert_eq!(blocked(line, &tea, &going, |_| false).as_deref(), Some("Coffee"));
        assert_eq!(blocked(line, &tea, &going, |c| c.agent == "bravo"), None);
        assert_eq!(blocked(line, ROADMAP, &going, |_| true).as_deref(), Some("Tea"));
    }

    #[test]
    fn long_titles_are_the_same_when_cut() {
        let long = "A very long row about the walls of the base ".repeat(5);
        assert_eq!(key(&long), key(&plain(&long, 120)));
        let text = format!("| Item | Status |\n|---|---|\n| **{}** | 🔲 |\n", long.trim());
        assert!(mark(&text, &long, "sam/alpha").unwrap().contains(&format!("| **{}** | 🚧 |", long.trim())));
        assert!(claimed(&long, "alpha").is(&plain(&long, 120)));
    }

    #[test]
    fn rows_tell_what_is_over() {
        let rows = rows(&ROADMAP.replace("🔲", "✅")).0;
        assert!(over(&rows, &claimed("Tea", "a")) && over(&rows, &claimed("Gone", "a")) && !over(&rows, &claimed("Coffee", "a")));
    }

    #[test]
    fn a_job_belongs_to_the_claims_of_its_time() {
        let (tea, coffee) = (key("Tea"), key("Coffee"));
        assert!(covers(&tea, &tea) && !covers(&tea, &coffee) && !covers("", &tea) && covers(&format!("{tea}\n{coffee}"), &coffee));
        assert!(covers("From Alpha: Measure it", &tea));
    }

    #[test]
    fn claims_of_others_are_told_once() {
        let now = ["a".to_owned(), "b".to_owned()];
        assert_eq!(taken_now("", &now).as_deref(), Some("Taken by others, so leave these alone: a, b"));
        assert_eq!(taken_now("a\nb", &now), None);
        assert_eq!(taken_now("a\nc", &now).as_deref(), Some("Taken by others, so leave these alone: b\nNot taken any more: c"));
    }

    #[test]
    fn rows_of_other_people_are_taken() {
        assert_eq!(taken(ROADMAP, "coffee", &["kim".into()]).as_deref(), Some("Sam / feat"));
        assert_eq!(taken(ROADMAP, "coffee", &["kim".into(), "sam".into()]), None);
        assert_eq!(taken(ROADMAP, "Tea", &["kim".into()]), None);
        assert_eq!(key("**Tea** "), key("tea"));
    }

    #[test]
    fn only_reading_goes_without_a_claim() {
        for yes in [
            "ls -la", "cat a.txt | head -5", "git -C /x log --oneline", "cd src && grep -rn 'a|b > c' . 2>/dev/null", "sed -n '3,9p' a.rs",
            "find . -name '*.rs' | wc -l", "git status; git diff",
        ] {
            assert!(reads(yes), "{yes}");
        }
        for no in [
            "", "echo a > b", "rm a", "ls; rm a", "cat $(rm a)", "echo \"`rm a`\"", "find . -delete", "sed -i s/a/b/ c", "sed -n 'w b' a",
            "git commit -am x", "git -c alias.log=!rm log", "cargo test", "ls & touch b", "cat 'a", "sort a -o b", "tee b", "ls\ntouch b",
        ] {
            assert!(!reads(no), "{no}");
        }
        assert!(harmless("Read", &Value::Null) && !harmless("Edit", &Value::Null) && !harmless("mcp__x__delete", &Value::Null));
    }
}
