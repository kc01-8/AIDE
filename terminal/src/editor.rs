//! Opens files the way the user's desktop does: text in the default editor, pictures and the like in
//! their own programs. Never runs a file, whatever a program on the screen calls it.

use crate::path;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::RwLock;

/// The user's own choice, as a command. None for the desktop's default.
static OWN: RwLock<Option<String>> = RwLock::new(None);

pub fn choose(command: Option<String>) {
    *OWN.write().unwrap_or_else(|e| e.into_inner()) = command.filter(|c| !c.trim().is_empty());
}

/// What a program other than an editor may be given.
const SHOWN: [&str; 23] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "avif", "tif", "tiff", "pdf", "mp3", "ogg", "opus", "flac", "wav", "m4a", "mp4",
    "mkv", "webm", "mov", "avi", "psd",
];

/// Slow: asks the desktop.
pub fn open(file: &Path, line: Option<u32>) -> Result<(), String> {
    let name = file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned();
    let file = file.canonicalize().map_err(|e| format!("could not open {name}: {e}"))?;
    if file.is_dir() {
        return desktop(&file);
    }
    if !file.is_file() {
        return Err(format!("{name} is not a file"));
    }
    if is_text(&file) {
        return edit(&file, line);
    }
    let kind = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if SHOWN.contains(&kind.as_str()) { desktop(&file) } else { Err(format!("{name} is not a text file")) }
}

fn is_text(file: &Path) -> bool {
    let mut start = Vec::new();
    let read = std::fs::File::open(file).and_then(|f| f.take(8000).read_to_end(&mut start));
    read.is_ok() && !start.contains(&0)
}

fn desktop(file: &Path) -> Result<(), String> {
    run(vec!["xdg-open".into(), file.to_string_lossy().into_owned()])
}

fn edit(file: &Path, line: Option<u32>) -> Result<(), String> {
    let own = OWN.read().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(own) = own {
        return run(filled(&split(&own), file, line));
    }
    let answer = path::command("xdg-mime").args(["query", "default", "text/plain"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let id = answer.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let entry = entry(&id).ok_or("Your desktop has no default text editor. Choose one in its settings, or in Settings, Files")?;
    let (command, in_terminal) = started(&entry).ok_or(format!("could not read {id}"))?;
    let command = filled(&split(&command), file, line);
    if !in_terminal {
        return run(command);
    }
    let around = TERMINALS.iter().find(|t| path::find(t[0]).is_some()).ok_or("Your editor needs a terminal program, and none was found")?;
    run(around.iter().map(|w| w.to_string()).chain(command).collect())
}

/// Terminal programs, with what comes before a command.
const TERMINALS: [&[&str]; 9] = [
    &["xdg-terminal-exec"],
    &["konsole", "-e"],
    &["gnome-terminal", "--"],
    &["ptyxis", "--"],
    &["kitty"],
    &["foot"],
    &["alacritty", "-e"],
    &["xfce4-terminal", "-x"],
    &["xterm", "-e"],
];

fn run(command: Vec<String>) -> Result<(), String> {
    let (name, rest) = command.split_first().ok_or("The editor in the settings is empty")?;
    let mut command = path::command(name);
    let mut child = command
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not run {name}: {e}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The text of a program's description, by its name, such as "org.kde.kate.desktop".
fn entry(id: &str) -> Option<String> {
    if id.is_empty() || id.contains("..") {
        return None;
    }
    let home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".local/share")));
    let all = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let places = home.into_iter().chain(all.split(':').map(PathBuf::from));
    // One in a folder has that in its name.
    let names = [id.to_owned(), id.replacen('-', "/", 1)];
    places.flat_map(|p| names.each_ref().map(|n| p.join("applications").join(n))).find_map(|f| std::fs::read_to_string(f).ok())
}

