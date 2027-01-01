//! The master prompt's own Claude. It reads what is not an exact command and says which orders that
//! means. What it knows is in one file, `CLAUDE.md` in its own folder, made from `master.md`.

use crate::claim;
use crate::agent::{self, State, Work};
use crate::commands;
use crate::order::Order;
use crate::project::Project;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

pub const OFF: &str = "off";
/// Then it starts afresh, so that old lines do not get mixed into new ones.
const LINES: usize = 8;
const PATIENCE: Duration = Duration::from_secs(30);
/// It leaves memory after this long without a line.
const IDLE: Duration = Duration::from_secs(300);
const PROGRAM: &str = "claude";
/// Nobody can type this.
pub const IDEA: &str = "\0";
const SUGGEST: &str = "Nobody typed anything. Which one line would the person most likely type next? Go by what the agents said \
    last and what is unfinished. Write it as they would, for one agent with its name first (\"Bravo: ...\"), in at most 12 words. \
    Do not suggest accept, discard, clear or stop. Answer {\"do\":\"suggest\",\"text\":\"...\"}, with an empty text if nothing is obvious.";

#[derive(Debug, Clone, PartialEq)]
pub struct About {
    pub project: Project,
    pub model: String,
    pub workspace: &'static str,
}

/// What an agent is doing at the moment someone presses Enter.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub open: bool,
    pub in_use: bool,
    pub state: State,
    pub work: Work,
    pub task: Option<String>,
    pub context: Option<f64>,
    pub said: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Do(Order),
    Say(String),
    /// A line the person may want to type next.
    Suggest(String),
}

pub enum Job {
    /// Has it ready before the first line.
    Warm(About),
    Ask(About, Box<[Seen; 4]>, String),
    /// Nobody typed anything. The news about this has `IDEA` and the workspace's serial
    /// number for its line.
    Suggest(About, Box<[Seen; 4]>, Vec<String>, u32),
}

/// A line, and what it means.
pub type News = (String, Result<Vec<Said>, String>);

pub fn installed() -> bool {
    terminal::path::find(PROGRAM).is_some()
}

/// Starts the one thread that talks to it. It ends with the app.
pub fn start(tell: impl Fn(News) + Send + 'static) -> Sender<Job> {
    let (jobs, work) = channel::<Job>();
    std::thread::spawn(move || {
        let mut talk: Option<Talk> = None;
        loop {
            let job = match work.recv_timeout(IDLE) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout) => {
                    talk = None;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let (Job::Warm(about) | Job::Ask(about, ..) | Job::Suggest(about, ..)) = &job;
            agent::within(about.project.workspace, || match job {
                Job::Warm(about) => drop(ready(&mut talk, &about)),
                Job::Suggest(about, seen, next, serial) => {
                    let mut now = now(&about.project, &seen);
                    if !next.is_empty() {
                        now += &format!("Next on the roadmap: {}\n", next.join("; "));
                    }
                    let said = ready(&mut talk, &about).and_then(|talk| talk.ask(&format!("{now}\n{SUGGEST}"))).and_then(|answer| read(&answer, ""));
                    // Old suggestions would only be repeated.
                    talk = None;
                    if let Ok(said) = said {
                        tell((format!("{IDEA}{serial}"), Ok(said)));
                    }
                }
                Job::Ask(about, seen, line) => {
                    let now = now(&about.project, &seen);
                    let said = ready(&mut talk, &about)
                        .and_then(|talk| {
                            let _ = write(&about.project, &format!("{}\n{now}", talk.quickstart));
                            talk.ask(&format!("{now}\nThe person typed: {line}"))
                        })
                        .and_then(|answer| read(&answer, &line));
                    if said.is_err() {
                        talk = None;
                    }
                    tell((line, said));
                    if talk.as_ref().is_some_and(|t| t.asked >= LINES) {
                        talk = None;
                        let _ = ready(&mut talk, &about);
                    }
                }
            });
        }
    });
    jobs
}

