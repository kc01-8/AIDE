//! Asks the local model which command a loosely worded line means. The model runs in Ollama, on this
//! computer. It only picks from the commands it is shown, so it cannot make anything up.

use crate::commands;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// Below this the line is taken for a task.
const SURE: f64 = 0.75;
/// An answer has to come before someone presses Enter.
const QUICK: Duration = Duration::from_millis(1000);
/// Longer lines describe work.
const LONGEST: usize = 14;
/// How many answers a question can have.
const OPTIONS: usize = 26;
const TASK: &str = "task";
/// Every word in these counts. Try changes on `model-lines.txt`, as it says there.
const WORK: &str = "Work on the software being made: something to build, fix, change, explain or look into, also when it names a button, page or file";
const ASK: &str = "Someone who directs four coding agents typed this. Which one command do they mean? If it describes work on the code, it is a task.";
/// A command has one fixed text, so a line that says more must stay as it is. Each question goes with
/// how likely its yes may be.
const MORE: [(&str, &str, f64); 3] = [
    ("names", "Does this line name a particular part, page, file, feature or problem of a piece of software?", 0.2),
    ("detail", "Does this line say which part to work on, how to do it, or what to leave out?", 0.65),
    ("about", "Is this about how the software itself behaves or looks, instead of about what the agents should do next?", 0.8),
];

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Health {
    #[default]
    Unknown,
    /// Ollama is not installed, or does not start.
    NoOllama,
    /// Too old for models that only decide.
    Old(String),
    Missing,
    /// How much of it is here, in percent.
    Downloading(u32),
    Ready,
    /// It works, but not while someone waits. Without a graphics card a line takes seconds.
    Slow,
}

fn address() -> String {
    let own = std::env::var("OLLAMA_HOST").unwrap_or_default();
    let own = own.trim_start_matches("http://").trim_end_matches('/');
    // "0.0.0.0" is where a server listens, not where to find it.
    match own.split_once(':') {
        Some((host, port)) if !matches!(host, "" | "0.0.0.0") => format!("{host}:{port}"),
        Some((_, port)) => format!("127.0.0.1:{port}"),
        None => "127.0.0.1:11434".into(),
    }
}

/// Sends a request and gives back its status and what follows. HTTP 1.0, so that the answer simply
/// ends where the connection does.
fn send(way: &str, path: &str, body: &str, patience: Duration) -> Result<(u16, impl BufRead + use<>), String> {
    let at = address();
    let wrong = |e: std::io::Error| format!("Ollama does not answer: {e}");
    let to = at.to_socket_addrs().map_err(wrong)?.next().ok_or("Ollama has no address")?;
    let mut stream = TcpStream::connect_timeout(&to, Duration::from_millis(500)).map_err(wrong)?;
    stream.set_read_timeout(Some(patience)).map_err(wrong)?;
    let length = body.len();
    let head = format!("{way} {path} HTTP/1.0\r\nHost: {at}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n");
    stream.write_all((head + body).as_bytes()).map_err(wrong)?;
    let mut answer = BufReader::new(stream);
    let mut line = String::new();
    answer.read_line(&mut line).map_err(wrong)?;
    let status = line.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or("Ollama answered with something else")?;
    while line.trim() != "" {
        line.clear();
        if answer.read_line(&mut line).map_err(wrong)? == 0 {
            break;
        }
    }
    Ok((status, answer))
}

fn json(way: &str, path: &str, body: &str, patience: Duration) -> Result<(u16, Value), String> {
    let (status, answer) = send(way, path, body, patience)?;
    let mut text = String::new();
    answer.take(1 << 20).read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok((status, serde_json::from_str(&text).unwrap_or_default()))
}

/// Whether the model could mean something with this line.
pub fn worth(line: &str) -> bool {
    (1..=LONGEST).contains(&line.split_whitespace().count())
}

/// The questions to ask: which command, with some of them in each question.
fn questions(commands: &[(String, String)]) -> Value {
    let parts = commands.chunks(OPTIONS - 1).enumerate().map(|(i, part)| {
        let mut options: serde_json::Map<String, Value> = [(TASK.into(), WORK.into())].into_iter().collect();
        options.extend(part.iter().map(|(name, means)| (name.clone(), means.as_str().into())));
        (format!("part{i}"), json!({ "type": "choice", "instructions": ASK, "criteria": options }))
    });
    let more = MORE.iter().map(|(name, ask, _)| (name.to_string(), json!({ "type": "noul", "instructions": ask })));
    Value::Object(parts.chain(more).collect())
}