/// Its command, and whether that needs a terminal.
fn started(entry: &str) -> Option<(String, bool)> {
    let lines = entry.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1);
    let own: Vec<&str> = lines.take_while(|l| !l.starts_with('[')).collect();
    let value = |key: &str| own.iter().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim()));
    Some((value("Exec")?.to_owned(), value("Terminal") == Some("true")))
}

/// The words of a command, with quotes and backslashes as a shell and a description both have them.
fn split(command: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None | Some('"'), '\\') => word.get_or_insert_default().extend(chars.next()),
            (None, _) if c.is_whitespace() => words.extend(word.take()),
            _ => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

/// Puts the file, and the line for editors known to take one, where the command wants it.
fn filled(command: &[String], file: &Path, line: Option<u32>) -> Vec<String> {
    let file = file.to_string_lossy().into_owned();
    let names = command.iter().take(3).filter_map(|w| Path::new(w).file_name()?.to_str());
    let with_line = line.and_then(|n| {
        names.into_iter().find_map(|name| match name {
            "kate" | "kwrite" => Some(vec!["-l".into(), n.to_string(), file.clone()]),
            "code" | "codium" | "vscodium" | "code-oss" | "cursor" | "windsurf" | "antigravity" => Some(vec!["-g".into(), format!("{file}:{n}")]),
            "zed" | "zeditor" | "subl" | "helix" | "hx" => Some(vec![format!("{file}:{n}")]),
            "vim" | "nvim" | "vi" | "nano" | "micro" | "emacs" | "emacsclient" | "gedit" | "gvim" => Some(vec![format!("+{n}"), file.clone()]),
            _ => None,
        })
    });
    let target = with_line.unwrap_or_else(|| vec![file]);
    let mut out = Vec::new();
    let mut put = false;
    for word in command {
        match word.as_str() {
            "%f" | "%F" | "%u" | "%U" if !put => {
                out.extend(target.iter().cloned());
                put = true;
            }
            w if w.len() == 2 && w.starts_with('%') && w != "%%" => {}
            w => out.push(w.replace("%%", "%")),
        }
    }
    if !put {
        out.extend(target);
    }
    out
}

/// Opens a web address in the user's browser.
pub fn browse(url: String) {
    std::thread::spawn(move || {
        if let Err(e) = Command::new("xdg-open").arg(&url).stdout(Stdio::null()).status() {
            eprintln!("could not run xdg-open: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(command: &str, line: Option<u32>) -> String {
        filled(&split(command), Path::new("/a b/x.rs"), line).join("|")
    }

    #[test]
    fn commands_get_the_file_and_the_line() {
        assert_eq!(with("kate -b %U", None), "kate|-b|/a b/x.rs");
        assert_eq!(with("/usr/bin/kate -b %U", Some(7)), "/usr/bin/kate|-b|-l|7|/a b/x.rs");
        assert_eq!(with("code --new-window %F", Some(7)), "code|--new-window|-g|/a b/x.rs:7");
        assert_eq!(with("env A=1 nvim %F", Some(7)), "env|A=1|nvim|+7|/a b/x.rs");
        assert_eq!(with("\"/opt/my editor/run\" --icon %i", Some(7)), "/opt/my editor/run|--icon|/a b/x.rs");
    }

    #[test]
    fn descriptions_say_how_to_start() {
        let text = "[Other]\nExec=no\n[Desktop Entry]\nName=X\nExec=vim %F\nTerminal=true\n[Desktop Action new]\nExec=other\n";
        assert_eq!(started(text), Some(("vim %F".into(), true)));
        assert_eq!(started("[Desktop Entry]\nName=X\n"), None);
        assert!(entry("../../etc/passwd").is_none());
    }

    #[test]
    fn only_text_and_pictures_are_opened() {
        let folder = std::env::temp_dir().join(format!("aide-editor-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("program");
        std::fs::write(&file, b"\x7fELF\0\0").unwrap();
        assert!(open(&file, None).unwrap_err().contains("not a text file"));
        assert!(open(&folder.join("none"), None).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
