//! Keeps a program running while the window is closed, by running it inside shpool.

use serde_json::json;
use crate::path;
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// The default restore engine loses styles, links and special keys on reconnecting.
const SETTINGS: &str = r#"session_restore_mode = { lines = 5000 }
session_restore_engine = "vterm"
output_spool_lines = 20000
prompt_prefix = ""
forward_env = true
"#;

/// Which word each Claude Code event leaves in the session's status file. The last one counts.
const EVENTS: [(&str, &str, &str); 11] = [
    ("SessionStart", "", "ready"),
    ("UserPromptSubmit", "", "working"),
    ("PreToolUse", "AskUserQuestion|ExitPlanMode", "waiting"),
    ("PermissionRequest", "", "waiting"),
    ("Notification", "permission_prompt|elicitation_dialog|elicitation_url_dialog", "waiting"),
    ("PostToolUse", "", "working"),
    ("PostToolUseFailure", "", "working"),
    ("Stop", "", "finished"),
    ("StopFailure", "", "finished"),
    ("Interrupt", "", "ready"),
    ("SessionEnd", "", "ended"),
];

/// Stands in for the status line: keeps the numbers for the app and prints nothing. `$1` is where
/// they go, and `$2` the same for the whole account, which only some of them say anything about.
const USAGE: &str = r#"in=$(cat)
save() { printf %s "$in" > "$1.$$" && mv -f "$1.$$" "$1"; }
save "$1"
case $in in *'"rate_limits"'*) save "$2" ;; esac
exit 0
"#;

/// The user's add-ons that change how Claude Code looks, out of what `claude plugin list --json`
/// says. Add-ons that only bring skills, commands or tools are left alone. `has_mod` says whether the
/// one in a folder contains code for the interface.
fn interface_addons(list: &str, has_mod: impl Fn(&Path) -> bool) -> Vec<String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(list).unwrap_or_default();
    let changes = |addon: &&serde_json::Value| {
        let folder = ["readFromFolder", "installPath"].iter().find_map(|k| addon[k].as_str());
        let built_in = matches!(addon["category"].as_str(), Some("interface" | "notices"));
        built_in || folder.is_some_and(|f| has_mod(Path::new(f)))
    };
    let names = list.iter().filter(changes).filter_map(|a| a["id"].as_str());
    // The pet that comes with Claude Code is on this list only while it is out.
    names.chain(["cc-plugin-buddy@builtin"]).map(str::to_owned).collect()
}

/// Such code is always named as a "modules" entry, in the hooks or in the add-on's description.
fn has_mod(folder: &Path) -> bool {
    let files = ["hooks", ".claude-plugin"].map(|d| std::fs::read_dir(folder.join(d)));
    let mut files = files.into_iter().flatten().flatten().flatten().map(|f| f.path());
    files.any(|f| {
        f.extension().is_some_and(|e| e == "json")
            && std::fs::read_to_string(f).is_ok_and(|t| t.contains("\"modules\""))
    })
}

/// Asked once, since it takes half a second.
fn addons(folder: &Path) -> &'static Addons {
    static ADDONS: OnceLock<Addons> = OnceLock::new();
    ADDONS.get_or_init(|| {
        let list = path::command("claude")
            .args(["plugin", "list", "--json"])
            .current_dir(folder)
            .stdin(Stdio::null())
            .output();
        let list = list.map(|o| o.stdout).unwrap_or_default();
        let list = String::from_utf8_lossy(&list);
        Addons { off: interface_addons(&list, has_mod), on: enabled(&list) }
    })
}

struct Addons {
    /// Switched off in our sessions.
    off: Vec<String>,
    /// All that the user has and uses.
    on: Vec<String>,
}

/// The names of the plugins in use, without where they come from.
fn enabled(list: &str) -> Vec<String> {
    let list: serde_json::Value = serde_json::from_str(list).unwrap_or_default();
    let used = list.as_array().into_iter().flatten().filter(|p| p["enabled"] == true);
    used.filter_map(|p| Some(p["id"].as_str()?.split('@').next()?.to_owned())).collect()
}

