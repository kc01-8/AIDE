//! The Git project being worked on, and each agent's own copy of it.

use crate::agent::{State, Work};
use crate::docs;
use crate::board;
use crate::claim;
use crate::{github, in_use};
use crate::usage::{Account, Session, Usage};
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use terminal::keep;

pub const AGENTS: [&str; 4] = ["Alpha", "Bravo", "Charlie", "Delta"];

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub name: String,
    root: PathBuf,
    /// Git's own folder, shared by the project and every copy.
    shared: PathBuf,
    /// Tells apart projects whose folders have the same name.
    id: String,
    /// The other workspace has this project too, so the agents here are four others.
    pub second: bool,
    /// Where it is open, which decides what its agents are called.
    pub workspace: usize,
    /// Without Git, or without a commit yet, there are no copies: all agents work in the folder itself,
    /// and there is nothing to accept.
    pub git: bool,
}

const ACCEPT: &str = "Accept ";

/// The line at the end of a merge that says which agent it was, because users rename them.
pub const TRAILER: &str = "Aide-Agent";

/// Whose work a merge brought in, by that line, or by the title of an older one.
pub fn accepted(title: &str, by: &str, second: bool) -> Option<usize> {
    let by = if by.is_empty() { title.strip_prefix(ACCEPT)?.split_once(':')?.0 } else { by };
    let by = if second { by.strip_suffix(SECOND)? } else { by };
    AGENTS.iter().position(|a| a.eq_ignore_ascii_case(by))
}

/// The title of such a merge, with what agent `i` is called now.
pub fn retitled(title: &str, i: usize, name: &str) -> Option<String> {
    let rest = title.strip_prefix(ACCEPT)?.strip_prefix(AGENTS[i])?.strip_prefix(": ")?;
    Some(format!("{ACCEPT}{name}: {rest}"))
}

/// Ends the names of the agents in the second workspace, where both have the same project.
const SECOND: &str = "-2";

fn git(folder: &Path, args: &[&str]) -> Result<String, String> {
    git_with(folder, args, &[])
}

fn git_with(folder: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
    let quiet = std::process::Stdio::null();
    let out = Command::new("git").arg("-C").arg(folder).args(args).envs(env.iter().copied()).stdin(quiet).output();
    let out = out.map_err(|e| format!("could not run git: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
}

/// The name of the user's account on this computer. Others see it on branches, claims and commits.
pub fn person() -> String {
    let clean = |name: String| name.chars().filter(|c| !c.is_control() && !"/:|".contains(*c)).collect::<String>().trim().to_owned();
    let known = ["USER", "LOGNAME"].into_iter().filter_map(|v| std::env::var(v).ok()).map(clean).find(|n| !n.is_empty());
    known.or_else(|| account().map(clean).filter(|n| !n.is_empty())).unwrap_or_else(|| "someone".into())
}

/// Who an agent's commits are by.
pub fn author(place: usize, i: usize) -> String {
    format!("{}:{}", person(), crate::agent::name_in(place, i))
}

/// The same from the system, for a start without the usual variables.
fn account() -> Option<String> {
    let (mut entry, mut found) = (unsafe { std::mem::zeroed::<libc::passwd>() }, std::ptr::null_mut());
    let mut room = vec![0 as libc::c_char; 16 * 1024];
    let failed = unsafe { libc::getpwuid_r(libc::getuid(), &mut entry, room.as_mut_ptr(), room.len(), &mut found) };
    if failed != 0 || found.is_null() || entry.pw_name.is_null() {
        return None;
    }
    // It points into `room`, which is still there.
    Some(unsafe { std::ffi::CStr::from_ptr(entry.pw_name) }.to_string_lossy().into_owned())
}

/// The first part of the user's branches.
pub fn branch_owner() -> String {
    branch_name(&person()).unwrap_or_else(|| "someone".into())
}

/// A name as one part of a branch. None if nothing is left of it.
fn branch_name(name: &str) -> Option<String> {
    let plain: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    Some(plain.split_whitespace().collect::<Vec<_>>().join("-")).filter(|n| !n.is_empty())
}

/// FNV-1a. It names folders on disk, so it must never change, which Rust's own hasher may.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

fn data() -> Result<PathBuf, String> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|d| d.is_absolute());
    let data = data.or_else(|| Some(std::env::home_dir()?.join(".local/share")));
    Ok(data.ok_or("could not find your home folder")?.join("aide"))
}

/// Why there is nothing to accept, discard or compare.
pub const SHARED: &str = "Without Git, agents work in the folder itself, so their changes are already in it";

/// Runs in the new copy before the agent does, where the user sees it. It stays for the next start unless
/// it went well.
fn write_setup(script: &Path, command: Option<&str>) -> Result<(), String> {
    let Some(command) = command.map(str::trim).filter(|c| !c.is_empty()) else {
        let _ = std::fs::remove_file(script);
        return Ok(());
    };
    let text = format!(
        "printf 'Setting up this copy of the project\\n\\n'\n(\n{command}\n)\nif [ $? = 0 ]; then rm -f \"$0\"; \
         else printf '\\nThe setup command failed, and runs again the next time. Going on in 5 seconds.\\n'; sleep 5; fi\nexec \"$@\"\n"
    );
    let made = script.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(script, text));
    made.map_err(|e| format!("could not write {}: {e}", script.display()))
}

