//! Reads what is typed in the master prompt. Exact commands and lines that begin with a name run at
//! once and need no AI. The rest is for the master prompt's own Claude: see `master.rs`.

use crate::agent;
use crate::commands::{self, Command, agent_word};

#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Tell(Vec<usize>, String),
    Run(Vec<usize>, Command),
    Stop(Vec<usize>),
    Open(Vec<usize>),
    Full(usize),
    Changes(usize),
    Accept(usize),
    Discard(usize),
    Graphs,
    Settings,
    Images,
    Roadmap,
    Keys,
    Which(&'static str),
    /// A file for the user's editor, from the copy of that agent, or of the one in use.
    File(Option<usize>, String),
    /// Puts an agent's work on GitHub as a pull request.
    Pull(usize),
    /// Has the agent look into checks that failed on GitHub. Its own ones, or those of the project's branch.
    FixChecks(Option<usize>),
    /// For agent 1 to work out with the others.
    Lead(String),
}

/// Who gets a line without a name.
#[derive(Debug, Clone, PartialEq)]
pub struct To {
    pub free: Vec<usize>,
    pub here: Vec<usize>,
}

fn everyone() -> Vec<usize> {
    (0..4).collect()
}

fn is_all(word: &str) -> bool {
    matches!(word, "all" | "everyone" | "everybody" | "everything")
}

fn words(line: &str) -> Vec<String> {
    let words = line.split(|c: char| c.is_whitespace() || matches!(c, ',' | '&' | '+'));
    words.map(|w| w.trim_matches(['.', '!', '?', ':']).to_lowercase()).filter(|w| !w.is_empty()).collect()
}

/// "alpha", "2", "bravo and delta", "the purple one" or "all", and nothing else.
fn agents(line: &str) -> Option<Vec<usize>> {
    let words = words(line);
    match target(&words) {
        (0, who) => who,
        _ => None,
    }
}

/// Which agents a line ends with, and how many words come before them.
fn target(words: &[String]) -> (usize, Option<Vec<usize>>) {
    let mut who = Vec::new();
    let mut start = words.len();
    for (i, word) in words.iter().enumerate().rev() {
        if is_all(word) {
            who.extend(0..4);
            start = i;
        } else if let Some(agent) = agent_word(word) {
            who.push(agent);
            start = i;
        } else if !matches!(word.as_str(), "and" | "the" | "one" | "agent" | "agents" | "of" | "them") {
            break;
        }
    }
    if who.is_empty() {
        return (words.len(), None);
    }
    while start > 0 && matches!(words[start - 1].as_str(), "on" | "for" | "in" | "with" | "to" | "from" | "the") {
        start -= 1;
    }
    who.sort_unstable();
    who.dedup();
    (start, Some(who))
}

/// Without Claude, `to` gets what has no name in it.
pub fn read(line: &str, to: &To) -> Option<Order> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    if let Some((names, message)) = line.split_once(':')
        && message.trim().is_empty()
        && agents(names).is_some()
    {
        return None;
    }
    Some(exact(line, to).unwrap_or_else(|| Order::Tell(to.free.clone(), line.to_owned())))
}

/// What this means without any guessing, if it is a command or says who it is for.
pub fn exact(line: &str, to: &To) -> Option<Order> {
    let line = line.trim();
    if let Some((names, message)) = line.split_once(':')
        && let Some(who) = agents(names)
    {
        return Some(told(who, message.trim()));
    }
    // Claude Code's own commands are about what is going on.
    if line.starts_with('/') {
        return Some(Order::Tell(to.here.clone(), line.to_owned()));
    }
    if let Some(order) = known(line, to).or_else(|| file(line)) {
        return Some(order);
    }
    if let Some((who, message)) = addressed(line) {
        return Some(told(who, &message));
    }
    leads(line).then(|| Order::Lead(line.to_owned()))
}

/// Whether a line that nobody typed may be offered to the user. Nothing that throws away work or a
/// conversation, and no commands of Claude Code or the shell.
pub fn suggests(line: &str) -> bool {
    let nobody = To { free: Vec::new(), here: Vec::new() };
    match exact(line, &nobody) {
        Some(Order::Tell(who, message)) => !who.is_empty() && crate::crew::refused(&message).is_none(),
        Some(Order::Run(who, command)) => !who.is_empty() && command.send != "/clear",
        Some(Order::Lead(_) | Order::Changes(_)) => true,
        _ => false,
    }
}