/// Settings for one Claude Code session. Hooks here add to the user's own; the rest replaces them.
/// The user's files stay as they are, and so do their sessions elsewhere.
///
/// Left on an empty prompt would otherwise open the list of all agents, and move this one there.
fn claude_settings(status: &Path, usage: &[String], off: &[String], claims: Option<&Asks>, reads: Option<&Path>) -> String {
    let mut hooks: serde_json::Map<_, _> = EVENTS
        .iter()
        .map(|(event, only, word)| {
            let command = format!("echo {word} > {}", quoted(&[text(status)]));
            let hook = json!({"type": "command", "command": command});
            (event.to_string(), json!([{"matcher": only, "hooks": [hook]}]))
        })
        .collect();
    let (mut rules, mut outside) = (json!({}), json!({}));
    if let Some(asks) = claims {
        let mut add = |event: &str, only: &str, hook| {
            if let Some(all) = hooks.get_mut(event).and_then(|h| h.as_array_mut()) {
                all.push(json!({"matcher": only, "hooks": [hook]}));
            }
        };
        // If it cannot run, the tool must not either.
        add("PreToolUse", "", json!({"type": "command", "command": asks.before_tool, "timeout": 20, "onFailure": "block"}));
        add("PreToolUse", "Edit|Write|MultiEdit|NotebookEdit", json!({"type": "command", "command": asks.before_edit, "timeout": 20}));
        // What the others did meanwhile, before and after everything it does.
        for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
            add(event, "", json!({"type": "command", "command": asks.around_tool, "timeout": 10}));
        }
        add("UserPromptSubmit", "", json!({"type": "command", "command": asks.with_prompt, "timeout": 20}));
        add("SessionStart", "", json!({"type": "command", "command": asks.at_start, "timeout": 20}));
        add("Stop", "", json!({"type": "command", "command": asks.at_end, "timeout": 60}));
        let scripts = scripts();
        // Also without anything after it.
        let read = reads.map(|folder| format!("Read(/{}/**)", text(folder)));
        let may = scripts.iter().flat_map(|s| [format!("Bash({s})"), format!("Bash({s} *)")]).chain(read).collect::<Vec<_>>();
        rules = json!({"allow": may});
        outside = json!({"excludedCommands": scripts.iter().flat_map(|s| [s.clone(), format!("{s} *")]).collect::<Vec<_>>()});
    }
    let off: serde_json::Map<_, _> = off.iter().map(|name| (name.clone(), json!(false))).collect();
    json!({
        // Has it mark its links, so that one it breaks over two lines still opens as a whole.
        "env": {"FORCE_HYPERLINK": "1"},
        "disableAgentView": true,
        "spinnerTipsEnabled": false,
        "enabledPlugins": off,
        "statusLine": {"type": "command", "command": quoted(usage)},
        "hooks": hooks,
        "permissions": rules,
        "sandbox": outside,
    })
    .to_string()
}

/// Where the last usage of session `name` is, in the form Claude Code gives to status lines.
pub fn usage_file(name: &str) -> Result<PathBuf, String> {
    Ok(place()?.join(format!("{name}.usage")))
}

/// The same from whichever session last heard about the account's limits. Outlives a restart, because
/// Claude Code says nothing about them until a session has had its first answer.
pub fn account_file() -> Result<PathBuf, String> {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|d| d.is_absolute());
    let state = state.or_else(|| Some(std::env::home_dir()?.join(".local/state")));
    let dir = state.ok_or("could not find your home folder")?.join("aide");
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    Ok(dir.join("account.json"))
}

/// The file whose one word says what Claude Code is doing in session `name`. It is missing for
/// other programs, and until Claude Code has started.
pub fn status_file(name: &str) -> Result<PathBuf, String> {
    Ok(place()?.join(format!("{name}.status")))
}

/// The titles of what session `name` has claimed, one per line. Empty or missing without any.
pub fn claims_file(name: &str) -> Result<PathBuf, String> {
    Ok(place()?.join(format!("{name}.claims")))
}

/// The files session `name` is changing, one per line, the last one at the end.
pub fn using_file(name: &str) -> Result<PathBuf, String> {
    Ok(place()?.join(format!("{name}.files")))
}

/// What agents run to show the user a file in their editor.
pub fn show_script() -> Result<PathBuf, String> {
    Ok(place()?.join("show"))
}

/// What agents run to claim something. Short, and always at the same place.
pub fn claim_script() -> Result<PathBuf, String> {
    Ok(place()?.join("claim"))
}

/// What agents run to put their work into the project, once the user said yes.
pub fn accept_script() -> Result<PathBuf, String> {
    Ok(place()?.join("accept"))
}

/// What agents run to find reference images by their tags, and to tag them.
pub fn images_script() -> Result<PathBuf, String> {
    Ok(place()?.join("images"))
}

/// All commands for agents. They may run these without asking the user.
pub fn scripts() -> Vec<String> {
    [claim_script(), crew_script(), show_script(), accept_script(), images_script()].into_iter().flatten().map(|s| text(&s)).collect()
}