impl Project {
    /// The project that `folder` belongs to, also from a subfolder or an agent's copy.
    pub fn find(folder: &Path) -> Result<Self, String> {
        if !folder.is_dir() {
            return Err(format!("{} is not a folder", folder.display()));
        }
        let found = git_with(folder, &["rev-parse", "--path-format=absolute", "--git-common-dir"], &[("LC_ALL", "C")]);
        let begun = || git(folder, &["rev-parse", "--verify", "HEAD"]).is_ok();
        let (root, shared, git) = match found {
            Ok(shared) if begun() => {
                let shared = PathBuf::from(shared);
                let root = shared.parent().filter(|_| shared.ends_with(".git")).unwrap_or(&shared).to_owned();
                (root, shared, true)
            }
            // Agents must not end up in the user's own files just because Git refuses to read them.
            Err(why) if why.contains("dubious ownership") => return Err(why),
            _ => {
                let root = folder.canonicalize().map_err(|e| format!("could not open {}: {e}", folder.display()))?;
                (root.clone(), root, false)
            }
        };
        let name = root.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
        // Other sessions than with Git, because those are in copies.
        let id = Self::id_of(&root, if git { "" } else { "/" });
        Ok(Self { name, root, shared, id, second: false, workspace: 0, git })
    }

    /// The same project as it is, or was, without Git.
    fn without_git(&self) -> Self {
        let plain = self.id.rsplit_once('-').map_or("project", |(name, _)| name);
        let id = format!("{plain}-{:08x}", hash(&format!("{}/", self.root.display())));
        Self { id, shared: self.root.clone(), git: false, ..self.clone() }
    }

    /// The same project the way it was open before: agents that still run in the folder itself stay
    /// there, although it has Git by now. Slow: runs shpool.
    pub fn continued(self) -> Self {
        if !self.git {
            return self;
        }
        let plain = self.without_git();
        let before = format!("{}-", plain.id);
        if keep::running().is_ok_and(|all| all.iter().any(|name| name.starts_with(&before))) { plain } else { self }
    }

    /// Agent `i` in the names of folders and sessions, which never change.
    pub fn agent(&self, i: usize) -> String {
        AGENTS[i].to_lowercase() + if self.second { SECOND } else { "" }
    }

    pub fn branch(&self, i: usize) -> String {
        self.branch_of(&self.agent(i))
    }