/// The likeliest command in the answers, and how likely.
fn best(answers: &Value) -> Option<(String, f64)> {
    if MORE.iter().any(|(name, _, most)| answers[name]["noul"].as_f64().is_some_and(|yes| yes > *most)) {
        return None;
    }
    let each = answers.as_object()?.values().filter_map(|a| {
        let choice = a["choice"].as_str()?;
        Some((choice.to_owned(), a["probabilities"][choice].as_f64()?))
    });
    each.filter(|(name, p)| name != TASK && *p >= SURE).max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The name of the command this line means, if it means one. Slow the first time.
fn ask(model: &str, line: &str) -> Result<Option<String>, String> {
    let commands: Vec<(String, String)> = commands::APP
        .iter()
        .map(|(name, _, hint)| (name.to_string(), hint.to_string()))
        .chain(commands::now().iter().map(|c| (c.name.clone(), c.hint().to_owned())))
        .collect();
    let body = json!({ "model": model, "state": line, "keep_alive": "10m", "questions": questions(&commands) });
    let (status, answer) = json("POST", "/v1/systemone", &body.to_string(), Duration::from_secs(90))?;
    match status {
        200 => Ok(best(&answer["answers"]).map(|(name, _)| name)),
        _ => Err(format!("The local model did not answer: {}", answer["error"].as_str().unwrap_or("no reason given"))),
    }
}

#[derive(Debug)]
pub enum Job {
    Look(String),
    Ask(String, String),
    /// Loads it, so that the first question does not have to wait, and finds out whether it is quick enough.
    Warm(String),
}

#[derive(Debug, Clone)]
pub enum News {
    Health(Health),
    Heard(String, Result<Option<String>, String>),
}

/// Starts the one thread that talks to the model. It never ends, because an Ollama started by it ends
/// with it.
pub fn start(tell: impl Fn(News) + Send + 'static) -> Sender<Job> {
    let (jobs, work) = channel::<Job>();
    std::thread::spawn(move || {
        let mut server = None;
        for job in work {
            match job {
                Job::Look(model) => tell(News::Health(look(&model, &mut server))),
                Job::Ask(model, line) => {
                    let heard = ask(&model, &line);
                    tell(News::Heard(line, heard));
                }
                Job::Warm(model) => {
                    let loaded = ask(&model, "hello");
                    let start = Instant::now();
                    if loaded.is_ok() && ask(&model, "good morning").is_ok() && start.elapsed() > QUICK {
                        tell(News::Health(Health::Slow));
                    }
                }
            }
        }
    });
    jobs
}

/// Ollama, for as long as this thread runs.
fn serve() -> Option<Child> {
    let mut command = Command::new("ollama");
    command.arg("serve").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Safe: only a system call, between starting the process and its program.
    unsafe {
        command.pre_exec(|| match libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
    command.spawn().ok()
}

fn version() -> Result<String, String> {
    let (_, answer) = json("GET", "/api/version", "", Duration::from_secs(3))?;
    Ok(answer["version"].as_str().unwrap_or("0").to_owned())
}

/// The first one that runs our model.
pub const OLDEST: &str = "0.40.9";

fn is_new(version: &str) -> bool {
    let number = |v: &str| v.split(['.', '-']).take(3).map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    number(version) >= number(OLDEST)
}

/// Finds Ollama, starting it if needed, and looks for the model.
fn look(model: &str, server: &mut Option<Child>) -> Health {
    let mut found = version();
    let running = server.as_mut().is_some_and(|s| matches!(s.try_wait(), Ok(None)));
    if found.is_err() && !running {
        *server = serve();
        if server.is_none() {
            return Health::NoOllama;
        }
        let end = Instant::now() + Duration::from_secs(10);
        while found.is_err() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
            found = version();
        }
    }
    let Ok(version) = found else { return Health::NoOllama };
    if !is_new(&version) {
        return Health::Old(version);
    }
    let body = json!({ "model": model }).to_string();
    match json("POST", "/api/show", &body, Duration::from_secs(5)) {
        Ok((200, _)) => Health::Ready,
        Ok(_) => Health::Missing,
        Err(_) => Health::NoOllama,
    }
}

pub fn download(model: &str, mut far: impl FnMut(u32)) -> Result<(), String> {
    let body = json!({ "model": model }).to_string();
    let (_, answer) = send("POST", "/api/pull", &body, Duration::from_secs(120))?;
    let mut last = 0;
    for line in answer.lines() {
        let news: Value = serde_json::from_str(&line.map_err(|e| format!("The download stopped: {e}"))?).unwrap_or_default();
        if let Some(why) = news["error"].as_str() {
            return Err(format!("The download failed: {why}"));
        }
        if news["status"] == "success" {
            return Ok(());
        }
        let (done, all) = (news["completed"].as_f64().unwrap_or(0.0), news["total"].as_f64().unwrap_or(0.0));
        // The small files that come after the model would start over at 0.
        let percent = if all > 1e8 { (done / all * 100.0) as u32 } else { last };
        if percent > last {
            last = percent;
            far(percent);
        }
    }
    Err("The download stopped early.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_asked_about_and_the_surest_answer_counts() {
        let many: Vec<_> = (0..40).map(|i| (format!("c{i}"), "does it".to_owned())).collect();
        let questions = questions(&many);
        let sizes: Vec<_> = questions.as_object().unwrap().values().filter_map(|q| Some(q["criteria"].as_object()?.len())).collect();
        assert_eq!(sizes, [26, 16]);
        let answers = json!({
            "part0": { "choice": "clear", "probabilities": { "clear": 0.8 } },
            "part1": { "choice": "ship it", "probabilities": { "ship it": 0.95 } },
            "part2": { "choice": "task", "probabilities": { "task": 0.99 } },
        });
        assert_eq!(best(&answers).unwrap().0, "ship it");
        let more = |yes: f64| json!({ "part0": { "choice": "clear", "probabilities": { "clear": 0.9 } }, "names": { "noul": yes } });
        assert!(best(&more(0.1)).is_some() && best(&more(0.5)).is_none());
        assert_eq!(best(&json!({ "part0": { "choice": "clear", "probabilities": { "clear": 0.4 } } })), None);
    }

    #[test]
    fn versions_and_lengths() {
        assert!(is_new("0.40.26") && is_new("0.41.0-rc1") && is_new("1.0.0") && !is_new("0.20.5") && !is_new("0.40.8"));
        assert!(worth("wipe everyone's memory") && !worth(" ") && !worth(&"word ".repeat(20)));
    }

    #[test]
    #[ignore]
    fn real_model() {
        let model = std::env::var("AIDE_MODEL").unwrap_or(crate::look::MODEL.into());
        ask(&model, "hello").unwrap();
        let (mut right, mut all, mut wrong, mut lines) = (0, 0, 0, 0);
        let start = Instant::now();
        for line in include_str!("../model-lines.txt").lines().filter(|l| !l.starts_with('#')) {
            let (means, line) = line.split_once('|').unwrap();
            // Spelling mistakes do not get to the model.
            let to = crate::order::To { free: vec![2], here: vec![3] };
            let mended = crate::order::exact(line, &to).or_else(|| crate::order::misspelled(line, &to));
            let found = match mended.filter(|o| !matches!(o, crate::order::Order::Tell(..))) {
                Some(crate::order::Order::Run(_, command)) => command.name,
                Some(order) => order.verb().to_owned(),
                None => ask(&model, line).unwrap().unwrap_or(TASK.into()),
            };
            lines += 1;
            all += usize::from(means != TASK);
            right += usize::from(means != TASK && found == means);
            wrong += usize::from(found != TASK && found != means);
            if found != means {
                println!("{line}: {found}, not {means}");
            }
        }
        println!("{model}: {right} of {all} commands, {wrong} of {lines} lines wrongly acted on, {:?} each", start.elapsed() / lines);
        assert!(right * 10 >= all * 7 && wrong * 20 <= lines as usize);
    }
}
