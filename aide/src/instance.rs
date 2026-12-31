//! One window per project. Starting AIDE again for a project that is open, also in the tray, brings up
//! the one that has it, because two would take the agents from each other.

use crate::project::Project;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

/// More than this is not a message.
const MOST: u64 = 64 << 10;

/// Asks a window to come up.
pub const SHOW: &str = "show";

pub struct Door {
    listener: UnixListener,
    file: PathBuf,
}

fn file(project: &Project) -> Result<PathBuf, String> {
    file_of(&project.set())
}

fn file_of(set: &str) -> Result<PathBuf, String> {
    Ok(terminal::keep::status_file(set)?.with_extension("window"))
}

/// Has the one that is open show itself. Returns whether there is one.
pub fn show(project: &Project) -> bool {
    let Some(mut there) = file(project).ok().and_then(|f| UnixStream::connect(f).ok()) else { return false };
    let _ = there.set_read_timeout(Some(Duration::from_secs(2)));
    let mut answer = [0; 2];
    there.write_all(SHOW.as_bytes()).is_ok() && there.shutdown(std::net::Shutdown::Write).is_ok() && there.read_exact(&mut answer).is_ok()
}

/// Asks the window with this set of agents something. None if it is not open.
pub fn ask(set: &str, text: &str) -> Option<String> {
    let mut there = UnixStream::connect(file_of(set).ok()?).ok()?;
    let _ = there.set_read_timeout(Some(Duration::from_secs(8)));
    there.write_all(text.as_bytes()).ok()?;
    there.shutdown(std::net::Shutdown::Write).ok()?;
    let mut answer = String::new();
    there.read_to_string(&mut answer).ok()?;
    (!answer.is_empty()).then_some(answer)
}

/// The sets of agents that other windows have open. `own` are those of this one.
pub fn elsewhere(own: &[String]) -> Vec<String> {
    let folder = file_of("x").ok().and_then(|f| f.parent().map(PathBuf::from));
    let files = folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|f| f.path());
    let doors = files.filter(|f| f.extension().is_some_and(|e| e == "window"));
    let sets = doors.filter_map(|f| Some((f.file_stem()?.to_str()?.to_owned(), f)));
    sets.filter(|(set, f)| !own.contains(set) && UnixStream::connect(f).is_ok()).map(|(set, _)| set).collect()
}

/// Marks the project as open here. None if that cannot be done, which only means that nobody finds it.
pub fn open(project: &Project) -> Option<Door> {
    let file = file(project).ok()?;
    let listener = match UnixListener::bind(&file) {
        // Left behind, or `show` would have found it.
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            std::fs::remove_file(&file).ok()?;
            UnixListener::bind(&file).ok()?
        }
        other => other.ok()?,
    };
    listener.set_nonblocking(true).ok()?;
    Some(Door { listener, file })
}

impl Door {
    /// Waits up to a second for someone to come, and has `hear` answer what they say. Nothing goes back
    /// if that is nothing.
    pub fn listen(&self, hear: impl FnOnce(&str) -> Option<String>) {
        let mut wait = libc::pollfd { fd: self.listener.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // Safe: it is one valid entry, and lives until the call is over.
        if unsafe { libc::poll(&mut wait, 1, 1000) } <= 0 {
            return;
        }
        let Ok((mut who, _)) = self.listener.accept() else { return };
        let _ = who.set_nonblocking(false);
        let _ = who.set_read_timeout(Some(Duration::from_millis(500)));
        let _ = who.set_write_timeout(Some(Duration::from_millis(500)));
        let mut said = String::new();
        let read = Read::by_ref(&mut who).take(MOST).read_to_string(&mut said);
        if let Some(answer) = read.ok().and_then(|_| hear(&said)) {
            let _ = who.write_all(answer.as_bytes());
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}