    /// The branch of the agent with that folder. Its name follows the agent's, because others see it, so it stands in a file.
    pub fn branch_of(&self, agent: &str) -> String {
        let known = self.branch_file(agent).and_then(|f| std::fs::read_to_string(f).ok());
        let known = known.map(|b| b.trim().to_owned()).filter(|b| b.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()));
        known.unwrap_or_else(|| format!("aide/{agent}"))
    }

    fn branch_file(&self, agent: &str) -> Option<PathBuf> {
        Some(self.copy_of(agent)?.with_extension("branch"))
    }

    /// Calls agent `i`'s branch what the user and the agent are called, as in `sam/alpha`. Only while the agent runs nothing. Slow: runs git.
    /// If another branch has that name, or the agent is on another one or in the middle of something, it stays.
    pub fn name_branch(&self, i: usize) -> Result<(), String> {
        let agent = self.agent(i);
        let name = branch_name(crate::agent::name_in(self.workspace, i)).unwrap_or_else(|| AGENTS[i].to_lowercase());
        let owner = branch_owner();
        let (now, new) = (self.branch_of(&agent), format!("{owner}/{name}{}", if self.second { SECOND } else { "" }));
        if !self.git || now == new {
            return Ok(());
        }
        let there = |branch: &str| git(&self.root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
        let copy = self.place(i)?;
        let on = if copy.join(".git").exists() { Some(git(&copy, &["branch", "--show-current"])?) } else { None };
        // It was called that already, and the file could not be written.
        let called = on.as_deref() == Some(new.as_str()) && !there(&now);
        // Git cannot have both `sam` and `sam/alpha`.
        if !called && (there(&owner) || there(&new) || on.is_some_and(|on| on != now)) {
            return Ok(());
        }
        let renamed = !called && there(&now);
        if renamed {
            git(&self.root, &["branch", "-m", &now, &new])?;
        }
        let file = self.branch_file(&agent).ok_or("could not find your home folder")?;
        let folder = file.parent().map_or(Ok(()), std::fs::create_dir_all);
        folder.and_then(|()| std::fs::write(&file, format!("{new}\n"))).map_err(|e| {
            if renamed {
                let _ = git(&self.root, &["branch", "-m", &new, &now]);
            }
            format!("could not write {}: {e}", file.display())
        })
    }

    fn session(&self, i: usize) -> String {
        self.session_of(&self.agent(i))
    }

    /// This project the way the session `name` has it, which may be from before it got Git.
    pub fn of_session(self, name: &str) -> Self {
        let plain = self.without_git();
        if self.git && name.starts_with(&format!("{}-", plain.id)) { plain } else { self }
    }

    /// The first of five ports for the servers of agent `i`. Below those that systems hand out themselves.
    pub fn port(&self, i: usize, second: bool) -> u32 {
        10000 + hash(&self.id) % 500 * 40 + (i as u32 + if second { 4 } else { 0 }) * 5
    }

    pub fn session_of(&self, agent: &str) -> String {
        format!("{}-{agent}", self.id)
    }

    /// Whose copy this is.
    pub fn agent_in(&self, copy: &Path) -> Option<String> {
        let copies = data().ok()?.join("worktrees").join(&self.id);
        let same = copies.canonicalize().ok()? == copy.parent()?.canonicalize().ok()?;
        copy.file_name().filter(|_| same).map(|n| n.to_string_lossy().into_owned())
    }

    /// The copy of an agent, by the last part of its branch.
    pub fn copy_of(&self, agent: &str) -> Option<PathBuf> {
        Some(data().ok()?.join("worktrees").join(&self.id).join(agent))
    }

    /// Git in the project itself.
    pub fn git(&self, args: &[&str]) -> Result<String, String> {
        git(&self.root, args)
    }

    pub fn git_with(&self, args: &[&str], env: &[(&str, &str)]) -> Result<String, String> {
        git_with(&self.root, args, env)
    }

    pub fn git_in(folder: &Path, args: &[&str]) -> Result<String, String> {
        git(folder, args)
    }

    pub fn shared(&self) -> &Path {
        &self.shared
    }

    /// The sets that a project in the folder `root` can have, with Git and without.
    pub fn sets(root: &Path) -> [String; 4] {
        let ids = ["", "/"].map(|end| Self::id_of(root, end));
        let more = ids.clone().map(|id| id + SECOND);
        let ([a, b], [c, d]) = (ids, more);
        [a, b, c, d]
    }

    fn id_of(root: &Path, end: &str) -> String {
        let name = root.file_name().map_or("project".into(), |n| n.to_string_lossy().into_owned());
        let plain = name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "-");
        format!("{plain}-{:08x}", hash(&format!("{}{end}", root.display())))
    }

    /// Names this project with this set of agents.
    pub fn set(&self) -> String {
        self.set_with(self.second)
    }

    pub fn set_with(&self, second: bool) -> String {
        format!("{}{}", self.id, if second { SECOND } else { "" })
    }

    /// The set that the session `name` belongs to, if it is one of an agent.
    pub fn set_of(name: &str) -> Option<String> {
        let (rest, second) = name.strip_suffix(SECOND).map_or((name, ""), |rest| (rest, SECOND));
        let (id, agent) = rest.rsplit_once('-')?;
        let (_, hash) = id.rsplit_once('-')?;
        let ours = AGENTS.iter().any(|a| a.eq_ignore_ascii_case(agent)) && hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        ours.then(|| format!("{id}{second}"))
    }

    /// Which of the four the session `name` is.
    pub fn agent_of(name: &str) -> Option<usize> {
        Self::set_of(name)?;
        let agent = name.strip_suffix(SECOND).unwrap_or(name).rsplit_once('-')?.1;
        AGENTS.iter().position(|a| a.eq_ignore_ascii_case(agent))
    }

    /// The records of agent `i`'s sessions so far, oldest first. `now` is the one it writes now, and is kept
    /// for later.
    pub fn records(&self, i: usize, now: &str) -> Vec<String> {
        let Ok(folder) = data().map(|d| d.join("records")) else { return Vec::new() };
        let read = |session: &str| std::fs::read_to_string(folder.join(session)).unwrap_or_default();
        // Also from when it worked in the folder itself.
        let own = read(&self.session(i));
        let before = if self.git { read(&self.without_git().session(i)) } else { String::new() };
        let mut all: Vec<String> = before.lines().chain(own.lines()).map(str::to_owned).collect();
        if now.is_empty() || all.iter().any(|r| r == now) {
            return all;
        }
        let mut new = vec![now.to_owned()];
        // Claude Code keeps the records of each folder together, in one named after its path. Nobody else
        // works in an agent's copy, so all of those are its own.
        let copy = self.session(i).replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let own_folder = Path::new(now).parent().filter(|f| self.git && f.to_string_lossy().ends_with(&copy));
        if all.is_empty() && let Some(folder) = own_folder {
            let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
            let files = files.filter(|f| f.extension().is_some_and(|e| e == "jsonl") && f != Path::new(now));
            let mut files: Vec<_> = files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).collect();
            files.sort();
            new.splice(0..0, files.into_iter().map(|(_, f)| f.to_string_lossy().into_owned()));
        }
        let text: String = own.lines().map(str::to_owned).chain(new.iter().cloned()).map(|l| l + "\n").collect();
        let _ = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(self.session(i)), text));
        all.extend(new);
        all
    }

    /// The conversation agent `i` had last, for Claude Code to go on with. One without an answer in it cannot
    /// be resumed.
    fn conversation(&self, i: usize) -> Option<String> {
        let files = self.records(i, "").into_iter().map(PathBuf::from);
        let mut files: Vec<_> = files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).collect();
        files.sort();
        let answered = |file: &PathBuf| {
            let lines = std::fs::File::open(file).map(|f| std::io::BufReader::new(f).lines());
            lines.is_ok_and(|mut l| l.any(|l| l.is_ok_and(|l| l.contains("\"type\":\"assistant\"") || l.contains("\"type\": \"assistant\""))))
        };
        let last = files.into_iter().rev().map(|f| f.1).find(answered)?;
        Some(last.file_stem()?.to_string_lossy().into_owned())
    }

    /// Keeps which agents are open for the next start.
    pub fn remember(&self, open: [bool; 4]) -> Result<(), String> {
        let file = data()?.join("open").join(self.set());
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/"))).map_err(|e| e.to_string())?;
        let names: Vec<_> = (0..4).filter(|&i| open[i]).map(|i| AGENTS[i].to_lowercase()).collect();
        std::fs::write(file, names.join(" ")).map_err(|e| e.to_string())
    }

    /// The agents that were open, if that was ever changed.
    pub fn remembered(&self) -> Option<Vec<usize>> {
        let text = std::fs::read_to_string(data().ok()?.join("open").join(self.set())).ok()?;
        let open: Vec<_> = (0..4).filter(|&i| text.split_whitespace().any(|w| AGENTS[i].eq_ignore_ascii_case(w))).collect();
        Some(open).filter(|open| !open.is_empty())
    }

    /// The agents still running from before. Slow: runs shpool.
    pub fn running(&self) -> Result<Vec<usize>, String> {
        let names = keep::running()?;
        Ok((0..4).filter(|&i| names.contains(&self.session(i))).collect())
    }

    /// The command that opens agent `i`, in its own copy of the project if it can have one. Slow: runs git and shpool.
    /// `setup` is a shell command for new copies, such as one that gets what the project needs.
    pub fn open(&self, i: usize, program: Vec<String>, setup: Option<&str>, resume: bool) -> Result<Vec<String>, String> {
        // One at a time: Git and shpool both dislike being set up twice at once.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let copy = self.place(i)?;
        let script = data()?.join("setup").join(format!("{}.sh", self.session(i)));
        // Not under an agent that still runs. That one does it after its turn.
        if self.git && !keep::running().is_ok_and(|all| all.contains(&self.session(i))) {
            let _ = self.name_branch(i);
        }
        if self.git && self.copy(&copy, &self.branch(i))? {
            self.bring(&copy);
            write_setup(&script, setup)?;
        }
        let docs = docs::plugin(&data()?)?;
        let mut vars = self.signed(i);
        vars.push(("AIDE_PORT", self.port(i, self.second).to_string()));
        keep::command(&self.session(i), program, Some(&copy), Some((docs::PLUGIN, &docs)), Some(script.as_path()).filter(|s| s.exists()), &vars, self.conversation(i).filter(|_| resume).as_deref(), Some(&crate::images::folder(&self.root)))
    }

    pub fn author(&self, i: usize) -> String {
        author(self.workspace, i)
    }

    /// Has what agent `i` commits say so, as in "Sam:Alpha". The address stays the user's.
    pub fn signed(&self, i: usize) -> Vec<(&'static str, String)> {
        // Without one, Git asks the user to say who they are, and that should not go missing.
        let own = git(&self.root, &["config", "user.name"]).unwrap_or_default();
        if own.is_empty() { Vec::new() } else { vec![("GIT_AUTHOR_NAME", self.author(i))] }
    }

    pub fn place(&self, i: usize) -> Result<PathBuf, String> {
        if !self.git {
            return Ok(self.root.clone());
        }
        let copies = data()?.join("worktrees");
        Ok(copies.join(&self.id).join(self.agent(i)))
    }

    /// Where the master prompt's Claude runs.
    pub fn master(&self) -> Result<PathBuf, String> {
        Ok(data()?.join("master").join(&self.id))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What each agent says it is doing. Cheap: reads four one-word files.
    pub fn states(&self) -> [State; 4] {
        std::array::from_fn(|i| {
            let file = keep::status_file(&self.session(i)).ok();
            let word = file.and_then(|f| std::fs::read_to_string(f).ok());
            word.map_or(State::Unknown, |w| State::read(&w))
        })
    }

    /// Where reference images can be: in the project, and in the agents' copies until their work is accepted.
    pub fn image_places(&self) -> Vec<PathBuf> {
        let copies = (0..4).filter(|_| self.git).filter_map(|i| self.place(i).ok());
        std::iter::once(self.root.clone()).chain(copies).collect()
    }

    /// Changes when the roadmap or the change log is saved, or a reference image comes or goes. Cheap.
    pub fn documents(&self) -> [Option<std::time::SystemTime>; 3] {
        let time = |name| std::fs::metadata(board::file(&self.root, name)).and_then(|m| m.modified()).ok();
        [time("ROADMAP.md"), time("CHANGELOG.md"), self.image_places().iter().filter_map(|p| crate::images::stamp(p)).max()]
    }

    /// What is used of the account and of each agent's context. Cheap: reads five small files.
    pub fn usage(&self) -> Usage {
        let read = |file: Result<PathBuf, String>| {
            file.ok().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
        };
        Usage {
            account: Account::parse(&read(keep::account_file())),
            sessions: std::array::from_fn(|i| Session::parse(&read(keep::usage_file(&self.session(i))))),
        }
    }

    /// Changes when any branch or tag moves. Cheap: Git replaces files here instead of changing
    /// them, so the folders' times are enough.
    pub fn stamp(&self) -> u64 {
        fn walk(folder: &Path, depth: usize, all: &mut u64) {
            let time = std::fs::metadata(folder).and_then(|m| m.modified()).ok();
            let time = time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            *all = all.wrapping_mul(31).wrapping_add(time.map_or(0, |t| t.as_nanos() as u64));
            if depth > 0 && let Ok(entries) = std::fs::read_dir(folder) {
                let folders = entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()));
                folders.for_each(|e| walk(&e.path(), depth - 1, all));
            }
        }
        let place = if self.git { self.shared.clone() } else { self.root.join(".git") };
        let mut all = 0;
        for (name, depth) in [("HEAD", 0), ("packed-refs", 0), ("reftable", 0), ("refs", 6)] {
            walk(&place.join(name), depth, &mut all);
        }
        all
    }

    /// What agent `i` has made that the project does not have. Slow: runs git.
    pub fn work(&self, i: usize) -> Result<Work, String> {
        if !self.git {
            return Ok(Work::default());
        }
        // A claim is not work yet.
        let own = format!("--grep=^{}", claim::MESSAGE);
        let commits = git(&self.root, &["rev-list", "--count", "--invert-grep", &own, &format!("HEAD..{}", self.branch(i))])?;
        // Without the lock, or this could get in the way of the agent's own git commands.
        let status = ["--no-optional-locks", "status", "--porcelain"];
        let files = git(&self.place(i)?, &status)?.lines().count();
        in_use::refresh(self, i, self.states()[i].busy());
        Ok(Work { commits: commits.parse().unwrap_or(0), files })
    }

    /// The command that shows agent `i`'s changes, also in files Git does not know yet.
    pub fn changes(&self, i: usize) -> Result<String, String> {
        if !self.git {
            return Err(SHARED.into());
        }
        let copy = self.place(i)?.to_string_lossy().into_owned();
        let base = git(&self.root, &["merge-base", "HEAD", &self.branch(i)])?;
        // In a scratch index, so that the agent's own one stays as it is.
        let script = r#"cd "$1" || exit
index=$(mktemp) && cp "$(git rev-parse --git-path index)" "$index"
trap 'rm -f "$index"' EXIT
export GIT_INDEX_FILE="$index"
git add -A 2>/dev/null
git -c core.quotePath=false diff --cached --no-color --no-ext-diff --no-textconv --src-prefix=a/ --dst-prefix=b/ "$2" | head -c 8000000"#;
        let out = Command::new("sh").args(["-c", script, "sh", &copy, &base]).stdin(std::process::Stdio::null()).output();
        let out = out.map_err(|e| format!("could not run git: {e}"))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Saves agent `i`'s work and merges it into the branch the project is on. Either all of it
    /// goes in, or the project stays exactly as it was. Nothing is pushed. Slow: runs git.
    pub fn accept(&self, i: usize, about: &str, claims: claim::Mode) -> Result<(), String> {
        if !self.git {
            return Err(SHARED.into());
        }
        let (branch, copy) = (self.branch(i), self.place(i)?);
        let name = crate::agent::name_in(self.workspace, i);
        let on = git(&self.root, &["branch", "--show-current"])?;
        if on.is_empty() {
            return Err("the project is not on a branch, so there is nowhere to add it".into());
        }
        if git(&self.root, &["rev-parse", "--verify", "MERGE_HEAD"]).is_ok() {
            return Err("the project is in the middle of a merge. Finish that first".into());
        }
        if let Some((who, title)) = claim::comes_first(self, i) {
            return Err(format!("it builds on {who}'s work on \"{title}\", which has to be accepted first"));
        }
        self.save_loose(i, about)?;
        let docs = self.docs_merge(copy.with_file_name("attributes"))?;
        let with = |args: &[&str]| git(&self.root, &[&["-c", &docs[0], "-c", &docs[1]], args].concat());
        // Tried out first without touching any file.
        if with(&["merge-tree", "--write-tree", "--name-only", "HEAD", &branch]).is_err() {
            return Err(format!(
                "it changes the same lines as newer work in the project. Send {name}: merge {on} into your branch"
            ));
        }
        let message = format!("{ACCEPT}{name}: {about}");
        let by = format!("{TRAILER}: {}", self.agent(i));
        if let Err(why) = with(&["merge", "-q", "--no-ff", "-m", &message, "-m", &by, &branch]) {
            // Only left over if one of the project's own hooks refused it.
            let _ = git(&self.root, &["merge", "--abort"]);
            return Err(why);
        }
        claim::accepted(self, &self.agent(i), claims);
        in_use::clear(self, &self.agent(i));
        github::forget(self, i);
        git(&copy, &["merge", "-q", "--ff-only", &on]).map(drop)
    }

    /// Merges a branch into an agent's copy, or leaves that as it was.
    pub fn merge_into(&self, copy: &Path, branch: &str) -> Result<(), String> {
        let docs = self.docs_merge(copy.with_file_name("attributes"))?;
        git(copy, &["-c", &docs[0], "-c", &docs[1], "merge", "-q", "--no-edit", branch]).map(drop).inspect_err(|_| {
            let _ = git(copy, &["merge", "--abort"]);
        })
    }

    /// The same after each turn, so that the history has every step. Not while a merge or the like is
    /// unfinished, or conflicts would be committed too.
    pub fn save_turn(&self, i: usize) -> Result<(), String> {
        let copy = self.place(i)?;
        let git_dir = PathBuf::from(git(&copy, &["rev-parse", "--absolute-git-dir"])?);
        let halfway = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "BISECT_LOG"];
        if halfway.iter().any(|f| git_dir.join(f).exists()) || git(&copy, &["branch", "--show-current"])? != self.branch(i) {
            return Ok(());
        }
        let files = git(&copy, &["-c", "core.quotePath=false", "status", "--porcelain", "--no-renames"])?;
        let names: Vec<&str> = files.lines().filter_map(|l| l.trim_start().split_once(' ')?.1.trim_matches([' ', '"', '/']).rsplit('/').next()).collect();
        let more = if names.len() > 3 { format!(" and {} more", names.len() - 3) } else { String::new() };
        let names = names[..names.len().min(3)].join(", ") + &more;
        // Not the user's own words: commits can end up where others read them.
        let me = self.agent(i);
        let title = claim::all(self).into_iter().find(|c| c.is_of(&me)).map(|c| c.title);
        self.save_loose(i, &title.map_or(names.clone(), |t| format!("{t} ({names})")))
    }

    /// Commits what the agent changed but did not commit itself.
    pub fn save_loose(&self, i: usize, about: &str) -> Result<(), String> {
        let copy = self.place(i)?;
        if git(&copy, &["status", "--porcelain"])?.is_empty() {
            return Ok(());
        }
        let name = crate::agent::name_in(self.workspace, i);
        git(&copy, &["add", "-A"])?;
        let signed = self.signed(i);
        let signed: Vec<_> = signed.iter().map(|(name, value)| (*name, value.as_str())).collect();
        git_with(&copy, &["commit", "-q", "-m", &format!("{name}: {about}")], &signed).map(drop)
    }

    /// The agent's work came into the project another way. Its copy starts again from there, and what it had is kept.
    pub fn renew(&self, i: usize, claims: claim::Mode) -> Result<(), String> {
        let copy = self.place(i)?;
        let target = git(&self.root, &["rev-parse", "HEAD"])?;
        claim::accepted(self, &self.agent(i), claims);
        in_use::clear(self, &self.agent(i));
        github::forget(self, i);
        git(&copy, &["update-ref", &self.kept(i), "HEAD"])?;
        git(&copy, &["reset", "-q", "--hard", &target]).map(drop)
    }

    /// A new ref for work that nothing else holds on to.
    fn kept(&self, i: usize) -> String {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        format!("refs/aide/discarded/{}-{}", self.agent(i), now.map_or(0, |t| t.as_secs()))
    }

    /// Git's settings for merging documents line by line, so that agents who each add an entry in the
    /// same place do not stand in each other's way. Only for the merges made here.
    fn docs_merge(&self, file: PathBuf) -> Result<[String; 2], String> {
        // Git reads one such file, so what the user has in theirs goes along, and wins.
        let own = git(&self.root, &["config", "--path", "--get", "core.attributesFile"]).ok().map(PathBuf::from);
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".config")));
        let own = own.or_else(|| Some(config?.join("git/attributes")));
        let own = own.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        std::fs::write(&file, format!("**/DOCS/*.md merge=aide-docs\n{own}")).map_err(|e| format!("could not write {}: {e}", file.display()))?;
        // Found by its process, because a new version may have replaced the file by now.
        let program = format!("/proc/{}/exe {} %O %A %B", std::process::id(), crate::merge::FLAG);
        Ok([format!("core.attributesFile={}", file.display()), format!("merge.aide-docs.driver={program}")])
    }

    /// Puts agent `i`'s copy back to where the project is. Returns the hidden ref that still holds
    /// what was there, in case it was a mistake. Slow: runs git.
    pub fn discard(&self, i: usize, claims: claim::Mode) -> Result<String, String> {
        if !self.git {
            return Err(SHARED.into());
        }
        let copy = self.place(i)?;
        let target = git(&self.root, &["rev-parse", "HEAD"])?;
        let kept = self.kept(i);
        if !git(&copy, &["status", "--porcelain"])?.is_empty() {
            git(&copy, &["add", "-A"])?;
            git(&copy, &["commit", "-q", "--no-verify", "-m", "Discarded in AIDE"])?;
        }
        git(&copy, &["update-ref", &kept, "HEAD"])?;
        git(&copy, &["reset", "-q", "--hard", &target])?;
        claim::discarded(self, &self.agent(i), claims);
        in_use::clear(self, &self.agent(i));
        github::forget(self, i);
        Ok(kept)
    }

    /// Copies files that Git ignores but the project needs: those in `.worktreeinclude`, which Claude Code
    /// reads too, or else `.env` files. What cannot be copied is left out.
    fn bring(&self, copy: &Path) {
        let list = self.root.join(".worktreeinclude");
        let which = if list.is_file() { format!("--exclude-from={}", list.display()) } else { "--exclude=.env*".into() };
        let files = |which: &str| git(&self.root, &["ls-files", "-z", "--others", "--ignored", which]).unwrap_or_default();
        let ignored = files("--exclude-standard");
        let ignored: std::collections::HashSet<&str> = ignored.split('\0').collect();
        for name in files(&which).split('\0').filter(|n| !n.is_empty() && ignored.contains(n)) {
            let (from, to) = (self.root.join(name), copy.join(name));
            if std::fs::symlink_metadata(&to).is_ok() || to.parent().is_none_or(|p| std::fs::create_dir_all(p).is_err()) {
                continue;
            }
            let _ = match std::fs::read_link(&from) {
                Ok(target) => std::os::unix::fs::symlink(target, &to),
                Err(_) => std::fs::copy(&from, &to).map(drop),
            };
        }
    }

    /// Makes the copy, or leaves the one that is there as it is. Says whether it is new.
    fn copy(&self, folder: &Path, branch: &str) -> Result<bool, String> {
        if folder.join(".git").exists() {
            return Ok(false);
        }
        let path = folder.to_str().ok_or("the folder for agents has a name that is not text")?;
        let known = git(&self.root, &["rev-parse", "--verify", &format!("refs/heads/{branch}")]);
        let made = if known.is_ok() {
            git(&self.root, &["worktree", "add", path, branch])
        } else {
            git(&self.root, &["worktree", "add", "-b", branch, path, "HEAD"])
        };
        made.map(|_| true).map_err(|e| format!("could not make a copy for the agent: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn repo(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("aide-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(dir.join("my app")).unwrap();
        Folder(dir)
    }

    fn commit(folder: &Path) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        git(folder, &[&who[..], &["commit", "-q", "--allow-empty", "-m", "one"]].concat()).unwrap();
    }

    #[test]
    fn copies_are_made_once_and_belong_to_the_same_project() {
        let dir = repo("copies");
        let root = dir.0.join("my app");
        let plain = Project::find(&root).unwrap();
        assert!(!plain.git && plain.root == root.canonicalize().unwrap());
        assert_eq!((plain.place(0).unwrap(), plain.place(3).unwrap()), (plain.root.clone(), plain.root.clone()));
        assert!(!plain.work(0).unwrap().any());
        std::fs::write(root.join("kept.txt"), "").unwrap();
        assert_eq!(plain.discard(0, claim::Mode::Off).unwrap_err(), SHARED);
        assert_eq!(plain.accept(0, "", claim::Mode::Off).unwrap_err(), SHARED);
        assert!(plain.changes(0).is_err() && root.join("kept.txt").exists());
        assert_eq!(crate::timeline::history::load(&plain, [true; 4]).unwrap().lanes, 5);
        std::fs::remove_file(root.join("kept.txt")).unwrap();
        git(&root, &["init", "-q"]).unwrap();
        assert!(!Project::find(&root).unwrap().git, "nothing to start copies from yet");
        let before = plain.stamp();
        commit(&root);
        // It was open without Git, and shows the history from now on.
        assert_ne!(plain.stamp(), before);
        let history = crate::timeline::history::load(&plain, [true; 4]).unwrap();
        assert!(history.commits.iter().all(|c| c.label != "Folder created") && history.lanes == 5);
        let project = Project::find(&root).unwrap();
        assert_eq!(project.name, "my app");
        assert!(project.session(0).starts_with("my-app-") && project.session(0).ends_with("-alpha"));
        assert_eq!(Project::set_of(&project.session(0)), Some(project.set()));
        let second = Project { second: true, ..project.clone() };
        assert_eq!(Project::set_of(&second.session(3)), Some(second.set()));
        assert_eq!((Project::agent_of(&project.session(1)), Project::agent_of(&second.session(3))), (Some(1), Some(3)));
        assert!(["alpha", "work-alpha", "my-app-12345678-x"].iter().all(|n| Project::set_of(n).is_none()));

        let copy = dir.0.join("alpha");
        project.copy(&copy, &project.branch(0)).unwrap();
        std::fs::write(copy.join("work"), "unsaved").unwrap();
        project.copy(&copy, &project.branch(0)).unwrap();
        assert!(copy.join("work").exists() && !root.join("work").exists());
        assert_eq!(git(&copy, &["branch", "--show-current"]).unwrap(), "aide/alpha");
        assert_eq!(Project::find(&copy).unwrap(), project);

        // The branch stays when the copy goes, and is picked up again.
        git(&root, &["worktree", "remove", "--force", copy.to_str().unwrap()]).unwrap();
        project.copy(&copy, &project.branch(0)).unwrap();
        assert!(copy.join(".git").exists());
    }

    /// A project with a copy for Alpha, outside the user's own data folder.
    fn with_alpha(name: &str) -> (Folder, Project, PathBuf) {
        let dir = repo(name);
        let root = dir.0.join("my app");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["config", "user.name", "t"],
            &["config", "user.email", "t@t"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(&root, args).unwrap();
        }
        std::fs::write(root.join("a"), "one\n").unwrap();
        git(&root, &["add", "a"]).unwrap();
        git(&root, &["commit", "-qm", "start"]).unwrap();
        let mut project = Project::find(&root).unwrap();
        // `place` joins this to the data folder; an absolute path replaces it.
        project.id = dir.0.join("copies").to_string_lossy().into_owned();
        let copy = project.place(0).unwrap();
        assert!(copy.starts_with(&dir.0));
        project.copy(&copy, &project.branch(0)).unwrap();
        (dir, project, copy)
    }

    #[test]
    fn accepting_brings_in_commits_and_loose_files() {
        let (_dir, project, copy) = with_alpha("accept");
        assert!(!project.work(0).unwrap().any());
        std::fs::write(copy.join("b"), "two").unwrap();
        git(&copy, &["add", "b"]).unwrap();
        git(&copy, &["commit", "-qm", "b"]).unwrap();
        std::fs::write(copy.join("c"), "three").unwrap();
        assert_eq!(project.work(0).unwrap(), Work { commits: 1, files: 1 });

        let before = project.stamp();
        // The user's own unsaved change is no obstacle, and stays.
        std::fs::write(project.root.join("a"), "mine").unwrap();
        project.accept(0, "two files", claim::Mode::Local).unwrap();
        assert_ne!(project.stamp(), before);
        assert!(project.root.join("b").exists() && project.root.join("c").exists());
        assert_eq!(std::fs::read_to_string(project.root.join("a")).unwrap(), "mine");
        assert_eq!(git(&project.root, &["log", "-1", "--format=%s"]).unwrap(), "Accept Alpha: two files");
        assert!(!project.work(0).unwrap().any());
    }

    #[test]
    fn accepted_work_is_known_by_its_agent_after_a_rename() {
        assert_eq!(accepted("Accept Alpha: prices", "", false), Some(0));
        assert_eq!(accepted("Accept Kim: prices", "bravo", false), Some(1));
        assert_eq!((accepted("Accept Mars: x", "charlie-2", true), accepted("Accept Mars: x", "charlie-2", false)), (Some(2), None));
        assert_eq!((accepted("Accept Kim: prices", "", false), accepted("Two (#12)", "", false)), (None, None));
        assert_eq!(retitled("Accept Alpha: a: b", 0, "Kim").as_deref(), Some("Accept Kim: a: b"));
    }

    #[test]
    fn a_conflict_leaves_the_project_alone() {
        let (_dir, project, copy) = with_alpha("conflict");
        std::fs::write(copy.join("a"), "theirs\n").unwrap();
        std::fs::write(project.root.join("a"), "ours\n").unwrap();
        git(&project.root, &["commit", "-qam", "ours"]).unwrap();
        let head = git(&project.root, &["rev-parse", "HEAD"]).unwrap();
        assert!(project.accept(0, "x", claim::Mode::Local).unwrap_err().contains("same lines"));
        assert_eq!(git(&project.root, &["rev-parse", "HEAD"]).unwrap(), head);
        assert_eq!(git(&project.root, &["status", "--porcelain"]).unwrap(), "");
        assert_eq!(std::fs::read_to_string(copy.join("a")).unwrap(), "theirs\n");
    }

    #[test]
    fn discarded_work_is_gone_but_can_be_found() {
        let (_dir, project, copy) = with_alpha("discard");
        std::fs::write(copy.join("a"), "changed").unwrap();
        std::fs::write(copy.join("new"), "new").unwrap();
        let kept = project.discard(0, claim::Mode::Local).unwrap();
        assert!(!project.work(0).unwrap().any() && !copy.join("new").exists());
        assert_eq!(std::fs::read_to_string(copy.join("a")).unwrap(), "one\n");
        assert_eq!(git(&copy, &["show", &format!("{kept}:new")]).unwrap(), "new");
    }

    #[test]
    fn names_on_disk_never_change() {
        assert_eq!(hash("/home/someone/project"), hash("/home/someone/project"));
        assert_eq!((hash(""), hash("a")), (0x811c_9dc5, 0xe40c_292c));
    }
}
