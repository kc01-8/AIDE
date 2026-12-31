//! A terminal for Iced, drawn on the CPU. Used by `aide` and `terminal-test`.

mod boxes;
pub mod colors;
pub mod editor;
pub mod keep;
mod keys;
mod links;
pub mod measure;
mod paint;
pub mod path;
pub mod session;
mod view;

pub use links::file as find_file;
pub use session::{Reply, Session};
pub use view::Terminal;

/// Call first thing in `main`, before any other thread exists.
///
/// Started from inside a Claude Code session, a new one must not think it belongs to that session.
pub fn prepare() {
    if std::env::var_os("CLAUDECODE").is_some() {
        let inherited = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| {
            ["CLAUDECODE", "CLAUDE_CODE_", "CLAUDE_PID", "CLAUDE_JOB_DIR", "CLAUDE_EFFORT"]
                .iter()
                .any(|p| k.starts_with(p))
        });
        for name in inherited.collect::<Vec<_>>() {
            // SAFETY: no other thread exists yet, as the documentation above asks.
            unsafe { std::env::remove_var(name) };
        }
    }
    alacritty_terminal::tty::setup_env();
}
