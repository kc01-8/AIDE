//! A scripted hand: moves the camera the same way every run and measures what each frame cost.

use crate::camera::{Camera, LANE};
use std::time::Duration;

/// Frames are stepped as if the screen ran at 60 Hz, however fast they are really drawn.
pub const DT: f64 = 1.0 / 60.0;
const BUDGET_MS: f64 = 1000.0 / 60.0;
const FRAMES: usize = 300;
const PARTS: [&str; 5] =
    ["slow drag", "fast drag", "changing branch", "zooming", "panning, zoomed out"];

pub fn cpu_time(clock: libc::clockid_t) -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is a valid, writable timespec for the whole call.
    unsafe { libc::clock_gettime(clock, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

#[derive(Clone, Copy)]
struct Clocks {
    wall: std::time::Instant,
    thread: Duration,
    process: Duration,
}

impl Clocks {
    fn now() -> Self {
        Self {
            wall: std::time::Instant::now(),
            thread: cpu_time(libc::CLOCK_THREAD_CPUTIME_ID),
            process: cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID),
        }
    }
}

pub struct Bench {
    frame: usize,
    last: Option<Clocks>,
    /// Per part: the drawing thread's work and waiting for helpers, all threads' work, and time between frames, in ms.
    samples: Vec<Vec<[f64; 3]>>,
}

impl Bench {
    pub fn new() -> Self {
        Self { frame: 0, last: None, samples: vec![Vec::new(); PARTS.len()] }
    }

    /// Records the previous frame and moves the camera for the next. False when finished.
    pub fn frame(&mut self, cam: &mut Camera, waited: Duration) -> bool {
        let now = Clocks::now();
        let (part, i) = (self.frame / FRAMES, self.frame % FRAMES);
        if let Some(last) = self.last.replace(now)
            && i > 3
        {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            self.samples[part].push([
                ms(now.thread - last.thread + waited),
                ms(now.process - last.process),
                ms(now.wall - last.wall),
            ]);
        }
        self.frame += 1;
        if part >= PARTS.len() - 1 && i == FRAMES - 1 {
            return false;
        }

        let t = i as f64;
        if i == 0 {
            let (x, scale) = match part {
                0 | 2 => (0.7, 12.0),
                1 => (0.9, 12.0),
                3 => (0.6, 12.0),
                _ => (0.5, 0.6),
            };
            cam.jump(x, scale);
            if part != 3 {
                cam.press((0.0, 0.0));
            }
        }
        match part {
            0 => cam.drag_to((t * 3.0, 0.0), DT),
            1 => cam.drag_to((t * 45.0, 0.0), DT),
            2 => match i % 50 {
                // Pull just past halfway, let go, and let the spring finish.
                n @ 0..25 => {
                    if n == 0 {
                        cam.press((0.0, 0.0));
                    }
                    cam.drag_to((0.0, -(n as f64) * LANE * 0.65 / 24.0), DT);
                }
                25 => cam.release(),
                _ => {}
            },
            3 => {
                if i % 10 == 0 {
                    let out = (i / 75) % 2 == 0;
                    cam.zoom_by(if out { 0.6 } else { 1.0 / 0.6 }, 300.0);
                }
            }
            _ => cam.drag_to((t * 12.0, 0.0), DT),
        }
        true
    }

    /// Prints the results, then watches an untouched window for three seconds and exits.
    pub fn finish(&mut self, about: String) {
        println!("{about}\n");
        println!("Work per frame, ms (budget {BUDGET_MS:.1})");
        println!(
            "{:<22}{:>8}{:>8}{:>8}{:>14}{:>12}",
            "", "median", "p99", "worst", "all threads", "real gap"
        );
        let mut slowest: f64 = 0.0;
        for (name, samples) in PARTS.iter().zip(&self.samples) {
            let column = |c: usize| {
                let mut v: Vec<f64> = samples.iter().map(|s| s[c]).collect();
                v.sort_by(f64::total_cmp);
                v
            };
            let at = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
            let (work, all, gap) = (column(0), column(1), column(2));
            slowest = slowest.max(at(&work, 0.99));
            println!(
                "{name:<22}{:>8.2}{:>8.2}{:>8.2}{:>14.2}{:>12.2}",
                at(&work, 0.5),
                at(&work, 0.99),
                at(&work, 1.0),
                at(&all, 0.99),
                at(&gap, 0.5),
            );
        }
        println!(
            "\nSlowest p99: {slowest:.2} ms. A processor {:.1} times slower \
             than this one still keeps 60 frames a second.",
            BUDGET_MS / slowest
        );
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            let before = cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID);
            std::thread::sleep(Duration::from_secs(3));
            let used = cpu_time(libc::CLOCK_PROCESS_CPUTIME_ID) - before;
            println!("Idle: {:.3}% of one core", used.as_secs_f64() / 3.0 * 100.0);
            std::process::exit(0);
        });
    }
}