/// What the agent that leads runs to work with the others.
pub fn crew_script() -> Result<PathBuf, String> {
    Ok(place()?.join("crew"))
}

/// A short command for agents that runs this program with `flag`.
fn shortcut(script: &Path, app: &str, flag: &str) -> Result<(), String> {
    write(script, &format!("#!/bin/sh\nexec {} {flag} \"$@\"\n", quoted(&[app.to_owned()])))?;
    let may_run = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(script, may_run).map_err(|e| format!("could not change {}: {e}", script.display()))
}

/// The commands that Claude Code runs before each tool and with each message, for an agent in `copy`.
/// `app` is the program that answers. Once there is a claim, nothing is run but the shell.
fn claims(name: &str, copy: &Path, app: &Path) -> Result<Asks, String> {
    let app = text(app);
    shortcut(&claim_script()?, &app, "--claim")?;
    shortcut(&crew_script()?, &app, "--crew")?;
    shortcut(&show_script()?, &app, "--show")?;
    shortcut(&accept_script()?, &app, "--accept")?;
    shortcut(&images_script()?, &app, "--images")?;
    let ask = |flag: &str| quoted(&[app.clone(), flag.into(), text(copy)]);
    let known = quoted(&[text(&claims_file(name)?)]);
    Ok(Asks {
        before_tool: format!("[ -s {known} ] || exec {}", ask("--guard")),
        before_edit: ask("--using"),
        around_tool: ask("--news"),
        with_prompt: ask("--brief"),
        at_start: ask("--hello"),
        at_end: ask("--save"),
    })
}

/// Commands that Claude Code runs, which this program answers.
struct Asks {
    before_tool: String,
    before_edit: String,
    around_tool: String,
    with_prompt: String,
    at_start: String,
    /// When it is done with what it was told.
    at_end: String,
}

/// This program's file, also after a new version took its place.
fn app() -> Result<PathBuf, String> {
    let app = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = text(&app);
    Ok(name.strip_suffix(" (deleted)").map_or(app, PathBuf::from))
}

/// The one packaged with AIDE goes first.
fn find() -> Option<PathBuf> {
    let ours = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.parent()?.join("lib/aide")));
    ours.map(|p| p.join("shpool")).filter(|p| p.is_file()).or_else(|| path::find("shpool"))
}

/// The names in the output of `shpool list`.
fn names(output: &str) -> Vec<String> {
    let first = |l: &str| l.split('\t').next().map(|n| n.trim().to_owned());
    output.lines().skip(1).filter_map(first).filter(|n| !n.is_empty()).collect()
}

fn quoted(words: &[String]) -> String {
    let quote = |w: &String| format!("'{}'", w.replace('\'', r"'\''"));
    words.iter().map(quote).collect::<Vec<_>>().join(" ")
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Where the settings and the socket live: private, and gone after a restart, like the sessions.
fn place() -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
    let dir = PathBuf::from(dir).join("aide");
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => {
            Err(format!("could not create {}: {e}", dir.display()))
        }
        _ => Ok(dir),
    }
}

/// shpool with our settings, ready for its own arguments.
fn shpool() -> Result<Vec<String>, String> {
    let shpool = find().ok_or("keeping programs running needs shpool: cargo install shpool")?;
    let dir = place()?;
    let settings = dir.join("shpool.toml");
    write(&settings, SETTINGS)?;
    let socket = text(&dir.join("shpool.socket"));
    Ok(vec![text(&shpool), "--socket".into(), socket, "--config-file".into(), text(&settings)])
}

