//! What each frame costs, and programs to run in the terminal that make it work hard.

use std::io::Write;
use std::time::{Duration, Instant};

pub fn cpu_time(clock: libc::clockid_t) -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a valid, writable timespec for the whole call.
    unsafe { libc::clock_gettime(clock, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

#[derive(Default)]
pub struct Stats {
    on: bool,
    last: Option<Duration>,
    work: Vec<f64>,
    typed: Option<Instant>,
    delays: Vec<f64>,
    started: Option<Instant>,
}

impl Stats {
    pub fn new(on: bool) -> Self {
        Self { on, ..Self::default() }
    }

    /// Call as each frame starts: the drawing thread's CPU time since the last one is its cost.
    pub fn frame(&mut self) {
        if !self.on {
            return;
        }
        let now = cpu_time(libc::CLOCK_THREAD_CPUTIME_ID);
        if let Some(last) = self.last.replace(now) {
            self.work.push((now - last).as_secs_f64() * 1000.0);
        }
        self.started.get_or_insert_with(Instant::now);
    }

    pub fn typed(&mut self) {
        self.typed = Some(Instant::now());
    }

    /// Call when a frame shows something new.
    pub fn changed(&mut self) {
        if let Some(typed) = self.typed.take() {
            self.delays.push(typed.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub fn report(&mut self, name: &str) {
        // The first frames load fonts.
        let skip = 5.min(self.work.len());
        for (what, v) in [("work per frame", &mut self.work), ("key to frame", &mut self.delays)] {
            let mut v = v.split_off(skip.min(v.len()));
            if v.is_empty() {
                continue;
            }
            v.sort_by(f64::total_cmp);
            let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
            println!(
                "{name:<8}{what:<16} median {:>6.2}  p99 {:>6.2}  worst {:>6.2} ms  ({} samples)",
                at(0.5),
                at(0.99),
                at(1.0),
                v.len()
            );
        }
        if let Some(started) = self.started {
            println!("{name:<8}ran for {:.2} s", started.elapsed().as_secs_f64());
        }
    }
}

/// Runs inside the terminal as its program.
pub fn play(what: &str) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::with_capacity(1 << 16, std::io::stdout().lock());
    match what {
        // A build log gone wild: about 50 MB, as fast as the terminal takes it.
        "flood" => {
            for i in 0..600_000 {
                writeln!(
                    out,
                    "\x1b[32m{i:>8}\x1b[0m compiling \x1b[1mmodule_{i}\x1b[0m with some options and \
                     a path /src/a/b/{i}.rs"
                )?;
            }
        }
        // An agent at work: text streaming in, a spinner, and a line that counts.
        "agent" => {
            let words = "the timeline keeps its own camera so dragging never waits for git ".split(' ');
            let mut words = words.cycle();
            let mut column = 2;
            for frame in 0..400u32 {
                let word = words.next().unwrap_or_default();
                if column + word.len() > 60 {
                    write!(out, "\x1b[K\r\n\n\x1b[K\x1b[A  ")?;
                    column = 2;
                }
                column += word.len() + 1;
                write!(out, "{word} ")?;
                if frame % 6 == 0 {
                    let spin = ['·', '✢', '✳', '✶', '✻', '✽'][frame as usize / 6 % 6];
                    write!(out, "\x1b7\r\n\x1b[38;5;174m{spin} Working\x1b[0m ({frame} tokens)\x1b[K\x1b8")?;
                }
                out.flush()?;
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        // Every cell different on every frame, with backgrounds: worse than any real program.
        "tui" => {
            let mut size: libc::winsize = unsafe { std::mem::zeroed() };
            std::thread::sleep(Duration::from_millis(300));
            // SAFETY: TIOCGWINSZ writes one winsize, which `size` is.
            unsafe { libc::ioctl(1, libc::TIOCGWINSZ, &mut size) };
            for frame in 0..300u32 {
                write!(out, "\x1b[?2026h\x1b[H")?;
                for y in 0..size.ws_row as u32 {
                    write!(out, "\x1b[{};1H\x1b[48;5;{}m", y + 1, 16 + (y + frame) % 216)?;
                    for x in 0..size.ws_col as u32 {
                        let c = char::from(b'!' + ((x * 7 + y * 3 + frame) % 90) as u8);
                        write!(out, "{c}")?;
                    }
                }
                write!(out, "\x1b[0m\x1b[?2026l")?;
                out.flush()?;
                std::thread::sleep(Duration::from_millis(16));
            }
        }
        _ => {
            eprintln!("nothing to play called {what}");
            std::process::exit(2);
        }
    }
    out.flush()
}
