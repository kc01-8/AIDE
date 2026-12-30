//! Step 3 of AIDE: which tool can keep an agent running while the window is closed?

mod bridge;
mod probe;
mod window;

use alacritty_terminal::term::TermMode;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use window::{Screen, Window};

const USAGE: &str = "\
session-test check TOOL [app|shell]
                           what survives: looks, keys, resizing, closing the window
session-test programs TOOL vim, git log and others, compared before and after closing the window
session-test speed TOOL    key to screen, fast output, idle work
session-test claude TOOL   the same questions with the real Claude Code (nothing is submitted)

TOOL: direct (nothing in between), tmux, tmux-control, shpool, shpool-vterm, claude
Set TMUX_BIN and SHPOOL_BIN if they are not on the PATH.";

const COLUMNS: usize = 100;
const LINES: usize = 30;

fn words(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

fn quoted(command: &[String]) -> String {
    command.iter().map(|w| format!("'{}'", w.replace('\'', "'\\''"))).collect::<Vec<_>>().join(" ")
}

fn output(command: &[String]) -> String {
    let out = Command::new(&command[0]).args(&command[1..]).stdin(std::process::Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
        .unwrap_or_else(|e| e.to_string())
}

/// One way of keeping a program running, holding one session.
struct Tool {
    kind: String,
    dir: PathBuf,
    /// Claude Code's name for the session.
    id: String,
}

impl Tool {
    fn new(kind: &str, what: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("aide-session-{}-{kind}-{what}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temporary folder");
        Self { kind: kind.into(), dir, id: String::new() }
    }

    fn file(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }

    fn tmux(&self) -> Vec<String> {
        let bin = std::env::var("TMUX_BIN").unwrap_or("tmux".into());
        let config = concat!(env!("CARGO_MANIFEST_DIR"), "/tmux.conf");
        words(&[&bin, "-S", &self.file("socket"), "-f", config])
    }

    fn shpool(&self) -> Vec<String> {
        let bin = std::env::var("SHPOOL_BIN").unwrap_or("shpool".into());
        words(&[&bin, "--socket", &self.file("socket"), "--config-file", &self.file("shpool.toml")])
    }

    /// The command a window runs to start the program.
    fn start(&mut self, program: &[String]) -> Vec<String> {
        let here = std::env::current_dir().expect("folder").to_string_lossy().into_owned();
        match self.kind.as_str() {
            "direct" => program.to_vec(),
            "tmux" => [self.tmux(), words(&["new-session", "-s", "a", "-c", &here]), program.to_vec()].concat(),
            "tmux-control" => {
                let (c, l) = (COLUMNS.to_string(), LINES.to_string());
                let new = words(&["new-session", "-d", "-s", "a", "-x", &c, "-y", &l, "-c", &here]);
                print!("{}", output(&[self.tmux(), new, program.to_vec()].concat()));
                self.again()
            }
            "shpool" | "shpool-vterm" => {
                let engine = if self.kind == "shpool" { "vt100" } else { "vterm" };
                let config = include_str!("../shpool.toml").replace("ENGINE", engine);
                std::fs::write(self.file("shpool.toml"), config).expect("settings");
                [self.shpool(), words(&["--daemonize", "attach", "-d", &here, "-c", &quoted(program), "a"])].concat()
            }
            "claude" => {
                let own = program[0] == "claude";
                let exec = quoted(program);
                let said = output(&if own {
                    [words(&["claude", "--bg", "-n", "aide-session-test"]), program[1..].to_vec()].concat()
                } else {
                    words(&["claude", "--bg", "--exec", &exec])
                });
                self.id = said
                    .split(|c: char| !c.is_ascii_hexdigit())
                    .find(|w| w.len() == 8)
                    .unwrap_or_else(|| panic!("no session id in: {said}"))
                    .into();
                self.again()
            }
            other => panic!("unknown tool {other}\n\n{USAGE}"),
        }
    }

    /// The command a new window runs to find the program again.
    fn again(&self) -> Vec<String> {
        match self.kind.as_str() {
            "tmux" => [self.tmux(), words(&["attach", "-t", "a"])].concat(),
            "tmux-control" => {
                let me = std::env::current_exe().expect("this program").to_string_lossy().into_owned();
                [words(&[&me, "bridge", "a"]), self.tmux()].concat()
            }
            "shpool" | "shpool-vterm" => [self.shpool(), words(&["attach", "-f", "a"])].concat(),
            "claude" => words(&["claude", "attach", &self.id]),
            _ => Vec::new(),
        }
    }

    /// Every process that belongs to this session's tool, but not the program itself.
    fn processes(&self, window: &Window) -> Vec<i32> {
        let mut all = vec![window.pid()];
        let socket = self.file("socket");
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            let line = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
            let line = String::from_utf8_lossy(&line).replace('\0', " ");
            let ours = line.contains(&socket)
                || (self.kind == "claude"
                    && !line.contains("session-test")
                    && (line.contains(&self.id) || line.contains("daemon run")));
            if ours && !all.contains(&pid) && pid != std::process::id() as i32 {
                all.push(pid);
            }
        }
        if self.kind == "direct" { Vec::new() } else { all }
    }

    fn stop(&self) {
        match self.kind.as_str() {
            "tmux" | "tmux-control" => {
                output(&[self.tmux(), words(&["kill-server"])].concat());
            }
            "shpool" | "shpool-vterm" => {
                output(&[self.shpool(), words(&["kill", "a"])].concat());
                let daemon = format!("shpool --config-file {}.* daemon", self.file("shpool.toml"));
                output(&words(&["pkill", "-f", &daemon]));
            }
            "claude" => {
                output(&words(&["claude", "stop", &self.id]));
                output(&words(&["claude", "rm", &self.id]));
            }
            _ => {}
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn report(ok: bool, what: &str, detail: impl AsRef<str>) {
    let detail = detail.as_ref();
    println!("{} {what}{}{detail}", if ok { "PASS" } else { "FAIL" }, if detail.is_empty() { "" } else { ": " });
}

fn probe_command(log: &str, screen: &str) -> Vec<String> {
    let me = std::env::current_exe().expect("this program").to_string_lossy().into_owned();
    words(&[&me, "probe", log, screen])
}

fn log(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

const SECONDS: Duration = Duration::from_secs(1);

/// What the page should look like, and look like after printing with nobody watching.
fn expected(screen: &str) -> (Screen, Screen) {
    let mut tool = Tool::new("direct", &format!("expected-{screen}-{:?}", std::thread::current().id()));
    let mut w = Window::open(&tool.start(&probe_command(&tool.file("log"), screen)), COLUMNS, LINES);
    w.until(10 * SECONDS, |w| w.shows("ready"));
    w.rest(200);
    let before = w.screen();
    w.send(b"t");
    w.rest(2500);
    let after = w.screen();
    w.kill();
    tool.stop();
    (before, after)
}

fn check(kind: &str, screens: &[&'static str]) {
    for &screen in screens {
        println!("-- {kind}, {}", if screen == "app" { "full-screen program" } else { "shell-like program" });
        let want = std::thread::spawn(move || expected(screen));
        let mut tool = Tool::new(kind, screen);
        let path = tool.file("log");
        let mut w = Window::open(&tool.start(&probe_command(&path, screen)), COLUMNS, LINES);
        let started = w.until(15 * SECONDS, |w| w.shows("ready"));
        let (before, after) = want.join().expect("expected screens");
        if !started {
            report(false, "starts", format!("shows:\n{}", w.screen().text().trim_end()));
            tool.stop();
            continue;
        }
        w.rest(300);
        let first = w.screen();
        let bad = before.differences(&first);
        report(bad.is_empty(), "looks the same", bad.join(", "));
        let bad = before.missing_modes(&first);
        report(bad.is_empty(), "passes on what the program asks for", bad.join(", "));
        if screen == "app" {
            let asked = log(&path).lines().find(|l| l.starts_with("query")).unwrap_or("").to_owned();
            report(asked.contains("?0u"), "answers the special-keys question", asked);
            keys(&mut w, &path);
        }

        // Close the window while the program is printing, and look again later.
        let mut w = if w.closed { Window::open(&tool.again(), COLUMNS, LINES) } else { w };
        w.rest(300);
        w.send(b"t");
        w.rest(300);
        w.kill();
        std::thread::sleep(3 * SECONDS);
        let mut w = Window::open(&tool.again(), COLUMNS, LINES);
        let back = w.until(8 * SECONDS, |w| w.shows("19 20"));
        w.rest(700);
        let now = w.screen();
        report(back, "keeps running with the window closed", if back { "" } else { "the last output is missing" });
        let bad = after.differences(&now);
        report(bad.is_empty(), "same screen in a new window", bad.join(", "));
        let bad = after.missing_modes(&now);
        report(bad.is_empty(), "same key and mouse modes in a new window", bad.join(", "));
        if screen == "shell" {
            let kept = now.history.iter().filter(|l| l.starts_with("history ")).count();
            let want = after.history.iter().filter(|l| l.starts_with("history ")).count();
            report(kept == want, "history to scroll back to", format!("{kept} of {want} lines"));
        }

        w.resize(120, 40);
        let told = w.until(2 * SECONDS, |_| log(&path).lines().last().is_some_and(|l| l == "size 120x40"));
        report(told, "tells the program about a new size", "");
        w.kill();
        tool.stop();
    }
}

/// Ordinary programs, compared cell by cell before and after closing the window.
fn programs(kind: &str) {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/src/main.rs");
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let git = format!("git -C '{folder}' log --graph --stat --color=always; exec cat");
    let list = format!("ls -la --color=always '{folder}' /usr/lib | head -200; exec cat");
    let all = [
        ("vim", words(&["vim", "-u", "NONE", "-c", "syntax on | set number", file])),
        ("nvim", words(&["nvim", "-u", "NONE", "-c", "syntax on | set number", file])),
        ("nano", words(&["nano", "-l", file])),
        ("less", words(&["less", "-N", file])),
        ("git log", words(&["sh", "-c", &git])),
        ("ls", words(&["sh", "-c", &list])),
        ("python", words(&["python3", "-q"])),
    ];
    let (mut same, mut ran) = (0, 0);
    for (name, program) in all {
        if !std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|p| p.join(&program[0]).exists()) {
            continue;
        }
        ran += 1;
        let mut tool = Tool::new(kind, &name.replace(' ', "-"));
        let mut w = Window::open(&tool.start(&program), COLUMNS, LINES);
        w.rest(1300);
        let first = w.screen();
        w.kill();
        let mut w = Window::open(&tool.again(), COLUMNS, LINES);
        w.rest(1300);
        let bad = first.differences(&w.screen());
        if bad.is_empty() && !first.text().trim().is_empty() {
            same += 1;
        } else {
            println!("     {name}: {}", bad.join("; "));
            let (a, b) = (first.text(), w.screen().text());
            for (a, b) in a.lines().zip(b.lines()).filter(|(a, b)| a != b).take(2) {
                println!("       before {a:?}\n       after  {b:?}");
            }
        }
        w.kill();
        tool.stop();
    }
    report(same == ran, &format!("{kind}: ordinary programs"), format!("{same} of {ran} identical"));
}

fn keys(w: &mut Window, path: &str) {
    // The name, how our window sends it with and without the kitty protocol.
    let keys: [(&str, &[u8], &[u8]); 13] = [
        ("Up", b"\x1b[A", b"\x1b[A"),
        ("Left", b"\x1b[D", b"\x1b[D"),
        ("Ctrl+Left", b"\x1b[1;5D", b"\x1b[1;5D"),
        ("Shift+Tab", b"\x1b[9;2u", b"\x1b[Z"),
        ("Escape", b"\x1b[27u", b"\x1b"),
        ("Alt+B", b"\x1b[98;3u", b"\x1bb"),
        ("Ctrl+B", b"\x1b[98;5u", b"\x02"),
        ("Ctrl+C", b"\x1b[99;5u", b"\x03"),
        ("Ctrl+Z", b"\x1b[122;5u", b"\x1a"),
        ("Shift+Enter", b"\x1b[13;2u", b"\r"),
        ("paste of two lines", "\x1b[200~één\r漢\x1b[201~".as_bytes(), "\x1b[200~één\r漢\x1b[201~".as_bytes()),
        ("click and wheel", b"\x1b[<0;5;6M\x1b[<0;5;6m\x1b[<64;5;6M", b"\x1b[<0;5;6M\x1b[<0;5;6m\x1b[<64;5;6M"),
        ("focus", b"\x1b[O\x1b[I", b"\x1b[O\x1b[I"),
    ];
    let got = |from: usize| -> String {
        log(path)[from..].lines().filter_map(|l| l.strip_prefix("got ")).collect()
    };
    let show = |b: &[u8]| String::from_utf8_lossy(b).escape_debug().to_string();
    let mut wrong = Vec::new();
    for (name, kitty, plain) in keys {
        let from = log(path).len();
        w.send(if w.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES) { kitty } else { plain });
        w.rest(150);
        let g = got(from);
        // Shift+Enter must differ from Enter. For the others either form will do.
        let ok = g == show(kitty) || (g == show(plain) && plain != b"\r");
        if w.closed {
            wrong.push(format!("{name} closes the view"));
            break;
        }
        if !ok {
            wrong.push(format!("{name} arrives as \"{g}\""));
        }
    }
    report(wrong.is_empty(), "keys and mouse", wrong.join(", "));
    if !w.closed && !w.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES) {
        let from = log(path).len();
        w.send(b"\x1b[13;2u");
        w.rest(150);
        let g = got(from);
        println!("     Shift+Enter, if our window always sends the special form: \"{g}\"");
    }
}

fn ticks(pids: &[i32]) -> u64 {
    let read = |p: &i32| std::fs::read_to_string(format!("/proc/{p}/stat")).unwrap_or_default();
    pids.iter()
        .filter_map(|p| {
            let s = read(p);
            let f: Vec<&str> = s.rsplit(')').next()?.split_whitespace().collect();
            Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
        })
        .sum()
}

fn memory(pids: &[i32]) -> u64 {
    let read = |p: &i32| std::fs::read_to_string(format!("/proc/{p}/smaps_rollup")).unwrap_or_default();
    pids.iter()
        .filter_map(|p| read(p).lines().find(|l| l.starts_with("Pss:"))?.split_whitespace().nth(1)?.parse::<u64>().ok())
        .sum::<u64>()
        / 1024
}

fn speed(kind: &str) {
    let mut tool = Tool::new(kind, "speed");
    let path = tool.file("log");
    let mut w = Window::open(&tool.start(&probe_command(&path, "app")), COLUMNS, LINES);
    if !w.until(15 * SECONDS, |w| w.shows("ready")) {
        println!("{kind}: did not start");
        return tool.stop();
    }
    w.rest(1500);
    let mut times = Vec::new();
    for i in 1..=300 {
        let (want, start) = (format!("echo {i:04}"), Instant::now());
        w.send(b"x");
        w.until(SECONDS, |w| w.row_shows(0, &want));
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        w.rest(8);
    }
    times.sort_by(f64::total_cmp);
    w.rest(500);
    let pids = tool.processes(&w);
    let (work, start) = (ticks(&pids), Instant::now());
    w.rest(5000);
    let idle = (ticks(&pids) - work) as f64 / start.elapsed().as_secs_f64();
    let start = Instant::now();
    w.send(b"f");
    let done = w.until(30 * SECONDS, |w| w.closed || w.shows("flood done"));
    println!(
        "{kind:<13} key to screen {:.2} ms, slowest 1% {:.2} | {} lines in {} | idle {idle:.1}% | {} MB in {} processes",
        times[150],
        times[297],
        probe::FLOOD,
        if done && !w.closed { format!("{:.2} s", start.elapsed().as_secs_f64()) } else { "FAILED".into() },
        memory(&pids),
        pids.len(),
    );
    w.kill();
    tool.stop();
}

/// Runs the real Claude Code. The only text typed is `/status`, which stays on this computer even
/// if a key goes wrong and submits it.
fn claude(kind: &str) {
    println!("-- {kind}, Claude Code");
    let mut tool = Tool::new(kind, "claude");
    // Left on an empty prompt opens the list of all agents, and moves this one to the background.
    // This setting turns that off, but also the service, so that one keeps it.
    // It goes in a file because shpool reads {...} in a command as one of its own placeholders.
    std::fs::write(tool.file("settings.json"), r#"{"disableAgentView":true}"#).expect("settings");
    let alone = words(&["claude", "--settings", &tool.file("settings.json")]);
    let command = if kind == "claude" { words(&["claude"]) } else { alone };
    let mut w = Window::open(&tool.start(&command), COLUMNS, LINES);
    let up = w.until(20 * SECONDS, |w| w.shows("❯"));
    w.rest(2500);
    report(up, "starts", if up { String::new() } else { w.screen().text() });
    let kitty = w.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES);
    report(kitty, "asks our window for special keys", "");
    w.send(b"/status");
    w.rest(500);
    // Without the protocol our window can only send a plain Enter, so send the special form anyway.
    w.send(b"\x1b[13;2u");
    w.rest(300);
    w.send(b"second");
    w.rest(700);
    let text = w.screen().text().replace('\u{a0}', " ");
    let rows: Vec<&str> = text.lines().collect();
    let two = rows.windows(2).any(|r| r[0].contains("❯ /status") && r[1].trim_start_matches([' ', '│']).starts_with("second"));
    report(two, "Shift+Enter makes a new line", if two { "" } else { &text });

    // The lines around the prompt span the window, less room for a scrollbar or a pet.
    let width = |w: &Window| {
        w.screen().text().lines().filter(|l| l.starts_with("────")).map(|l| l.chars().take_while(|c| *c != ' ').count()).max()
    };
    let wide = width(&w);
    w.resize(60, 24);
    w.rest(1500);
    let small = width(&w);
    report(small.is_some_and(|n| n > 20 && n <= 60) && small < wide, "redraws at a smaller size", format!("{small:?} of 60"));
    w.resize(COLUMNS, LINES);
    w.rest(1500);
    report(width(&w) == wide, "redraws at the old size", format!("{:?}, before {wide:?}", width(&w)));

    if kind != "direct" {
        let before = w.screen();
        w.kill();
        std::thread::sleep(SECONDS);
        w = Window::open(&tool.again(), COLUMNS, LINES);
        w.until(8 * SECONDS, |w| w.shows("❯"));
        w.rest(1500);
        // The pet on the right moves by itself, and the hint line comes and goes.
        let left = |s: &Screen| -> Vec<String> {
            let text = s.text();
            let lines = text.lines().map(|l| l.chars().take(70).collect::<String>().trim_end().to_owned());
            lines.filter(|l| !l.contains("ctrl+g")).collect()
        };
        let (a, b) = (left(&before), left(&w.screen()));
        if a.len() != b.len() {
            println!("before:\n{}\nafter:\n{}", before.text().trim(), w.screen().text().trim());
        }
        let bad: Vec<String> = a.iter().zip(&b).filter(|(a, b)| a != b).map(|(a, b)| format!("\n     {a:?}\n     {b:?}")).collect();
        report(bad.is_empty(), "same text in a new window", bad.concat());
        let bad = before.missing_modes(&w.screen());
        report(bad.is_empty(), "same key and mouse modes in a new window", bad.join(", "));
        if kind != "claude" {
            // Empty the prompt, then press Left.
            w.send(if w.mode().contains(TermMode::DISAMBIGUATE_ESC_CODES) { b"\x1b[99;5u" } else { b"\x03" });
            w.rest(700);
            for _ in 0..2 {
                w.send(b"\x1b[D");
                w.rest(1300);
            }
            let list = w.closed || w.shows("New sessions:") || w.shows("describe a task");
            report(!list, "Left on an empty prompt stays with this agent", "");
        }
    }
    w.kill();
    tool.stop();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // The session this is run from must not reach the programs under test.
    for (name, _) in std::env::vars_os() {
        let name = name.to_string_lossy().into_owned();
        if name.starts_with("CLAUDE") || name.starts_with("TMUX") && name != "TMUX_BIN" || name == "AI_AGENT" {
            unsafe { std::env::remove_var(name) };
        }
    }
    unsafe {
        std::env::set_var("TERM", "xterm-256color");
        std::env::set_var("COLORTERM", "truecolor");
        std::env::set_var("TERM_PROGRAM", std::env::var("AS").unwrap_or("aide".into()));
    }
    match args[..] {
        ["probe", log, screen] => probe::run(log, screen == "app"),
        ["bridge", name, ..] => bridge::run(&args[2..].iter().map(|s| s.to_string()).collect::<Vec<_>>(), name),
        ["check", tool] => check(tool, &["app", "shell"]),
        ["check", tool, "app"] => check(tool, &["app"]),
        ["check", tool, "shell"] => check(tool, &["shell"]),
        ["programs", tool] => programs(tool),
        ["speed", tool] => speed(tool),
        ["claude", tool] => claude(tool),
        _ => println!("{USAGE}"),
    }
}