/// Whether a line is work for all of them, which agent 1 sorts out first.
fn leads(line: &str) -> bool {
    let words = words(line);
    let first = words.iter().map(String::as_str).find(|w| !matches!(*w, "please" | "let's" | "lets" | "let" | "us"));
    words.len() > 1 && first.is_some_and(|w| matches!(w, "plan" | "discuss" | "delegate" | "research" | "coordinate" | "brainstorm"))
}

/// "stop" to Bravo is "stop bravo", and anything unknown is a message.
fn told(who: Vec<usize>, message: &str) -> Order {
    let to = To { free: who.clone(), here: who.clone() };
    let words = words(message);
    let known = match &words[..] {
        [one] => app(one, Some(who.clone())),
        _ => None,
    };
    let known = known.or_else(|| Some(Order::Run(to.here, commands::find(message)?)));
    known.unwrap_or_else(|| Order::Tell(who, message.to_owned()))
}

fn known(line: &str, to: &To) -> Option<Order> {
    let words = words(line);
    // "test everything" is one command. "clear all" is another one, for everybody.
    if words.last().is_some_and(|w| w != "all")
        && let Some(command) = commands::find(line)
    {
        return Some(Order::Run(to.here.clone(), command));
    }
    let (start, who) = target(&words);
    let short: Vec<&str> = words[..start].iter().map(String::as_str).collect();
    let one = match short[..] {
        [one] => Some(one),
        // "show graphs", "open the settings"
        ["show" | "open" | "close" | "hide", .., page] if short.len() <= 3 && who.is_none() => {
            Some(page).filter(|p| page_word(p))
        }
        _ => None,
    };
    if let Some(order) = one.and_then(|one| app(one, who.clone())) {
        return Some(order);
    }
    match short[..] {
        ["pr"] | ["pull", "request"] | ["open" | "make" | "create", .., "pr"] | ["open" | "make" | "create", .., "pull", "request"] if short.len() < 5 => {
            return Some(match who.as_deref() {
                Some(&[i]) => Order::Pull(i),
                _ => Order::Which("pull request"),
            });
        }
        ["fix", "checks"] | ["fix", "the" | "github", "checks"] => return Some(Order::FixChecks(who.and_then(|w| w.first().copied()))),
        _ => {}
    }
    Some(Order::Run(who?, commands::find(&short.join(" "))?))
}

/// "open src/main.rs:20", "show main.rs from bravo". A name with more words around it is a message.
fn file(line: &str) -> Option<Order> {
    let mut words = line.split_whitespace();
    if !matches!(words.next()?.to_lowercase().as_str(), "open" | "show" | "edit") {
        return None;
    }
    let name = words.next()?.trim_matches(['"', '\'', '`']).trim_end_matches(['.', '?', '!', ',']);
    let rest: Vec<&str> = words.collect();
    let who = match rest[..] {
        [] => None,
        ["from" | "of" | "in" | "on", who] => Some(agent_word(&who.to_lowercase())?),
        _ => return None,
    };
    let named = name.contains(['.', '/']) && name.contains(char::is_alphanumeric) && !name.contains("://");
    named.then(|| Order::File(who, name.to_owned()))
}

fn page_word(word: &str) -> bool {
    matches!(word, "graphs" | "settings" | "images" | "roadmap" | "changelog" | "keys" | "shortcuts")
}

fn app(word: &str, who: Option<Vec<usize>>) -> Option<Order> {
    let page = match word {
        "graphs" => Some(Order::Graphs),
        "settings" => Some(Order::Settings),
        "images" => Some(Order::Images),
        "roadmap" | "changelog" => Some(Order::Roadmap),
        "keys" | "shortcuts" => Some(Order::Keys),
        _ => None,
    };
    if page.is_some() {
        return page.filter(|_| who.is_none());
    }
    let one = |order: fn(usize) -> Order, name| match who.as_deref() {
        Some(&[i]) => order(i),
        _ => Order::Which(name),
    };
    Some(match word {
        "stop" => Order::Stop(who.unwrap_or_else(everyone)),
        "open" => Order::Open(who?),
        "full" => one(Order::Full, "full"),
        "changes" => one(Order::Changes, "changes"),
        "accept" => one(Order::Accept, "accept"),
        "discard" => one(Order::Discard, "discard"),
        _ => return None,
    })
}