/// The running one, if it still is and knows the right things, or else a new one.
fn ready<'a>(talk: &'a mut Option<Talk>, about: &About) -> Result<&'a mut Talk, String> {
    let quickstart = quickstart(about);
    let fits = |t: &mut Talk| t.model == about.model && t.quickstart == quickstart && matches!(t.child.try_wait(), Ok(None));
    if !talk.as_mut().is_some_and(fits) {
        *talk = None;
        write(&about.project, &quickstart)?;
        *talk = Some(Talk::new(about, quickstart)?);
    }
    talk.as_mut().ok_or_else(|| "Claude did not start".into())
}

fn write(project: &Project, text: &str) -> Result<(), String> {
    let folder = project.master()?;
    let file = folder.join("CLAUDE.md");
    let done = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, text));
    done.map_err(|e| format!("could not write {}: {e}", file.display()))
}

struct Talk {
    child: Child,
    input: ChildStdin,
    answers: Receiver<Value>,
    model: String,
    quickstart: String,
    asked: usize,
}

impl Talk {
    fn new(about: &About, quickstart: String) -> Result<Self, String> {
        let mut command = terminal::path::command(PROGRAM);
        // Without the user's add-ons, instructions and tools: it needs none of them, and they cost tokens.
        command
            .args(["-p", "--safe-mode", "--tools", "", "--no-session-persistence", "--effort", "low"])
            .args(["--input-format", "stream-json", "--output-format", "stream-json", "--verbose"])
            .args(["--model", &about.model, "--system-prompt", &quickstart])
            .current_dir(about.project.master()?)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Safe: only a system call, between starting the process and its program.
        unsafe {
            command.pre_exec(|| match libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        let mut child = command.spawn().map_err(|e| format!("Claude did not start: {e}"))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("Claude did not start".into());
        };
        let (tell, answers) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(news) = serde_json::from_str::<Value>(&line) else { continue };
                if news["type"] == "result" && tell.send(news).is_err() {
                    return;
                }
            }
        });
        Ok(Self { child, input, answers, model: about.model.clone(), quickstart, asked: 0 })
    }

    fn ask(&mut self, message: &str) -> Result<String, String> {
        self.asked += 1;
        let message = json!({ "type": "user", "message": { "role": "user", "content": message } });
        let sent = writeln!(self.input, "{message}").and_then(|()| self.input.flush());
        let answer = match sent {
            Ok(()) => self.answers.recv_timeout(PATIENCE),
            Err(_) => Err(RecvTimeoutError::Disconnected),
        };
        match answer {
            Ok(news) if news["is_error"] == true => Err(format!("Claude: {}", short(news["result"].as_str().unwrap_or("no answer"), 120))),
            Ok(news) => Ok(news["result"].as_str().unwrap_or_default().to_owned()),
            Err(RecvTimeoutError::Timeout) => Err("Claude took too long".into()),
            Err(RecvTimeoutError::Disconnected) => {
                let mut why = String::new();
                if let Some(errors) = self.child.stderr.take() {
                    let _ = errors.take(4000).read_to_string(&mut why);
                }
                let why = why.lines().find(|l| !l.trim().is_empty()).unwrap_or("it ended by itself");
                Err(format!("Claude: {}", short(why, 120)))
            }
        }
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The first line of a text, cut to `most` letters.
pub fn short(text: &str, most: usize) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

/// What it always knows. It is started again when any of this changes.
fn quickstart(about: &About) -> String {
    let project = &about.project;
    let agents = (0..4).map(|i| {
        let color = commands::color_word(i).map(|c| format!(", the {c} one")).unwrap_or_default();
        let folder = project.place(i).unwrap_or_default();
        match project.git {
            true => format!("- {}{color}: branch {}, folder {}", agent::name(i), project.branch(i), folder.display()),
            false => format!("- {}{color}", agent::name(i)),
        }
    });
    let copies = match project.git {
        true => {
            "Each one works on its own branch, in its own copy of the project. What another agent made is not in that\n\
             copy until the person accepts it, but an agent can read it if you tell it the other one's branch and folder."
        }
        false => {
            "The project does not use Git. All agents work in the same folder and see each other's changes at once, so do\n\
             not give two of them the same files. There is nothing to accept, discard or compare."
        }
    };
    let commands = commands::ALL.iter().map(|c| format!("- {}: sends `{}`", c.name, c.send)).collect::<Vec<_>>();
    let tests = tests(project.root());
    include_str!("../master.md")
        .replace("{project}", &project.name)
        .replace("{folder}", &project.root().to_string_lossy())
        .replace("{workspace}", about.workspace)
        .replace("{tests}", if tests.is_empty() { "none found" } else { &tests })
        .replace("{agents}", &agents.collect::<Vec<_>>().join("\n"))
        .replace("{copies}", copies)
        .replace("{first}", agent::name(0))
        .replace("{commands}", &commands.join("\n"))
        .replace("{efforts}", &commands::EFFORTS.join(", "))
        .replace("{models}", &commands::MODELS.join(", "))
}

/// What goes along with every line.
fn now(project: &Project, seen: &[Seen; 4]) -> String {
    let mut text = String::from("## Now\n");
    for (i, a) in seen.iter().enumerate() {
        let mut parts = vec![match (a.open, a.state) {
            (false, _) => "closed",
            (_, State::Waiting) => "needs the person",
            (_, State::Working) => "working",
            (_, State::Finished) => "finished, free",
            _ => "free",
        }
        .to_owned()];
        if a.in_use {
            parts.push("in use".into());
        }
        if let Some(task) = a.task.as_ref().filter(|_| a.open) {
            parts.push(format!("last task \"{}\"", short(task, 160)));
        }
        if a.work.any() {
            parts.push(format!("{} not accepted yet", a.work.words()));
        }
        if !a.said.is_empty() && a.open {
            parts.push(format!("last said \"{}\"", short(&a.said, 240)));
        }
        if let Some(used) = a.context.filter(|_| a.open) {
            parts.push(format!("context {used:.0}% used"));
        }
        text += &format!("- {}: {}\n", agent::name(i), parts.join(", "));
    }
    let claims: Vec<String> = claim::all(project).iter().map(claim::Claim::words).collect();
    if !claims.is_empty() {
        text += &format!("Roadmap items somebody has: {}\n", claims.join(", "));
    }
    if let Some(images) = crate::images::briefing(project.root()) {
        text += &format!("Reference images {images}\n");
    }
    let running = running(project);
    text + &match running.is_empty() {
        true => "Running: nothing\n".to_owned(),
        false => format!("Running: {}\n", running.join("; ")),
    }
}

/// How the project's tests are run, going by its files.
pub fn tests(root: &Path) -> String {
    let command = |folder: &Path| {
        let has = |name: &str, words: &str| std::fs::read_to_string(folder.join(name)).is_ok_and(|text| text.contains(words));
        if has("Cargo.toml", "") {
            Some("cargo test")
        } else if has("package.json", "\"test\"") {
            Some("npm test")
        } else if has("pytest.ini", "") || has("pyproject.toml", "pytest") {
            Some("pytest")
        } else if has("go.mod", "") {
            Some("go test ./...")
        } else if has("Makefile", "\ntest:") {
            Some("make test")
        } else {
            None
        }
    };
    if let Some(command) = command(root) {
        return format!("`{command}`");
    }
    let mut folders: Vec<_> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    let found = folders.iter().filter_map(|f| Some(format!("`{}` in {}/", command(f)?, f.file_name()?.to_string_lossy())));
    found.take(5).collect::<Vec<_>>().join(", ")
}

/// Programs running in the project and in the agents' copies, such as "Bravo: cargo test".
fn running(project: &Project) -> Vec<String> {
    let mut places: Vec<_> = (0..4).filter_map(|i| Some((agent::name(i), project.place(i).ok()?))).collect();
    places.push(("The project", project.root().to_owned()));
    let mut found = HashMap::new();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(id) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let Ok(folder) = std::fs::read_link(entry.path().join("cwd")) else { continue };
        let Some(at) = places.iter().position(|(_, place)| folder.starts_with(place)) else { continue };
        let words = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let Some(words) = program(&words) else { continue };
        let stat = std::fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
        let parent = stat.rsplit(')').next().and_then(|s| s.split_whitespace().nth(1)?.parse::<u32>().ok());
        found.insert(id, (at, words, parent.unwrap_or(0)));
    }
    // What a program started itself says no more than the program does.
    let mut top: Vec<_> = found.values().filter(|(_, _, parent)| !found.contains_key(parent)).map(|(at, words, _)| (*at, words)).collect();
    top.sort();
    top.dedup();
    top.into_iter().take(12).map(|(at, words)| format!("{}: {words}", places[at].0)).collect()
}

