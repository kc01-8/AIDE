//! Keeps a program running while the window is closed, by running it inside shpool.

use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The default restore engine loses styles, links and special keys on reconnecting.
const SETTINGS: &str = r#"session_restore_mode = { lines = 5000 }
session_restore_engine = "vterm"
output_spool_lines = 20000
prompt_prefix = ""
forward_env = true
"#;

/// Left on an empty prompt would otherwise open the list of all agents, and move this one there.
const CLAUDE_SETTINGS: &str = r#"{"disableAgentView":true}"#;

/// cargo installs into a folder that is often not on the PATH.
fn find() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let cargo = std::env::home_dir().map(|h| h.join(".cargo/bin"));
    std::env::split_paths(&path).chain(cargo).map(|p| p.join("shpool")).find(|p| p.is_file())
}

/// Whether `shpool list` names this session.
fn lists(output: &str, name: &str) -> bool {
    output.lines().skip(1).any(|l| l.split('\t').next().is_some_and(|n| n.trim() == name))
}

fn quoted(words: &[String]) -> String {
    let quote = |w: &String| format!("'{}'", w.replace('\'', r"'\''"));
    words.iter().map(quote).collect::<Vec<_>>().join(" ")
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// The command that opens session `name`: the running one if there is one, or a new one with `program`.
pub fn command(name: &str, program: Vec<String>, folder: Option<&Path>) -> Result<Vec<String>, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(plain) {
        return Err("--keep needs a name of letters, digits, - and _".into());
    }
    let shpool = find().ok_or("--keep needs shpool: cargo install shpool")?;
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("XDG_RUNTIME_DIR is not set")?.join("aide");
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => {
            return Err(format!("could not create {}: {e}", dir.display()));
        }
        _ => {}
    }
    let settings = dir.join("shpool.toml");
    write(&settings, SETTINGS)?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut out =
        vec![text(&shpool), "--socket".into(), text(&dir.join("shpool.socket")), "--config-file".into(), text(&settings)];

    // Attaching to a name that is gone would start a plain shell, so look first.
    let list = Command::new(&out[0])
        .args(&out[1..])
        .args(["--no-daemonize", "list"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run shpool: {e}"))?;
    if lists(&String::from_utf8_lossy(&list.stdout), name) {
        out.extend(["--no-daemonize", "attach", "--force", name].map(String::from));
        return Ok(out);
    }

    let program = if program.is_empty() {
        // In a file, because shpool reads {...} in a command as its own placeholder.
        let settings = dir.join("claude.json");
        write(&settings, CLAUDE_SETTINGS)?;
        vec!["claude".into(), "--settings".into(), text(&settings)]
    } else {
        program
    };
    if program.iter().any(|w| w.contains(['{', '}'])) {
        return Err("--keep cannot pass { or } to a program; put them in a file".into());
    }
    let folder = std::path::absolute(folder.unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    out.extend(["--daemonize", "attach", "--dir"].map(String::from));
    out.extend([text(&folder), "--cmd".into(), quoted(&program), name.into()]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_the_exact_session() {
        let output = "NAME\tSTATUS\nalpha  \tattached\nbravo-2\tdisconnected\n";
        assert!(lists(output, "alpha") && lists(output, "bravo-2"));
        assert!(!lists(output, "bravo") && !lists(output, "NAME") && !lists("", "alpha"));
    }

    #[test]
    fn refuses_names_shpool_would_change() {
        for name in ["", "a b", "{x}", "../a"] {
            assert!(command(name, Vec::new(), None).is_err(), "{name}");
        }
    }

    #[test]
    fn quotes_survive() {
        assert_eq!(quoted(&["sh".into(), "it's".into()]), r"'sh' 'it'\''s'");
    }
}