/// "bravo, use CSV", "tell alpha and delta to stop guessing", "have everyone run the tests". A
/// number is not a name here, and a colour or "all" only after a verb that needs a person: "make all
/// tests pass", "blue buttons look odd".
fn addressed(line: &str) -> Option<(Vec<usize>, String)> {
    let mut words = line.split_whitespace().peekable();
    let plain = |w: &str| w.trim_end_matches([',', ':']).to_lowercase();
    let verb = words.peek().map(|w| plain(w)).filter(|w| {
        matches!(w.as_str(), "tell" | "ask" | "have" | "get" | "let" | "hey" | "make")
    });
    if verb.is_some() {
        words.next();
    }
    let person = matches!(verb.as_deref(), Some("tell" | "ask" | "hey"));
    let mut who = Vec::new();
    while let Some(&raw) = words.peek() {
        let word = plain(raw);
        let number = word.parse::<usize>().is_ok();
        let color = agent::named(&word).is_none() && !number;
        match agent_word(&word).filter(|_| !number && (!color || person || raw.ends_with(','))) {
            Some(i) => who.push(i),
            None if matches!(word.as_str(), "everyone" | "everybody") || word == "all" && person => who.extend(0..4),
            None if matches!(word.as_str(), "and" | "&" | "one" | "agent" | "agents") && !who.is_empty() => {}
            None if word == "the" && person && who.is_empty() => {}
            None => break,
        }
        words.next();
    }
    if matches!(verb.as_deref(), Some("tell" | "ask" | "get")) && words.peek() == Some(&"to") {
        words.next();
    }
    who.sort_unstable();
    who.dedup();
    let message = words.collect::<Vec<_>>().join(" ");
    (!who.is_empty() && !message.is_empty()).then_some((who, message))
}

impl Order {
    /// What Enter will do: the exact text of a command for agents, or what AIDE does. Nothing for a
    /// plain message, which is there to read already.
    pub fn verb(&self) -> &str {
        match self {
            Self::Tell(..) => "",
            Self::Run(_, command) => &command.send,
            Self::Stop(_) => "stop",
            Self::Open(_) => "open",
            Self::Full(_) => "full screen",
            Self::Changes(_) => "changes",
            Self::Accept(_) => "accept",
            Self::Discard(_) => "discard",
            Self::Graphs => "graphs",
            Self::Settings => "settings",
            Self::Images => "images",
            Self::Keys => "keys",
            Self::Roadmap => "roadmap",
            Self::Which(what) => what,
            Self::File(..) => "open in your editor",
            Self::Pull(_) => "pull request",
            Self::FixChecks(_) => "fix checks",
            Self::Lead(_) => "leads",
        }
    }

    pub fn who(&self) -> &[usize] {
        match self {
            Self::Tell(who, _) | Self::Run(who, _) | Self::Stop(who) | Self::Open(who) => who,
            Self::Full(i) | Self::Changes(i) | Self::Accept(i) | Self::Discard(i) => std::slice::from_ref(i),
            Self::File(who, _) | Self::FixChecks(who) => who.as_slice(),
            Self::Pull(i) => std::slice::from_ref(i),
            Self::Lead(_) => &[crate::crew::LEAD],
            Self::Graphs | Self::Settings | Self::Images | Self::Keys | Self::Roadmap | Self::Which(_) => &[],
        }
    }