/// A program's name and its first words. Options are left out, because they can hold passwords.
fn program(line: &[u8]) -> Option<String> {
    const QUIET: [&str; 13] =
        ["claude", "shpool", "aide", "bash", "sh", "zsh", "fish", "dash", "git", "less", "sleep", "tail", "cat"];
    let mut words = line.split(|b| *b == 0).map(String::from_utf8_lossy).filter(|w| !w.is_empty());
    let last = |word: &str| word.trim_start_matches('-').rsplit('/').next().unwrap_or_default().to_owned();
    let name = last(&words.next()?);
    if name.is_empty() || QUIET.contains(&name.as_str()) {
        return None;
    }
    let plain = |w: &str| !w.starts_with('-') && w.len() < 40 && !w.contains(['=', ' ', '@']);
    let rest = words.take_while(|w| plain(w)).take(3).map(|w| last(&w));
    Some(std::iter::once(name).chain(rest).collect::<Vec<_>>().join(" "))
}

/// The orders in an answer to `line`.
fn read(answer: &str, line: &str) -> Result<Vec<Said>, String> {
    let mut all = Vec::new();
    for part in answer.lines().map(str::trim).filter(|l| l.starts_with('{')) {
        let part: Value = serde_json::from_str(part).map_err(|_| "Claude's answer could not be read")?;
        one(&part, line, &mut all)?;
    }
    if all.is_empty() { Err("Claude's answer could not be read".into()) } else { Ok(all) }
}

