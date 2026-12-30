//! The program under test: draws a fixed page, then logs every byte and size it receives.

use std::fs::File;
use std::io::{Read, Write, stdin, stdout};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const HISTORY: usize = 500;
pub const FLOOD: usize = 100_000;

static RESIZED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_resize(_: libc::c_int) {
    RESIZED.store(true, Ordering::Release);
}

pub fn raw_mode() {
    unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        libc::tcgetattr(0, &mut t);
        libc::cfmakeraw(&mut t);
        libc::tcsetattr(0, libc::TCSANOW, &t);
    }
}

pub fn size() -> (u16, u16) {
    unsafe {
        let mut s: libc::winsize = std::mem::zeroed();
        libc::ioctl(0, libc::TIOCGWINSZ, &mut s);
        (s.ws_col, s.ws_row)
    }
}

/// What arrives on the terminal: empty after `wait` or a resize, `None` once the terminal is gone.
pub fn read(wait: Duration) -> Option<Vec<u8>> {
    let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
    if unsafe { libc::poll(&mut p, 1, wait.as_millis() as i32) } <= 0 {
        return Some(Vec::new());
    }
    let mut b = [0; 4096];
    match stdin().read(&mut b) {
        Ok(0) => None,
        Ok(n) => Some(b[..n].to_vec()),
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Some(Vec::new()),
        Err(_) => None,
    }
}

pub fn watch_size() {
    unsafe {
        let mut a: libc::sigaction = std::mem::zeroed();
        a.sa_sigaction = on_resize as *const () as usize;
        libc::sigaction(libc::SIGWINCH, &a, std::ptr::null_mut());
    }
}

pub fn resized() -> bool {
    RESIZED.swap(false, Ordering::AcqRel)
}

fn put(s: &str) {
    let mut o = stdout().lock();
    // Fails only when the terminal is gone, which `read` reports.
    let _ = o.write_all(s.as_bytes());
    let _ = o.flush();
}

/// Everything Claude Code uses and a terminal can show, one feature per row.
fn page() -> String {
    let rows = [
        "\x1b[38;2;200;120;40mtrue colour\x1b[48;2;20;40;80m on blue\x1b[0m",
        "\x1b[31mred\x1b[92m bright\x1b[38;5;141m indexed\x1b[0m",
        "\x1b[1mbold\x1b[0m \x1b[2mdim\x1b[0m \x1b[3mitalic\x1b[0m \x1b[7minverse\x1b[0m \x1b[9mstruck\x1b[0m",
        "\x1b[4mline\x1b[0m \x1b[4:3m\x1b[58;2;255;0;0mred curl\x1b[0m",
        "\x1b]8;;https://example.com\x1b\\a link\x1b]8;;\x1b\\",
        "wide 漢字 e\u{301} emoji 🚀 joined 👩\u{200d}💻 tone 👍🏽 flag 🇯🇵 end",
        "\x1b[48;5;236ma coloured line to the edge\x1b[K\x1b[0m",
        "╭──┬──╮ ▐▛█▜▌ ⣿⠋ ● ✻ ⎿ 󰊢",
    ];
    rows.iter().map(|r| format!("{r}\r\n")).collect()
}

pub fn run(log: &str, full_screen: bool) {
    let mut log = File::create(log).expect("log");
    raw_mode();
    watch_size();
    let (c, l) = size();
    let _ = writeln!(log, "size {c}x{l}");

    // What Claude Code does first: ask whether the terminal knows the kitty key protocol.
    put("\x1b[?u\x1b[c");
    let (start, mut reply) = (Instant::now(), Vec::new());
    while start.elapsed() < Duration::from_millis(600) {
        reply.extend(read(Duration::from_millis(100)).unwrap_or_default());
    }
    let _ = writeln!(log, "query {}", String::from_utf8_lossy(&reply).escape_debug());

    for i in 0..HISTORY {
        put(&format!("history {i:04}\r\n"));
    }
    if full_screen {
        put("\x1b[?1049h\x1b[2J\x1b[H");
    }
    put("\x1b[>1u\x1b[>4;2m\x1b[?2004h\x1b[?1002h\x1b[?1006h\x1b[?1004h\x1b[5 q\x1b]2;probe\x07");
    put(&page());
    put("ready ");
    let _ = writeln!(log, "ready");

    let (mut echoes, mut after, mut next) = (0, 0, Instant::now());
    loop {
        if resized() {
            let (c, l) = size();
            let _ = writeln!(log, "size {c}x{l}");
        }
        let Some(bytes) = read(Duration::from_millis(if after > 0 { 20 } else { 1000 })) else { return };
        if !bytes.is_empty() {
            let _ = writeln!(log, "got {}", String::from_utf8_lossy(&bytes).escape_debug());
        }
        match &bytes[..] {
            b"x" => {
                echoes += 1;
                put(&format!("\x1b7\x1b[1;30Hecho {echoes:04}\x1b8"));
            }
            // Keeps printing for a while, so there is output while nobody watches.
            b"t" => (after, next) = (20, Instant::now()),
            b"f" => {
                for i in 0..FLOOD {
                    put(&format!("\x1b[3{}mflood {i:06}\x1b[0m {:<80}\r\n", i % 7 + 1, "some output"));
                }
                put("flood done");
            }
            b"q" => return,
            _ => {}
        }
        if after > 0 && next.elapsed() > Duration::from_millis(80) {
            put(&format!("\x1b[3{}m{}\x1b[0m ", after % 7 + 1, 21 - after));
            after -= 1;
            next = Instant::now();
        }
    }
}