    /// The exact command to put in the prompt first, when it was Claude that chose this. Discarding asks
    /// on the agent itself.
    pub fn check(&self) -> Option<String> {
        let name = match self {
            Self::Run(_, command) if command.send == "/clear" => &command.name,
            Self::Accept(_) => "accept",
            _ => return None,
        };
        let who = match self.who() {
            who if who.len() == 4 => "all".to_owned(),
            who => who.iter().map(|&i| agent::name(i)).collect::<Vec<_>>().join(", "),
        };
        Some(format!("{name} {who}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A free agent is Charlie, and Delta is in use.
    fn to() -> To {
        To { free: vec![2], here: vec![3] }
    }

    fn does(line: &str) -> String {
        match read(line, &to()) {
            Some(Order::Tell(who, what)) => format!("{who:?} {what}"),
            Some(Order::Run(who, command)) => format!("{who:?} <{}>", command.name),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn planning_goes_to_the_one_who_leads() {
        let _turn = agent::NAMING.lock();
        let to = To { free: vec![2], here: vec![2] };
        for line in ["plan the new parser", "Let's discuss how to split main.rs", "please research tray libraries", "delegate the open rows"] {
            assert_eq!(exact(line, &to), Some(Order::Lead(line.into())), "{line}");
        }
        assert!(matches!(exact("bravo: plan the parser", &to), Some(Order::Tell(who, _)) if who == [1]));
        assert_eq!(exact("the plan is wrong", &to), None);
        assert!(suggests("Bravo: fix the failing test") && suggests("plan the next release"));
        assert!(!suggests("accept bravo") && !suggests("clear all") && !suggests("Bravo: /login") && !suggests("Do something") && !suggests(""));
    }

    #[test]
    fn known_orders() {
        for (line, order) in [
            ("stop everything", "Some(Stop([0, 1, 2, 3]))"),
            ("Stop", "Some(Stop([0, 1, 2, 3]))"),
            ("stop bravo", "Some(Stop([1]))"),
            ("open charlie and 4", "Some(Open([2, 3]))"),
            ("accept 1", "Some(Accept(0))"),
            ("accept all", "Some(Which(\"accept\"))"),
            ("changes", "Some(Which(\"changes\"))"),
            ("Bravo: use CSV instead", "[1] use CSV instead"),
            ("delta, alpha: look at a: b", "[0, 3] look at a: b"),
            ("all: explain this", "[0, 1, 2, 3] explain this"),
            ("graphs", "Some(Graphs)"),
            ("show the graphs", "Some(Graphs)"),
            ("open settings", "Some(Settings)"),
            ("  ", "None"),
            ("bravo:", "None"),
            ("bravo, use CSV", "[1] use CSV"),
            ("tell Alpha and delta to stop guessing", "[0, 3] stop guessing"),
            ("bravo stop", "Some(Stop([1]))"),
            ("clear all", "[0, 1, 2, 3] <clear>"),
            ("Clear all agents.", "[0, 1, 2, 3] <clear>"),
            ("clear", "[3] <clear>"),
            ("compact bravo and charlie", "[1, 2] <compact>"),
            ("compact all", "[0, 1, 2, 3] <compact>"),
            ("run all tests", "[3] <run all tests>"),
            ("run the tests on bravo", "[1] <run all tests>"),
            ("have everyone run the tests", "[0, 1, 2, 3] <run all tests>"),
            ("status", "[3] <status>"),
            ("bravo: commit", "[1] <commit>"),
            ("tell bravo to compact", "[1] <compact>"),
            ("/compact keep the plan", "[3] /compact keep the plan"),
        ] {
            assert_eq!(does(line), order, "{line}");
        }
    }

    #[test]
    fn ordinary_sentences_go_to_the_free_agent() {
        for line in [
            "stop the server from crashing",
            "note: be careful",
            "open the file",
            "make all tests pass",
            "clear the cache when it starts",
            "blue buttons look odd",
            "make blue buttons bigger",
            "build a calculator",
            "test the parser with 2",
            "add settings",
        ] {
            assert_eq!(does(line), format!("[2] {line}"));
            assert!(exact(line, &to()).is_none(), "{line}");
        }
    }

    #[test]
    fn what_is_written_out_first() {
        let check = |line| read(line, &to()).unwrap().check();
        assert_eq!(check("clear all").as_deref(), Some("clear all"));
        assert_eq!(check("accept 2").as_deref(), Some("accept Bravo"));
        assert_eq!((check("compact all"), check("stop"), check("discard 1")), (None, None, None));
    }

    #[test]
    fn agents_can_be_renamed() {
        // The names are the same for the whole program.
        let _turn = agent::NAMING.lock();
        agent::rename(0, ["Alpha", "Bravo", "Charlie", "Zeta"]);
        for who in ["Zeta", "zeta", "delta"] {
            assert_eq!(does(&format!("{who}: hi")), "[3] hi", "{who}");
        }
        assert_eq!(read("stop zeta", &to()), Some(Order::Stop(vec![3])));
        assert_eq!(does("compact zeta"), "[3] <compact>");
        agent::rename(0, crate::project::AGENTS);
        assert!(agent::bad_name("two words").is_some() && agent::bad_name("All").is_some());
        assert!(agent::bad_name("7").is_some() && agent::bad_name("Zoë-2").is_none());
    }

    #[test]
    fn files_go_to_the_editor() {
        let _turn = agent::NAMING.lock();
        for (line, order) in [
            ("pull request alpha", Order::Pull(0)),
            ("open a pr for bravo", Order::Pull(1)),
            ("pull request", Order::Which("pull request")),
            ("fix checks", Order::FixChecks(None)),
            ("fix checks on charlie", Order::FixChecks(Some(2))),
        ] {
            assert_eq!(exact(line, &to()), Some(order), "{line}");
        }
        let file = |who, name: &str| Some(Order::File(who, name.into()));
        assert_eq!(super::file("open src/main.rs:20"), file(None, "src/main.rs:20"));
        assert_eq!(super::file("show `main.rs` from bravo"), file(Some(1), "main.rs"));
        for line in ["open delta", "open https://a.b", "open main.rs and fix it", "open ...", "open main.rs from nowhere", "read main.rs"] {
            assert_eq!(super::file(line), None, "{line}");
        }
    }
}