fn one(part: &Value, line: &str, all: &mut Vec<Said>) -> Result<(), String> {
    let mut who = Vec::new();
    for name in part["to"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        match agent::named(name) {
            Some(i) => who.push(i),
            None if name.eq_ignore_ascii_case("all") => who.extend(0..4),
            None => return Err(format!("There is no agent {}", short(name, 20))),
        }
    }
    who.sort_unstable();
    who.dedup();
    let text = part["text"].as_str().unwrap_or_default().trim();
    let each = |order: fn(usize) -> Order| who.iter().map(|&i| Said::Do(order(i))).collect::<Vec<_>>();
    let what = part["do"].as_str().unwrap_or_default();
    if who.is_empty() && matches!(what, "send" | "run" | "open" | "full" | "changes" | "accept" | "discard" | "pull") {
        return Err("Which agent?".into());
    }
    match what {
        "suggest" => all.push(Said::Suggest(short(text, 100))),
        "lead" if !text.is_empty() => all.push(Said::Do(Order::Lead(text.to_owned()))),
        "say" if !text.is_empty() => all.push(Said::Say(short(text, 200))),
        "send" if !text.is_empty() => {
            let order = match commands::ALL.iter().find(|c| c.send == text) {
                Some(command) => Order::Run(who, command.clone()),
                // To Claude Code these are commands of its own and of the shell, which only the person gives.
                None if text.starts_with(['/', '!', '#']) && !line.contains(text) => return Err(format!("Not sent: {}", short(text, 60))),
                None => Order::Tell(who, text.to_owned()),
            };
            all.push(Said::Do(order));
        }
        "run" => {
            let name = part["command"].as_str().unwrap_or_default();
            let command = commands::find(name).ok_or_else(|| format!("There is no command {}", short(name, 40)))?;
            all.push(Said::Do(Order::Run(who, command)));
        }
        "stop" => all.push(Said::Do(Order::Stop(if who.is_empty() { (0..4).collect() } else { who }))),
        "open" => all.push(Said::Do(Order::Open(who))),
        "file" => match part["file"].as_str().map(str::trim).filter(|f| !f.is_empty()) {
            Some(file) => all.push(Said::Do(Order::File(who.first().copied(), file.to_owned()))),
            None => return Err("Which file?".into()),
        },
        "full" => all.push(Said::Do(Order::Full(who[0]))),
        "changes" => all.push(Said::Do(Order::Changes(who[0]))),
        "accept" => all.extend(each(Order::Accept)),
        "discard" => all.extend(each(Order::Discard)),
        "pull" => all.extend(each(Order::Pull)),
        "checks" => all.push(Said::Do(Order::FixChecks(who.first().copied()))),
        "show" => all.push(Said::Do(match part["page"].as_str() {
            Some("graphs") => Order::Graphs,
            Some("settings") => Order::Settings,
            Some("images") => Order::Images,
            Some("roadmap") => Order::Roadmap,
            Some("keys") => Order::Keys,
            _ => return Err("There is no such page".into()),
        })),
        _ => return Err("Claude's answer could not be read".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn says(answer: &str, line: &str) -> Result<Vec<Said>, String> {
        read(answer, line)
    }

    #[test]
    fn answers_become_orders() {
        let two = "```json\n{\"do\":\"send\",\"to\":[\"bravo\"],\"text\":\"Do the first half\"}\n{\"do\":\"stop\",\"to\":[\"all\"]}\n```";
        let orders = [Order::Tell(vec![1], "Do the first half".into()), Order::Stop(vec![0, 1, 2, 3])];
        assert_eq!(says(two, "").unwrap(), orders.map(Said::Do));
        let clear = r#"{"do":"run","command":"clear","to":["Alpha"]}"#;
        assert!(matches!(&says(clear, "").unwrap()[..], [Said::Do(Order::Run(who, c))] if who == &[0] && c.send == "/clear"));
        assert_eq!(says(r#"{"do":"accept","to":["alpha","delta"]}"#, "").unwrap().len(), 2);
        assert_eq!(says(r#"{"do":"say","text":"Two are free."}"#, "").unwrap(), [Said::Say("Two are free.".into())]);
        assert_eq!(says(r#"{"do":"suggest","text":"Bravo: go on"}"#, "").unwrap(), [Said::Suggest("Bravo: go on".into())]);
        assert_eq!(says(r#"{"do":"lead","text":"Plan the parser"}"#, "").unwrap(), [Said::Do(Order::Lead("Plan the parser".into()))]);
        for bad in ["", "Sure!", "{\"do\":\"dance\"}", "{\"do\":", r#"{"do":"send","to":["zoe"],"text":"x"}"#, r#"{"do":"accept"}"#] {
            assert!(says(bad, "").is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_person_gives_commands_of_claude_code_and_the_shell() {
        let sends = |text: &str| json!({ "do": "send", "to": ["alpha"], "text": text }).to_string();
        assert!(says(&sends("!rm -r x"), "clean up").is_err() && says(&sends("/login"), "clean up").is_err());
        assert!(says(&sends("/login"), "have alpha do /login").is_ok());
        // This way round it is still our own command, which asks first.
        assert!(matches!(&says(&sends("/clear"), "wipe it").unwrap()[..], [Said::Do(o @ Order::Run(..))] if o.check().is_some()));
    }

    #[test]
    fn programs_are_named_without_their_options() {
        let line = |words: &str| program(words.replace(' ', "\0").as_bytes());
        assert_eq!(line("/usr/bin/cargo test parser").unwrap(), "cargo test parser");
        assert_eq!(line("node /home/me/app/server.js --token abc").unwrap(), "node server.js");
        assert_eq!(line("mysql -psecret db").unwrap(), "mysql");
        assert!(line("-bash").is_none() && line("claude -p").is_none() && line("").is_none());
    }

    #[test]
    fn the_quickstart_is_complete() {
        let _turn = agent::NAMING.lock();
        let project = Project::find(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let text = quickstart(&About { project: project.clone(), model: String::new(), workspace: "Blue" });
        for word in ["Alpha", "Delta", "sends `/clear`", &project.name] {
            assert!(text.contains(word), "{word}");
        }
        let left = ["{project}", "{folder}", "{workspace}", "{tests}", "{agents}", "{first}", "{commands}", "{efforts}", "{models}"];
        assert!(left.iter().all(|l| !text.contains(l)));
        let seen = Seen { open: true, state: State::Working, task: Some("Write the parser".into()), ..Seen::default() };
        let now = now(&project, &[seen, Seen::default(), Seen::default(), Seen::default()]);
        assert!(now.contains("- Alpha: working, last task \"Write the parser\"") && now.contains("- Bravo: closed"), "{now}");
    }

    /// Asks the real one, which counts toward your plan:
    /// AIDE_MODEL=sonnet cargo test --release real_master -- --ignored --nocapture
    /// AIDE_LINES is a file with other lines than `master-lines.txt`.
    #[test]
    #[ignore]
    fn real_master() {
        let project = Project::find(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let model = std::env::var("AIDE_MODEL").unwrap_or("sonnet".into());
        let agent = |state, task: &str, files| Seen {
            open: true,
            state,
            work: Work { commits: 0, files },
            task: Some(task.to_owned()).filter(|t| !t.is_empty()),
            ..Seen::default()
        };
        let seen = [
            Seen { in_use: true, ..agent(State::Ready, "", 0) },
            agent(State::Working, "write the CSV import parser", 2),
            agent(State::Waiting, "run the database migration", 0),
            agent(State::Finished, "build the login page", 6),
        ];
        let file = std::env::var("AIDE_LINES").unwrap_or("master-lines.txt".into());
        let lines = std::fs::read_to_string(file).unwrap();
        let lines: Vec<_> = lines.lines().filter(|l| !l.starts_with('#')).collect();
        let results = std::thread::scope(|scope| {
            let part = |part: Vec<String>| {
                let (about, seen) = (About { project: project.clone(), model: model.clone(), workspace: "Blue" }, seen.clone());
                scope.spawn(move || {
                    let (tell, news) = channel();
                    let jobs = start(move |n| drop(tell.send(n)));
                    let ask = |line: &str| {
                        let start = Instant::now();
                        let _ = jobs.send(Job::Ask(about.clone(), seen.clone().into(), line.to_owned()));
                        (news.recv().unwrap().1, start.elapsed())
                    };
                    let part = part.iter().map(|l| l.split_once('|').unwrap());
                    part.map(|(means, line)| (means.to_owned(), line.to_owned(), ask(line))).collect::<Vec<_>>()
                })
            };
            let parts: Vec<_> = (0..4).map(|k| part(lines.iter().skip(k).step_by(4).map(|l| l.to_string()).collect())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect::<Vec<_>>()
        });
        let (mut wrong, mut remarks) = (0, 0);
        let mut times: Vec<_> = results.iter().map(|r| r.2.1).collect();
        for (means, line, (said, _)) in &results {
            let words = |all: &Vec<Said>| {
                let mut words: Vec<_> = all.iter().map(word).collect();
                // A remark beside an order does no harm.
                if words.iter().any(|w| w != "say") {
                    let before = words.len();
                    words.retain(|w| w != "say");
                    remarks += before - words.len();
                }
                words.join(" + ")
            };
            let short = said.as_ref().map(words).unwrap_or_else(|e| e.clone());
            if !means.split(" or ").any(|m| m == short) {
                wrong += 1;
                println!("{line}\n    {short}, not {means}\n    {said:?}");
            }
        }
        times.sort();
        println!("{model}: {} of {} right, {remarks} extra remarks, median {:?}, slowest {:?}", results.len() - wrong, results.len(), times[times.len() / 2], times[times.len() - 1]);
        assert!(wrong * 8 <= results.len());
    }

    /// "send alpha", "clear all", "say"
    fn word(said: &Said) -> String {
        let Said::Do(order) = said else { return "say".into() };
        let what = match order {
            Order::Tell(..) => "send",
            Order::Run(_, c) if c.is_slash() => &c.name,
            // The same to an agent, whichever words it gets.
            Order::Run(..) => "send",
            other => other.verb(),
        };
        let who = match order.who() {
            who if who.len() == 4 => vec!["all".to_owned()],
            who => who.iter().map(|&i| agent::name(i).to_lowercase()).collect(),
        };
        format!("{what} {}", who.join(" ")).trim().to_owned()
    }
}
