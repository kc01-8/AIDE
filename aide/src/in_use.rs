//! Which files each agent is changing. Claude Code asks here before every edit, so two agents do not
//! change the same file at the same time. The lists hold names only, live outside the project, and
//! lose what an agent has no changes in any more.
//!
//! They are not in the project, because each agent works in its own copy of that: the others would
//! see the list only once the work was accepted.

use crate::agent::{self, State};
use crate::project::{AGENTS, Project, author};
use crate::says::{self, Says};
use crate::{claim, images, look, settings_path, team};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use terminal::{editor, keep};

/// Documents are merged line by line, and all agents write in them.
fn shared(file: &str) -> bool {
    file.ends_with(".md") && (file.starts_with("DOCS/") || file.contains("/DOCS/"))
}

fn read(session: &str) -> Vec<String> {
    let text = keep::using_file(session).ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).map(str::to_owned).collect()
}

fn write(session: &str, files: &[String]) {
    if let Ok(file) = keep::using_file(session) {
        let _ = std::fs::write(file, files.iter().map(|f| format!("{f}\n")).collect::<String>());
    }
}

/// What an agent was told about already, and may do if it tries again.
fn told(session: &str) -> Option<PathBuf> {
    Some(keep::using_file(session).ok()?.with_extension("told"))
}

/// Has the agents ask one after the other.
fn lock() -> Option<std::fs::File> {
    let file = std::fs::File::create(keep::using_file("all").ok()?.with_extension("lock")).ok()?;
    file.lock().ok().map(|()| file)
}

/// The files of the four agents, the last one changed at the end. Cheap: reads four small files.
pub fn all(project: &Project) -> [Vec<String>; 4] {
    std::array::from_fn(|i| read(&project.session_of(&project.agent(i))))
}

/// Two agents with changes in the same file.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlap {
    pub agents: (usize, usize),
    pub files: Vec<String>,
}

pub fn overlaps(all: &[Vec<String>; 4]) -> Vec<Overlap> {
    let pairs = (0..4).flat_map(|a| (a + 1..4).map(move |b| (a, b)));
    let both = |(a, b): (usize, usize)| all[a].iter().filter(|f| !shared(f) && all[b].contains(f)).cloned().collect();
    pairs.map(|agents| Overlap { agents, files: both(agents) }).filter(|o| !o.files.is_empty()).collect()
}

/// The files in a branch's commits that are the agent's own. What it merged from another agent is that one's,
/// and so is not changed twice. `log` is from `LOG`, newest first. A commit with an author nobody here has
/// counts if it was made on this branch, and not merged into it.
fn own<'a>(log: &'a str, me: &str, others: &[String]) -> HashSet<&'a str> {
    let mut files = HashSet::new();
    let mut next = None;
    for commit in log.split('\0').filter(|c| !c.is_empty()) {
        let mut lines = commit.lines();
        let Some((ids, author)) = lines.next().and_then(|l| l.split_once('\t')) else { continue };
        let mut ids = ids.split(' ');
        let (id, parent) = (ids.next(), ids.next());
        let here = next.is_none() || next == id;
        if here {
            next = parent;
        }
        if author == me || here && !others.iter().any(|o| o == author) {
            files.extend(lines.filter(|l| !l.is_empty()));
        }
    }
    files
}

/// For each commit itself, its parents, who made it and what it changed: for a merge, what was settled by hand.
const LOG: [&str; 7] = ["-c", "core.quotePath=false", "log", "--topo-order", "--remerge-diff", "--name-only", "--format=%x00%H %P%x09%an"];

/// Changed files in what `git status --porcelain` says. In a merge that is not finished, what came with it is left out.
fn loose(status: &str, merging: impl FnOnce() -> bool) -> Vec<String> {
    // The first line may have lost a space at its start, so a second one after the letter tells what is only staged.
    let parts: Vec<&str> = status.lines().filter_map(|l| Some(l.trim_start().split_once(' ')?.1)).collect();
    let skip = parts.iter().any(|p| p.starts_with(' ')) && merging();
    let parts = parts.into_iter().filter(|p| !skip || !p.starts_with(' '));
    parts.filter_map(|p| Some(p.trim_start().rsplit(" -> ").next()?.trim_matches('"').to_owned())).collect()
}