/// The sessions running now. Also starts shpool's background process, so that several sessions
/// opened at once do not each start one.
pub fn running() -> Result<Vec<String>, String> {
    let shpool = shpool()?;
    let list = Command::new(&shpool[0])
        .args(&shpool[1..])
        .args(["--daemonize", "list"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run shpool: {e}"))?;
    if !list.status.success() {
        return Err(format!("shpool: {}", String::from_utf8_lossy(&list.stderr).trim()));
    }
    Ok(names(&String::from_utf8_lossy(&list.stdout)))
}

/// Ends the sessions that `ours` picks and what runs in them, and shpool too if none is left.
pub fn end(ours: impl Fn(&str) -> bool) -> Result<(), String> {
    let socket = place()?.join("shpool.socket");
    // Nothing runs without it, and asking would start it.
    let Ok(there) = std::os::unix::net::UnixStream::connect(&socket) else { return Ok(()) };
    let shpool = shpool()?;
    let (end, stay): (Vec<_>, Vec<_>) = running()?.into_iter().partition(|name| ours(name));
    let daemon = other_end(&there);
    // All at once. shpool ends one after the other, and gives each half a second before it kills it.
    let mut left = daemon.map(|d| programs(d, &end)).unwrap_or_default();
    for &program in &left {
        // Safe: it only sends a signal, to a program that shpool started for one of these sessions.
        unsafe { libc::kill(program, libc::SIGHUP) };
    }
    let began = std::time::Instant::now();
    while !left.is_empty() && began.elapsed() < PATIENCE {
        std::thread::sleep(std::time::Duration::from_millis(20));
        let now = daemon.map(|d| programs(d, &end)).unwrap_or_default();
        left.retain(|p| now.contains(p));
    }
    if !end.is_empty() && !(stay.is_empty() && left.is_empty()) {
        let out = Command::new(&shpool[0]).args(&shpool[1..]).arg("kill").args(&end).stdin(Stdio::null()).output();
        let out = out.map_err(|e| format!("could not run shpool: {e}"))?;
        if !out.status.success() {
            return Err(format!("shpool: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
    }
    if stay.is_empty() && let Some(daemon) = daemon {
        // Safe: it only sends a signal, to the process that answers on our own socket.
        unsafe { libc::kill(daemon, libc::SIGTERM) };
    }
    Ok(())
}

/// How long programs get to close by themselves.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(3);

/// The running programs that `daemon` started for these sessions.
fn programs(daemon: i32, sessions: &[String]) -> Vec<i32> {
    let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let all = all.filter_map(|f| f.file_name().to_str()?.parse::<i32>().ok());
    all.filter(|pid| {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        // After the name, which can have spaces and brackets: the state and the parent.
        let mut parts = stat.rsplit(')').next().unwrap_or_default().split_whitespace();
        let runs = parts.next().is_some_and(|state| state != "Z");
        if !runs || parts.next() != Some(&daemon.to_string()) {
            return false;
        }
        let vars = std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        let name = vars.split(|b| *b == 0).find_map(|v| v.strip_prefix(b"SHPOOL_SESSION_NAME="));
        name.is_some_and(|name| sessions.iter().any(|s| s.as_bytes() == name))
    })
    .collect()
}

/// The process at the other end of a socket.
fn other_end(socket: &std::os::unix::net::UnixStream) -> Option<i32> {
    use std::os::fd::AsRawFd;
    let mut who = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    // Safe: `who` is as large as `size` says, and lives until the call is over.
    let done = unsafe { libc::getsockopt(socket.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut who).cast(), &mut size) };
    (done == 0 && who.pid > 1).then_some(who.pid)
}

/// The command that opens session `name`: the running one if there is one, or a new one with
/// `program`, or Claude Code if that is empty.
///
/// `ours` is a plugin by name and folder, which goes along when the user does not have it. `first` is
/// a shell script that runs in the session before the program, and gets that as its arguments. `reads` is a
/// folder that Claude Code may read without asking.
pub fn command(
    name: &str,
    program: Vec<String>,
    folder: Option<&Path>,
    ours: Option<(&str, &Path)>,
    first: Option<&Path>,
    vars: &[(&str, String)],
    resume: Option<&str>,
    reads: Option<&Path>,
) -> Result<Vec<String>, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(plain) {
        return Err("a kept session needs a name of letters, digits, - and _".into());
    }
    let mut out = shpool()?;
    let running = running()?.iter().any(|n| n == name);
    if !running {
        // Left over from an earlier session of this name.
        let _ = std::fs::remove_file(status_file(name)?);
        let _ = std::fs::remove_file(usage_file(name)?);
        let _ = std::fs::remove_file(claims_file(name)?);
        let _ = std::fs::remove_file(using_file(name)?);
    }
    let program = if program.is_empty() {
        // In a file, because shpool reads {...} in a command as its own placeholder.
        let settings = place()?.join(format!("claude-{name}.json"));
        // A running session keeps the settings it was started with.
        if !running || !settings.exists() {
            let script = place()?.join("usage.sh");
            write(&script, USAGE)?;
            let usage = [
                "sh".into(),
                text(&script),
                text(&usage_file(name)?),
                text(&account_file()?),
            ];
            let off = &addons(folder.unwrap_or(Path::new("."))).off;
            // Only the app itself can answer them.
            let claims = match (ours, folder) {
                (Some(_), Some(copy)) => Some(claims(name, copy, &app()?)?),
                _ => None,
            };
            write(&settings, &claude_settings(&status_file(name)?, &usage, off, claims.as_ref(), reads))?;
        }
        if path::find("claude").is_none() {
            return Err("Claude Code was not found. Install it from code.claude.com, then open the agent again".into());
        }
        let mut claude = vec!["claude".into(), "--settings".into(), text(&settings)];
        if let Some((plugin, place)) = ours.filter(|_| !running)
            && !addons(folder.unwrap_or(Path::new("."))).on.iter().any(|on| on == plugin)
        {
            claude.extend(["--plugin-dir".into(), text(place)]);
        }
        if let Some(id) = resume.filter(|_| !running) {
            claude.extend(["--resume".into(), id.to_owned()]);
        }
        claude
    } else {
        program
    };
    let program = match first.filter(|_| !running) {
        Some(script) => ["sh".to_owned(), text(script)].into_iter().chain(program).collect(),
        None => program,
    };
    // shpool takes the PATH of /etc/environment where that has one, as on Ubuntu. Programs in the user's
    // home folder, often Claude Code itself, are not on it.
    let path = ("PATH", path::path().to_owned());
    let vars = std::iter::once(path).chain(vars.iter().cloned()).filter(|(_, value)| !value.contains(['{', '}']));
    let vars = vars.map(|(name, value)| format!("{name}={value}"));
    let program: Vec<String> = std::iter::once("env".into()).chain(vars).chain(program).collect();
    if program.iter().any(|w| w.contains(['{', '}'])) {
        return Err("a kept program cannot be given { or }; put them in a file".into());
    }
    let folder = std::path::absolute(folder.unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    // The program goes along even for a running session, which ignores it. One that ended a moment ago
    // can still be in the list, and shpool would start a plain shell in its place.
    out.extend(["--daemonize", "attach", "--force", "--dir"].map(String::from));
    out.extend([text(&folder), "--cmd".into(), quoted(&program), name.into()]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let output = "NAME\tSTATUS\nalpha  \tattached\nbravo-2\tdisconnected\n";
        assert_eq!(names(output), ["alpha", "bravo-2"]);
        assert!(names("NAME\tSTATUS\n").is_empty() && names("").is_empty());
    }

    #[test]
    fn refuses_names_shpool_would_change() {
        for name in ["", "a b", "{x}", "../a"] {
            assert!(command(name, Vec::new(), None, None, None, &[], None, None).is_err(), "{name}");
        }
    }

    #[test]
    fn claude_settings_cover_every_event() {
        let made = claude_settings(Path::new("/run/a b/it's.status"), &["sh".into(), "a b".into()], &["x@y".into()], None, None);
        let made: serde_json::Value = serde_json::from_str(&made).unwrap();
        let command = &made["hooks"]["PermissionRequest"][0]["hooks"][0]["command"];
        assert_eq!(command, r"echo waiting > '/run/a b/it'\''s.status'");
        assert!(EVENTS.iter().all(|(event, ..)| made["hooks"][event].is_array()));
        assert_eq!(made["statusLine"]["command"], "'sh' 'a b'");
        assert_eq!(made["enabledPlugins"]["x@y"], false);
    }

    #[test]
    fn only_addons_that_change_the_interface_are_off() {
        let list = r#"[{"id":"panel@a","installPath":"/mod"},{"id":"skills@a","installPath":"/plain"},
            {"id":"moved@a","installPath":"/plain","readFromFolder":"/mod"},
            {"id":"verbs@builtin","category":"interface"},{"id":"privacy@builtin","category":"security"}]"#;
        let off = interface_addons(list, |f| f == Path::new("/mod"));
        assert_eq!(off, ["panel@a", "moved@a", "verbs@builtin", "cc-plugin-buddy@builtin"]);
        assert_eq!(interface_addons("not json", |_| true).len(), 1);
        assert_eq!(enabled(r#"[{"id":"docs@a","enabled":true},{"id":"b@a","enabled":false}]"#), ["docs"]);
    }

    #[test]
    fn usage_is_kept_and_nothing_is_printed() {
        let dir = std::env::temp_dir().join(format!("terminal-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (one, all) = (dir.join("one"), dir.join("all"));
        let run = |input: &str| {
            let mut child = Command::new("sh")
                .args(["-c", USAGE, "sh", &text(&one), &text(&all)])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()).unwrap();
            assert!(child.wait_with_output().unwrap().stdout.is_empty());
        };
        let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
        let full = r#"{"rate_limits":{"five_hour":{"used_percentage":6}}}"#;
        run(full);
        run(r#"{"context_window":{}}"#);
        assert_eq!(read(&one), r#"{"context_window":{}}"#);
        assert_eq!(read(&all), full);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quotes_survive() {
        assert_eq!(quoted(&["sh".into(), "it's".into()]), r"'sh' 'it'\''s'");
    }
}
