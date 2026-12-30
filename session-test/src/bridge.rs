//! tmux control mode turned back into a plain terminal stream: the program's own bytes come out
//! unchanged, and keys go in unchanged. On connecting it rebuilds the screen from tmux's copy.

use crate::probe::{raw_mode, read, resized, size, watch_size};
use std::io::{BufRead, BufReader, Write, stdout};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const STATE: &str = "#{alternate_on} #{cursor_x} #{cursor_y} #{bracket_paste_flag} #{mouse_button_flag} \
                     #{mouse_sgr_flag} #{keypad_cursor_flag} #{cursor_flag} #{focus_flag}";

fn unescape(line: &[u8]) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(line.len()), 0);
    while i < line.len() {
        if line[i] == b'\\' && i + 3 < line.len() && line[i + 1..i + 4].iter().all(|b| (b'0'..b'8').contains(b)) {
            out.push((line[i + 1] - b'0') * 64 + (line[i + 2] - b'0') * 8 + (line[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(line[i]);
            i += 1;
        }
    }
    out
}

pub fn run(tmux: &[String], name: &str) {
    raw_mode();
    watch_size();
    let mut child = Command::new(&tmux[0])
        .args(&tmux[1..])
        .args(["-C", "attach", "-t", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("tmux");
    let tell = Arc::new(Mutex::new(child.stdin.take().expect("stdin")));
    let from = child.stdout.take().expect("stdout");
    let (c, l) = size();
    let ask = format!(
        "refresh-client -C {c}x{l}\ndisplay-message -p -t {name} '{STATE}'\n\
         capture-pane -p -e -t {name} -S - -E -1\ncapture-pane -p -e -N -t {name}\n"
    );
    tell.lock().unwrap().write_all(ask.as_bytes()).expect("ask");

    let keys = tell.clone();
    let target = name.to_owned();
    std::thread::spawn(move || {
        while let Some(bytes) = read(Duration::from_millis(500)) {
            let mut text = String::new();
            if resized() {
                let (c, l) = size();
                text += &format!("refresh-client -C {c}x{l}\n");
            }
            if !bytes.is_empty() {
                text += &format!("send-keys -t {target} -H");
                for b in &bytes {
                    text += &format!(" {b:x}");
                }
                text.push('\n');
            }
            if keys.lock().unwrap().write_all(text.as_bytes()).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });

    // Answers arrive in order: attaching, the size, the state, the history, the screen.
    let (mut answer, mut inside, mut block, mut answers) = (0, false, Vec::<Vec<u8>>::new(), Vec::new());
    let mut lines = BufReader::new(from).split(b'\n');
    while let Some(Ok(line)) = lines.next() {
        let mut o = stdout().lock();
        if inside {
            if line.starts_with(b"%end ") || line.starts_with(b"%error ") {
                inside = false;
                answer += 1;
                if (3..=5).contains(&answer) {
                    answers.push(std::mem::take(&mut block));
                }
                if answer == 5 {
                    let _ = o.write_all(&restore(&answers));
                    let _ = o.flush();
                }
                block.clear();
            } else if answer < 5 {
                block.push(line);
            }
        } else if line.starts_with(b"%begin ") {
            inside = true;
        } else if let Some(rest) = line.strip_prefix(b"%output ") {
            if answer >= 5 {
                let start = rest.iter().position(|b| *b == b' ').map_or(rest.len(), |i| i + 1);
                let _ = o.write_all(&unescape(&rest[start..]));
                let _ = o.flush();
            }
        } else if line.starts_with(b"%exit") {
            break;
        }
    }
    let _ = child.wait();
}

fn restore(answers: &[Vec<Vec<u8>>]) -> Vec<u8> {
    let state: Vec<usize> = answers[0]
        .first()
        .map(|l| String::from_utf8_lossy(l).split(' ').map(|n| n.parse().unwrap_or(0)).collect())
        .unwrap_or_default();
    let on = |i: usize| state.get(i).is_some_and(|v| *v > 0);
    let mut out = b"\x1b[H\x1b[2J".to_vec();
    for line in &answers[1] {
        out.extend_from_slice(line);
        out.extend_from_slice(b"\x1b[0m\r\n");
    }
    // Pushes the history off the top, so the screen starts empty.
    out.extend(std::iter::repeat_n(b'\n', size().1 as usize - 1));
    if on(0) {
        out.extend_from_slice(b"\x1b[?1049h");
    }
    for (y, line) in answers[2].iter().enumerate() {
        out.extend_from_slice(format!("\x1b[{};1H\x1b[0m", y + 1).as_bytes());
        out.extend_from_slice(line);
    }
    out.extend_from_slice(b"\x1b[0m");
    for (i, mode) in [(3, 2004), (4, 1002), (5, 1006), (6, 1), (8, 1004)] {
        if on(i) {
            out.extend_from_slice(format!("\x1b[?{mode}h").as_bytes());
        }
    }
    if !on(7) {
        out.extend_from_slice(b"\x1b[?25l");
    }
    if let [_, x, y, ..] = state[..] {
        out.extend_from_slice(format!("\x1b[{};{}H", y + 1, x + 1).as_bytes());
    }
    out
}
