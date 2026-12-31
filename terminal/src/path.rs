//! Where programs are found. A desktop's menu starts AIDE with a shorter PATH than a terminal has, so the
//! user's own shell is asked for the rest, once.

use std::io::{IsTerminal, Read};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Before the PATH in the shell's answer, because its start-up files may print things too.
const MARK: &str = "aide-path=";
const PATIENCE: Duration = Duration::from_secs(4);

/// The PATH for everything AIDE starts. The first call can take as long as the user's shell takes to start.
pub fn path() -> &'static str {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let own = std::env::var("PATH").unwrap_or_default();
        // In a terminal it is already the shell's.
        let shell = if std::io::stdin().is_terminal() { None } else { std::env::var("SHELL").ok().and_then(|s| ask(&s)) };
        let home = std::env::home_dir().unwrap_or_default();
        let usual = [".local/bin", ".cargo/bin"].map(|f| home.join(f).to_string_lossy().into_owned());
        joined(&own, shell.as_deref().unwrap_or_default(), &usual)
    })
}

/// The shell's order counts if it kept everything there was. Otherwise its places come after.
fn joined(own: &str, shell: &str, usual: &[String]) -> String {
    let places = |path: &str| -> Vec<String> { path.split(':').filter(|p| !p.is_empty()).map(str::to_owned).collect() };
    let (own, shell) = (places(own), places(shell));
    let order = if own.iter().all(|p| shell.contains(p)) { [shell, own] } else { [own, shell] };
    let mut all: Vec<String> = Vec::new();
    for place in order.into_iter().flatten().chain(usual.iter().cloned()) {
        if !all.contains(&place) {
            all.push(place);
        }
    }
    all.join(":")
}

fn ask(shell: &str) -> Option<String> {
    let mut command = Command::new(shell);
    command.args(["-l", "-i", "-c", &format!("printf '\\n{MARK}%s\\n' \"$PATH\"")]);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // Safe: setsid is allowed between fork and exec. Without it an interactive shell may take the terminal.
    unsafe { command.pre_exec(|| if libc::setsid() < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }) };
    let mut child = command.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let mut part = [0; 4096];
        // Something its start-up files left running can hold the pipe open, so the answer ends the reading.
        while let Ok(n @ 1..) = out.read(&mut part) {
            text.extend_from_slice(&part[..n]);
            if let Some(path) = answer(&String::from_utf8_lossy(&text)) {
                let _ = tx.send(path);
                return;
            }
        }
    });
    let found = rx.recv_timeout(PATIENCE).ok();
    let began = Instant::now();
    while found.is_some() && began.elapsed() < Duration::from_millis(200) && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = child.kill();
    let _ = child.wait();
    found
}

fn answer(text: &str) -> Option<String> {
    let (_, rest) = text.split_once(&format!("\n{MARK}"))?;
    Some(rest.split_once('\n')?.0.to_owned())
}

/// The file of the program `name`, if it is installed.
pub fn find(name: &str) -> Option<PathBuf> {
    std::env::split_paths(path()).map(|p| p.join(name)).find(|p| p.is_file())
}

/// Runs `name` from wherever it is, with the whole PATH for what it starts itself.
pub fn command(name: &str) -> Command {
    let mut command = Command::new(find(name).unwrap_or_else(|| name.into()));
    command.env("PATH", path());
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_rest_from_the_shell() {
        let usual = ["/h/.local/bin".to_owned()];
        assert_eq!(joined("/usr/bin:/bin", "/h/nvm:/usr/bin:/bin", &usual), "/h/nvm:/usr/bin:/bin:/h/.local/bin");
        assert_eq!(joined("/mine:/bin", "/bin:/h/.local/bin", &usual), "/mine:/bin:/h/.local/bin");
        assert_eq!(joined("/bin", "", &usual), "/bin:/h/.local/bin");
        assert_eq!(answer("Welcome!\n\naide-path=/a b:/c\n").as_deref(), Some("/a b:/c"));
        assert_eq!(answer("aide-path=%s"), None);
    }

    #[test]
    fn asks_a_shell_that_talks() {
        let file = std::env::temp_dir().join(format!("aide-shell-{}", std::process::id()));
        std::fs::write(&file, "#!/bin/sh\necho Hello\nsleep 30 &\nPATH=/from/shell:$PATH\nshift 3\neval \"$1\"\n").unwrap();
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        let began = Instant::now();
        let found = ask(file.to_str().unwrap());
        std::fs::remove_file(&file).unwrap();
        assert!(found.unwrap().starts_with("/from/shell:"));
        assert!(began.elapsed() < Duration::from_secs(2), "waits for what the shell left running");
        assert_eq!(ask("/bin/false"), None);
    }
}