/// Has the list say what Git says. An agent at work may be about to write a file that is on it already,
/// so then nothing is taken off. Slow: runs git.
pub fn refresh(project: &Project, i: usize, busy: bool) {
    let session = project.session_of(&project.agent(i));
    let Ok(copy) = project.place(i) else { return };
    let branch = format!("HEAD...{}", project.branch(i));
    let made = project.git(&["-c", "core.quotePath=false", "diff", "--name-only", &branch]);
    let status = Project::git_in(&copy, &["-c", "core.quotePath=false", "--no-optional-locks", "status", "--porcelain", "--untracked-files=all"]);
    let (Ok(made), Ok(status)) = (made, status) else { return };
    let log = if made.is_empty() { Ok(String::new()) } else { project.git(&[&LOG[..], &[&format!("HEAD..{}", project.branch(i))]].concat()) };
    let me = project.author(i);
    let others: Vec<String> = (0..2).flat_map(|place| (0..4).map(move |i| author(place, i))).filter(|a| *a != me).collect();
    // A Git too old for that says nothing, and then all of it counts.
    let own = log.as_ref().ok().map(|log| own(log, &me, &others));
    let made = made.lines().filter(|f| own.as_ref().is_none_or(|own| own.contains(f))).map(str::to_owned);
    let merging = || Project::git_in(&copy, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok();
    let there: Vec<String> = made.chain(loose(&status, merging)).collect();
    let _lock = lock();
    let old = read(&session);
    let new = joined(&old, there, busy);
    if new != old {
        write(&session, &new);
    }
    if !busy && let Some(told) = told(&session) {
        let _ = std::fs::remove_file(told);
    }
}

/// The order they were changed in stays. Those nobody saw being changed go first.
fn joined(old: &[String], there: Vec<String>, keep_all: bool) -> Vec<String> {
    let known: HashSet<&String> = old.iter().collect();
    let mut new: Vec<String> = Vec::new();
    for file in there.iter().filter(|f| !known.contains(f)) {
        if !new.contains(file) {
            new.push(file.clone());
        }
    }
    let stay = old.iter().filter(|f| keep_all || there.contains(f)).cloned();
    new.extend(stay);
    new
}

/// Which files two agents have both changed, by who has them too and the file, that this agent did not hear of yet. Shell
/// commands change files without asking first, so both of them have to hear of it after.
fn clashes(project: &Project, me: &str) -> Option<String> {
    let session = project.session_of(me);
    let file = keep::using_file(&session).ok()?.with_extension("both");
    let _lock = lock();
    let own = read(&session);
    let others = if own.iter().all(|f| shared(f)) { Vec::new() } else { others(project, me) };
    let now: Vec<(String, String)> = others.iter().flat_map(|o| own.iter().filter(|f| !shared(f) && o.files.contains(f)).map(|f| (o.name.clone(), f.clone()))).collect();
    let list: String = now.iter().map(|(name, f)| format!("{name}\t{f}\n")).collect();
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    if list != before {
        let _ = std::fs::write(&file, &list);
    }
    // What it was told about when it asked for the file is no news.
    let known = told(&session).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let is_new = |name: &str, f: &str| !before.lines().any(|l| l.split_once('\t') == Some((name, f))) && !known.lines().any(|l| l == f);
    both(&now.iter().filter(|(name, f)| is_new(name, f)).cloned().collect::<Vec<_>>())
}

fn both(new: &[(String, String)]) -> Option<String> {
    let mut names: Vec<&str> = new.iter().map(|(name, _)| name.as_str()).collect();
    names.dedup();
    let line = |name: &str| {
        let files: Vec<&str> = new.iter().filter(|(n, _)| n == name).map(|(_, f)| f.as_str()).collect();
        let more = if files.len() > 8 { format!(" and {} more", files.len() - 8) } else { String::new() };
        format!("You and {name} have both changed: {}{more}. Change no more in there than you must, and tell the person if the two do not fit together.\n", files[..files.len().min(8)].join(", "))
    };
    (!names.is_empty()).then(|| names.into_iter().map(line).collect())
}

/// Agent's work is in the project, or was thrown away.
pub fn clear(project: &Project, agent: &str) {
    let session = project.session_of(agent);
    let _lock = lock();
    let files = [keep::using_file(&session).ok(), told(&session)];
    files.into_iter().flatten().for_each(|f| drop(std::fs::remove_file(f)));
}

struct Other {
    name: String,
    busy: bool,
    files: Vec<String>,
    claims: String,
}

/// The other agents on this project, from both workspaces.
fn others(project: &Project, me: &str) -> Vec<Other> {
    let ids = ["", "-2"].into_iter().flat_map(|end| (0..4).map(move |i| (i, end)));
    let ids = ids.map(|(i, end)| (i, end, format!("{}{end}", AGENTS[i].to_lowercase()))).filter(|(.., id)| id != me);
    ids.filter_map(|(i, end, id)| {
        let session = project.session_of(&id);
        let files = read(&session);
        let state = keep::status_file(&session).ok().and_then(|f| std::fs::read_to_string(f).ok());
        let busy = state.is_some_and(|w| State::read(&w).busy());
        // Without copies, what is done is there for everyone.
        if files.is_empty() || !project.git && !busy {
            return None;
        }
        let claims = keep::claims_file(&session).ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        Some(Other { name: format!("{}{end}", agent::name(i)), busy, files, claims: claims.lines().collect::<Vec<_>>().join(", ") })
    })
    .collect()
}

/// Whether agent `me` may change `file` now. If not, why.
fn begin(project: &Project, me: &str, copy: &Path, file: &str) -> Result<(), String> {
    let session = project.session_of(me);
    let _lock = lock();
    let mut own = read(&session);
    if !shared(file) {
        let others = others(project, me);
        let on = |busy| others.iter().find(|o| o.busy == busy && o.files.iter().any(|f| f == file));
        if let Some(o) = on(true) {
            let about = if o.claims.is_empty() { String::new() } else { format!(" for \"{}\"", o.claims) };
            return Err(format!(
                "Not now: {} is working on {file}{about}. Do the parts that do not need this file first, then try again. \
                 If nothing else is left, stop and tell the person that you wait for {0}.",
                o.name
            ));
        }
        // The rest is worth knowing, but may be meant.
        let why = match on(false) {
            Some(o) => Some(format!("{} has changes in {file} that the person has not accepted yet", o.name)),
            None => newer(project, copy, file).map(|branch| {
                format!("{file} was changed in the project after your copy was made. Bring that in first, once your own changes are committed: git merge {branch}")
            }),
        };
        if let (Some(why), Some(told)) = (why, told(&session)) {
            let known = std::fs::read_to_string(&told).unwrap_or_default();
            if !known.lines().any(|l| l == file) {
                let _ = std::fs::write(&told, format!("{known}{file}\n"));
                return Err(format!("{why}. If this cannot wait, keep the change small and try again: the next time it goes through."));
            }
        }
    }
    if own.last().is_none_or(|last| last != file) {
        own.retain(|f| f != file);
        own.push(file.to_owned());
        write(&session, &own);
    }
    Ok(())
}

/// The project's branch, if that changed this file since the copy was last level with it.
fn newer(project: &Project, copy: &Path, file: &str) -> Option<String> {
    if !project.git {
        return None;
    }
    let head = project.git(&["rev-parse", "HEAD"]).ok()?;
    let changed = Project::git_in(copy, &["diff", "--name-only", &format!("HEAD...{head}"), "--", file]).ok()?;
    let branch = project.git(&["branch", "--show-current"]).ok()?;
    (!changed.is_empty() && !branch.is_empty()).then_some(branch)
}

/// The name of a file within `copy`, also of one that is still to be made.
fn within(copy: &Path, file: &str) -> Option<String> {
    let file = copy.join(file);
    let mut folder = file.parent()?;
    let mut rest = PathBuf::from(file.file_name()?);
    let real = loop {
        match folder.canonicalize() {
            Ok(real) => break real,
            Err(_) => {
                rest = Path::new(folder.file_name()?).join(rest);
                folder = folder.parent()?;
            }
        }
    };
    let name = real.join(rest).strip_prefix(copy.canonicalize().ok()?).ok()?.to_string_lossy().into_owned();
    (!name.contains('\n') && !name.starts_with(".git/")).then_some(name)
}

/// What is known of an agent that is not working.
fn resting(says: Option<Says>) -> String {
    match says {
        Some(Says::Ready) => "ready, and not in the project yet".into(),
        Some(waits) => waits.whole(),
        None => "stopped, and has not said whether it is done".into(),
    }
}

/// The last commit on each agent's branch that the project does not have yet. Runs git once.
fn last_commits(project: &Project) -> HashMap<String, String> {
    let ids = ["", "-2"].into_iter().flat_map(|end| AGENTS.iter().map(move |a| format!("refs/heads/{}", project.branch_of(&(a.to_lowercase() + end)))));
    let ids: Vec<String> = ids.collect();
    let mut args = vec!["for-each-ref", "--format=%(refname:lstrip=2)%09%(contents:subject)", "--no-merged=HEAD"];
    args.extend(ids.iter().map(String::as_str));
    let out = project.git(&args);
    let line = |l: &str| l.split_once('\t').map(|(agent, words)| (agent.to_owned(), words.chars().take(100).collect()));
    out.unwrap_or_default().lines().filter_map(line).collect()
}

/// What each of the others does now, as a line that only changes when that does.
fn doing(project: &Project, me: &str) -> Vec<String> {
    let commits = if project.git { last_commits(project) } else { HashMap::new() };
    let ids = ["", "-2"].into_iter().flat_map(|end| (0..4).map(move |i| (i, end)));
    let ids = ids.map(|(i, end)| (i, end, format!("{}{end}", AGENTS[i].to_lowercase()))).filter(|(.., id)| id != me);
    ids.filter_map(|(i, end, id)| {
        let session = project.session_of(&id);
        let note = |file: Result<PathBuf, String>| file.ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let busy = State::read(&note(keep::status_file(&session))).busy();
        let claims = note(keep::claims_file(&session)).lines().collect::<Vec<_>>().join(", ");
        let mut files: Vec<String> = read(&session).into_iter().filter(|f| !shared(f)).collect();
        if !busy && files.is_empty() {
            return None;
        }
        files.sort();
        let mut line = format!("- {}{end}: {}", agent::name(i), if busy { "working".into() } else { resting(says::of(project, &id)) });
        if !claims.is_empty() {
            line += &format!(" on \"{claims}\"");
        }
        if !files.is_empty() {
            let more = if files.len() > 8 { format!(" and {} more", files.len() - 8) } else { String::new() };
            line += &format!(". Changing {}{more}", files[..files.len().min(8)].join(", "));
            if let Some(words) = commits.get(&project.branch_of(&id)).filter(|w| !w.starts_with(claim::MESSAGE)) {
                line += &format!(". Last commit: {words}");
            }
        }
        Some(line)
    })
    .collect()
}

/// Has an agent hear everything again, because its conversation begins or was shortened.
fn forget_told(project: &Project, me: &str) {
    if let Ok(file) = keep::using_file(&project.session_of(me)) {
        for end in ["news", "both"] {
            let _ = std::fs::remove_file(file.with_extension(end));
        }
    }
    claim::forget_told(project, me);
}

/// What changed with the others since this agent last heard of them.
fn news(project: &Project, me: &str) -> Option<String> {
    let file = keep::using_file(&project.session_of(me)).ok()?.with_extension("news");
    let _lock = lock();
    let now = doing(project, me);
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let before: Vec<&str> = before.lines().collect();
    if now != before {
        let _ = std::fs::write(&file, now.iter().map(|l| format!("{l}\n")).collect::<String>());
    }
    let name = |line: &str| line.split_once(':').map(|(name, _)| name.to_owned()).unwrap_or_default();
    let mut lines: Vec<String> = now.iter().filter(|l| !before.contains(&l.as_str())).cloned().collect();
    let gone = before.iter().filter(|b| !now.iter().any(|n| name(n) == name(b)));
    lines.extend(gone.map(|b| format!("{}: nothing open any more", name(b))));
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The agents are called what the user calls them, also in here.
fn names(place: usize) {
    let Ok(file) = settings_path() else { return };
    let settings = look::Settings::load(&file).unwrap_or_default();
    editor::choose(settings.editor.clone());
    agent::visit(place);
    let teams = team::load(&file.with_file_name("agents")).0;
    let (key, own, _) = settings.agents_of(place);
    let Some(team) = teams.iter().find(|t| t.key == key) else { return };
    let own = own.all();
    let names = std::array::from_fn(|i| own[i].unwrap_or(&team.names[i]));
    if team::twice(&names).is_none() {
        let _ = agent::rename(place, names);
    }
}

fn place_file(set: &str) -> Option<PathBuf> {
    Some(keep::status_file(set).ok()?.with_extension("workspace"))
}

/// Has the hooks of this project's agents know in which workspace it is.
pub fn note_place(project: &Project) {
    if let Some(file) = place_file(&project.set()) {
        let _ = std::fs::write(file, project.workspace.to_string());
    }
}

/// This session's project and agent.
pub fn whose(copy: &Path) -> Option<(Project, String, usize)> {
    let session = std::env::var("SHPOOL_SESSION_NAME").ok()?;
    let i = Project::agent_of(&session)?;
    let mut project = Project::find(copy).ok()?.of_session(&session);
    let me = [AGENTS[i].to_lowercase(), format!("{}-2", AGENTS[i].to_lowercase())].into_iter().find(|a| project.session_of(a) == session)?;
    // Written when it was opened there.
    let note = place_file(&project.set_with(me.ends_with("-2")));
    project.workspace = note.and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|t| t.trim() == "1").into();
    Some((project, me, i))
}

/// What an agent is told once, when its session begins.
fn hello(project: &Project, me: &str, i: usize) -> String {
    let copy = if project.git { format!(" You work in your own copy of it, on the branch {}. Commit there after each finished step, without being asked, with a message that says what changed. Use that history to look back or undo.", project.branch_of(me)) } else { String::new() };
    let port = project.port(i, me.ends_with("-2"));
    let images = images::briefing(project.root()).map(|i| format!(" They saved these {i}. Look at those that fit your task.")).unwrap_or_default();
    let find = keep::images_script().map(|f| f.display().to_string()).unwrap_or_default();
    let images = format!(
        "\n- Reference images are pictures the person wants you to go by. They are saved as {}. \
         CATEGORY is what it is a reference for in this project. Tags say what is in the picture, so that it is found without opening it again.\n\
         - To save any you are asked to add, run {find} --add FILE CATEGORY/NAME \"robot, crane legs, rust\". It copies the picture there. Give more of these three after it if you have several.\n\
         - To find reference images, run {find} WORDS before you open any. {find} alone says which categories and tags there are.\n\
         - To change tags, run {find} --tag CATEGORY/NAME.png \"robot, crane legs, rust\". Do that for any without tags that you open anyway. \
         Use 3 to 8 short tags, and words already in use where they fit.{images}",
        images::belongs(project.root())
    );
    let accept = keep::accept_script().map(|f| f.display().to_string()).unwrap_or_default();
    let accept = if project.git {
        format!(
            "\n- When what the person asked you for is finished and tested, end with one short question: should it go into their project? After a yes, run {accept} \"what it does, in a few words\". \
             It merges your branch into theirs and pushes nothing. Run it only after a yes to that question from the person, each time. They have no button for it, so do not send them to one. \
             Do not ask about work that another agent gave you: that one collects it."
        )
    } else {
        String::new()
    };
    let show = keep::show_script().map(|f| f.display().to_string()).unwrap_or_default();
    let crew = crate::crew::script();
    let says = format!(
        "\n- When you stop, say how it stands, so that the others can plan. Once your work is finished, tested and committed: {crew} ready. \
         That ends a job another agent gave you, and lets others build on your branch. If you cannot go on until another agent did something: {crew} waits NAME \"for what\"."
    );
    format!(
        "You are {}, one of up to four agents that work on this project for one person, in AIDE.{copy}\n\
         - Servers: use the ports {port} to {} and no others, because the other agents run theirs too. $AIDE_PORT is the first.\n\
         - To show the person a file in their own editor: {show} FILE:LINE\n\
         - AIDE checks each edit, and refuses files that another agent is working on.\n\
         - Before and after everything you do, AIDE tells you what changed with the other agents.{says}{accept}{images}",
        agent::name(i),
        port + 4
    )
}

/// Reference images that came since the agent last heard of them.
fn new_images(project: &Project, me: &str) -> Option<String> {
    let file = keep::using_file(&project.session_of(me)).ok()?.with_extension("images");
    let now = images::Library::load(project.root()).files();
    let before = std::fs::read_to_string(&file).ok();
    let list = now.join("\n");
    if before.as_ref() != Some(&list) {
        let _ = std::fs::write(&file, &list);
    }
    let before = before?;
    let new: Vec<_> = now.into_iter().filter(|n| !before.lines().any(|b| b == n)).collect();
    let more = if new.len() > 20 { format!(" and {} more", new.len() - 20) } else { String::new() };
    (!new.is_empty()).then(|| format!("New reference images in {}: {}{more}\n", images::folder(project.root()).display(), new[..new.len().min(20)].join(", ")))
}

/// For an agent whose name is not the one it was told.
fn renamed(project: &Project, me: &str, i: usize) -> Option<String> {
    let file = keep::using_file(&project.session_of(me)).ok()?.with_extension("name");
    let (before, now) = (std::fs::read_to_string(&file).unwrap_or_default(), agent::name(i));
    if before != now {
        let _ = std::fs::write(&file, now);
    }
    let told = file.with_extension("branch");
    let on = project.branch_of(me);
    let was = std::fs::read_to_string(&told).unwrap_or_else(|_| format!("aide/{me}"));
    if was != on {
        let _ = std::fs::write(&told, &on);
    }
    let _ = sign(project, me, i);
    let name = (!before.is_empty() && before != now).then(|| format!("The person calls you {now} now, not {before}.\n"));
    let branch = (project.git && was != on).then(|| format!("Your branch is called {on} now, not {was}. Nothing else about it changed.\n"));
    Some(name.unwrap_or_default() + &branch.unwrap_or_default()).filter(|t| !t.is_empty())
}

/// Has the commands the agent runs sign commits with the name it has now. Its own surroundings are from when it started.
/// Returns the file that says so.
fn sign(project: &Project, me: &str, i: usize) -> Option<PathBuf> {
    let file = keep::using_file(&project.session_of(me)).ok()?.with_extension("sign");
    let lines: String = project.signed(i).iter().map(|(name, value)| format!("export {name}='{}'\n", value.replace('\'', "'\\''"))).collect();
    if std::fs::read_to_string(&file).ok().as_ref() != Some(&lines) {
        std::fs::write(&file, lines).ok()?;
    }
    Some(file)
}

/// Has Claude Code read that file before each command.
fn sign_commands(project: &Project, me: &str, i: usize) {
    let (Some(file), Some(script)) = (sign(project, me, i), std::env::var_os("CLAUDE_ENV_FILE")) else { return };
    let line = format!("if [ -r '{0}' ]; then . '{0}'; fi\n", file.display());
    if std::fs::read_to_string(&script).is_ok_and(|t| t.contains(&line)) {
        return;
    }
    if let Ok(mut script) = std::fs::OpenOptions::new().append(true).create(true).open(script) {
        let _ = std::io::Write::write_all(&mut script, line.as_bytes());
    }
}

/// Has this process use the names the user gave the agents.
pub fn know_names(copy: &Path) {
    if let Some((project, ..)) = whose(copy) {
        names(project.workspace);
    }
}

/// The same for the session this runs in.
pub fn briefing(copy: &Path) -> Option<String> {
    let (project, me, _) = whose(copy)?;
    names(project.workspace);
    says::goes_on(&project, &me);
    news(&project, &me).map(|n| format!("The other agents now, as far as it changed. Work elsewhere:\n{n}"))
}

/// Puts the work of the agent this runs for into the project. The user said yes to the agent.
fn accept(about: &str) -> Result<String, String> {
    let (mut project, me, i) = whose(Path::new(".")).ok_or("This works only for an agent in AIDE, in its own copy of the project.")?;
    names(project.workspace);
    project.second = me.ends_with("-2");
    if !project.git {
        return Ok("There is nothing to do: you work in the project itself.".into());
    }
    if !project.work(i)?.any() {
        return Ok("There is nothing new: all your work is in the project already.".into());
    }
    let about: String = about.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(100).collect();
    let about = if about.is_empty() { format!("work of {}", agent::name(i)) } else { about };
    let on = project.git(&["branch", "--show-current"])?;
    match project.accept(i, &about, claim::mode()) {
        Ok(()) => {
            let left = claim::of(&project, &me);
            let left = if left.is_empty() { String::new() } else { format!(" You still have \"{}\", because the roadmap does not say that it is finished.", left.join("\", \"")) };
            Ok(format!("Done. Your work is on the branch {on} of the project now. Nothing was pushed.{left}"))
        }
        Err(why) if why.contains("the same lines") => {
            Err(format!("Not yet, and nothing changed: your work changes the same lines as newer work in the project. Merge {on} into your branch, solve it, test it, and run this again. The person's yes still counts."))
        }
        Err(why) => Err(format!("Not done, and the project is as it was: {why}")),
    }
}

/// The parts of this program that Claude Code and agents run. None if this is not one of them.
pub fn run(args: &[String]) -> Option<i32> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        // Before an edit. 2 stops it.
        ["--using", copy] => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            let call: Value = serde_json::from_str(&text).unwrap_or_default();
            let input = &call["tool_input"];
            let copy = Path::new(copy);
            let file = input["file_path"].as_str().or(input["notebook_path"].as_str()).and_then(|f| within(copy, f));
            let (Some(file), Some((project, me, _))) = (file, whose(copy)) else { return Some(0) };
            // Without a claim this edit is refused anyway.
            if claim::lacks(copy, &project, &me) {
                return Some(0);
            }
            names(project.workspace);
            match begin(&project, &me, copy, &file) {
                Ok(()) => Some(0),
                Err(why) => {
                    eprintln!("{why}");
                    Some(2)
                }
            }
        }
        // Before and after each tool. Says nothing if nothing changed.
        ["--news", copy] => {
            let mut text = String::new();
            let _ = std::io::stdin().read_to_string(&mut text);
            let call: Value = serde_json::from_str(&text).unwrap_or_default();
            // Its helpers have no use for it.
            let found = whose(Path::new(copy));
            // Also those of its helpers, which work in its copy.
            let changed = call["hook_event_name"] != "PreToolUse" && call["tool_input"]["command"].as_str().is_some_and(|c| !claim::reads(c));
            if let Some((project, me, i)) = found.as_ref().filter(|(p, ..)| changed && p.git) {
                let mut project = project.clone();
                project.second = me.ends_with("-2");
                refresh(&project, *i, true);
            }
            if call["agent_id"].is_null() && let Some((project, me, i)) = found {
                names(project.workspace);
                let other = [renamed(&project, &me, i), new_images(&project, &me), clashes(&project, &me)].into_iter().flatten().collect::<String>();
                let news = news(&project, &me);
                let news = news.map(|n| format!("News from the other agents. Keep out of what they are changing, and build on what they finished:\n{n}"));
                if !other.is_empty() || news.is_some() {
                    let news = other + &news.unwrap_or_default();
                    println!("{}", json!({"hookSpecificOutput": {"hookEventName": call["hook_event_name"], "additionalContext": news}}));
                }
            }
            Some(0)
        }
        ["--hello", copy] => {
            if let Some((project, me, i)) = whose(Path::new(copy)) {
                names(project.workspace);
                forget_told(&project, &me);
                let _ = (renamed(&project, &me, i), new_images(&project, &me));
                sign_commands(&project, &me, i);
                println!("{}", hello(&project, &me, i));
            }
            Some(0)
        }
        ["--accept", ref about @ ..] => Some(match accept(&about.join(" ")) {
            Ok(done) => {
                println!("{done}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        }),
        ["--images", ref rest @ ..] => {
            let Some((project, me, _)) = whose(Path::new(".")) else {
                eprintln!("This works only for an agent in AIDE, in its own copy of the project.");
                return Some(1);
            };
            let library = images::Library::everywhere(&project.image_places());
            // Some repeat the flag before each picture.
            let rest: Vec<&str> = rest.iter().enumerate().filter(|(i, w)| *i == 0 || Some(*w) != rest.first() || !w.starts_with("--")).map(|(_, w)| *w).collect();
            let done = match &rest[..] {
                ["--add", all @ ..] => {
                    let _ = new_images(&project, &me);
                    let saved = images::save_all(project.root(), all);
                    // Its own are no news to it.
                    let _ = new_images(&project, &me);
                    saved.map(|saved| format!("Saved {}.", saved.join(", ")))
                }
                ["--tag", pairs @ ..] => images::tag_all(&library, pairs).map(|n| format!("Tagged {n}.")),
                [flag, ..] if flag.starts_with('-') => Err("Give words to look for, --add FILE CATEGORY/NAME TAGS, or --tag CATEGORY/NAME.png TAGS".into()),
                words => Ok(images::find(project.root(), &library, words)),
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
        // After each turn. Whatever goes wrong, the agent is not held up, and the next turn tries again.
        ["--save", copy] => {
            if let Some((mut project, me, i)) = whose(Path::new(copy)).filter(|(p, ..)| p.git) {
                names(project.workspace);
                // Its own copy, not that of the one with the same number in the first workspace.
                project.second = me.ends_with("-2");
                let _ = project.save_turn(i);
                // Now, because between turns nothing is about to use the old one.
                let _ = project.name_branch(i);
            }
            Some(0)
        }
        ["--show", ref file @ ..] if !file.is_empty() => {
            names(0);
            let text = file.join(" ");
            let found = terminal::find_file(&text, Path::new(".")).ok_or(format!("There is no file {text}"));
            Some(match found.and_then(|(file, line)| editor::open(&file, line)) {
                Ok(()) => 0,
                Err(why) => {
                    eprintln!("{why}");
                    1
                }
            })
        }
        _ => None,
    }
}

/// The file that `open NAME` means: a path, or a name that only one file has. Slow: runs git.
pub fn find(folder: &Path, text: &str) -> Result<(PathBuf, Option<u32>), String> {
    if let Some(found) = terminal::find_file(text, folder) {
        return Ok(found);
    }
    let (name, line) = match text.split_once(':') {
        Some((name, line)) => (name, line.split(':').next().and_then(|n| n.parse().ok())),
        None => (text, None),
    };
    let all = Project::git_in(folder, &["-c", "core.quotePath=false", "ls-files", "--cached", "--others", "--exclude-standard"]).unwrap_or_default();
    let end = format!("/{}", name.to_lowercase());
    let found: Vec<&str> = all.lines().filter(|f| format!("/{}", f.to_lowercase()).ends_with(&end)).collect();
    match found[..] {
        [one] => Ok((folder.join(one), line)),
        [] => Err(format!("There is no file {name}")),
        _ => Err(format!("Which one: {}{}", found[..found.len().min(4)].join(", "), if found.len() > 4 { " ..." } else { "" })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(files: &[&str]) -> Vec<String> {
        files.iter().map(|f| f.to_string()).collect()
    }

    #[test]
    fn overlaps_leave_out_documents() {
        let all = [list(&["a.rs", "DOCS/ROADMAP.md"]), list(&["b.rs"]), list(&["DOCS/ROADMAP.md", "a.rs", "b.rs"]), vec![]];
        let found: Vec<_> = overlaps(&all).into_iter().map(|o| (o.agents, o.files.join(" "))).collect();
        assert_eq!(found, [((0, 2), "a.rs".into()), ((1, 2), "b.rs".into())]);
        assert!(shared("game/DOCS/CHANGELOG.md") && !shared("README.md") && !shared("DOCS/a.rs"));
    }

    #[test]
    fn merged_work_stays_with_who_did_it() {
        let others = list(&["sam:Bravo", "sam:Charlie"]);
        // Alpha merged Bravo, and settled one file by hand.
        let log = "\0m a b\tsam:Alpha\n\nboth.rs\n\0b r\tsam:Bravo\n\nbravo.rs\nboth.rs\n\0a r\tsam:Alpha\n\nalpha.rs\n";
        let sorted = |log, me| {
            let mut files: Vec<_> = own(log, me, &others).into_iter().collect();
            files.sort_unstable();
            files
        };
        assert_eq!(sorted(log, "sam:Alpha"), ["alpha.rs", "both.rs"]);
        // Names nobody has any more: what was made on the branch counts, and what was merged does not.
        let old = log.replace("sam:", "old:");
        assert_eq!(sorted(&old, "sam:Alpha"), ["alpha.rs", "both.rs"]);
        // Moved forward to what Bravo did, without a merge.
        assert_eq!(sorted("\0b a\tsam:Bravo\n\nbravo.rs\n\0a r\tsam:Alpha\n\nalpha.rs\n", "sam:Alpha"), ["alpha.rs"]);
        assert!(own("", "sam:Alpha", &others).is_empty());
    }

    #[test]
    fn a_merge_under_way_is_not_the_agents_own() {
        let status = "M  merged.rs\n M own.rs\nUU both.rs\n?? new.rs\nR  a.rs -> \"b c.rs\"";
        assert_eq!(loose(status, || true), ["own.rs", "both.rs", "new.rs"]);
        assert_eq!(loose(status, || false), ["merged.rs", "own.rs", "both.rs", "new.rs", "b c.rs"]);
        assert_eq!(loose("M own.rs", || panic!("nothing is staged")), ["own.rs"]);
    }

    #[test]
    fn shared_changes_are_told_by_agent() {
        let of = |name: &str, file: &str| (name.to_owned(), file.to_owned());
        assert_eq!(both(&[]), None);
        let said = both(&[of("Bravo", "a.rs"), of("Bravo", "b.rs"), of("Delta", "a.rs")]).unwrap();
        assert!(said.contains("You and Bravo have both changed: a.rs, b.rs.") && said.contains("You and Delta have both changed: a.rs."));
    }

    #[test]
    fn lists_follow_git() {
        let old = list(&["gone.rs", "b.rs", "a.rs"]);
        let there = || list(&["a.rs", "b.rs", "sed.rs"]);
        assert_eq!(joined(&old, there(), false), ["sed.rs", "b.rs", "a.rs"]);
        assert_eq!(joined(&old, there(), true), ["sed.rs", "gone.rs", "b.rs", "a.rs"]);
    }

    #[test]
    fn names_are_seen_from_the_copy() {
        let copy = std::env::temp_dir().join(format!("aide-within-{}", std::process::id()));
        std::fs::create_dir_all(copy.join("src")).unwrap();
        let file = |f: &str| within(&copy, f);
        assert_eq!(file(copy.join("src/new.rs").to_str().unwrap()).as_deref(), Some("src/new.rs"));
        assert_eq!(file("a/b/c.rs").as_deref(), Some("a/b/c.rs"));
        assert_eq!(file("src/../../other/x"), None);
        assert_eq!(file("/etc/passwd"), None);
        std::fs::remove_dir_all(&copy).unwrap();
    }
}
