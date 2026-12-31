//! Reads what is typed in the master prompt. Known commands run at once and need no AI. What is left
//! is a task for an agent, unless the local model finds that it means one of the commands.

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
    Roadmap,
    Keys,
    Which(&'static str),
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

/// `to` gets what has no name in it.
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
    if let Some(order) = known(line, to) {
        return Some(order);
    }
    let (who, message) = addressed(line)?;
    Some(told(who, &message))
}

/// A command with spelling mistakes: `exact`, once the words that are nearly one of its words are.
pub fn misspelled(line: &str, to: &To) -> Option<Order> {
    let known = commands::vocabulary();
    let mut changed = false;
    let mended = line.split_whitespace().map(|raw| {
        let word = raw.trim_matches([',', '.', '!', '?', ':']).to_lowercase();
        let length = word.chars().count();
        if length < 4 || known.contains(&word) || agent_word(&word).is_some() {
            return raw.to_owned();
        }
        let most = if length < 8 { 1 } else { 2 };
        let near = known.iter().filter(|k| k.len() > 3).map(|k| (apart(&word, k), k)).filter(|(far, _)| *far <= most).min();
        let Some((_, near)) = near else { return raw.to_owned() };
        changed = true;
        raw.to_lowercase().replace(&word, near)
    });
    let mended = mended.collect::<Vec<_>>().join(" ");
    exact(&mended, to).filter(|order| changed && !matches!(order, Order::Tell(..)))
}

/// How many letters were left out, added, changed or swapped with the next one.
fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut least = (rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1])).min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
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
    Some(Order::Run(who?, commands::find(&short.join(" "))?))
}

fn page_word(word: &str) -> bool {
    matches!(word, "graphs" | "settings" | "roadmap" | "changelog" | "keys" | "shortcuts")
}

fn app(word: &str, who: Option<Vec<usize>>) -> Option<Order> {
    let page = match word {
        "graphs" => Some(Order::Graphs),
        "settings" => Some(Order::Settings),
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

/// The agents a sentence is about, wherever they are in it.
fn mentioned(line: &str) -> Option<Vec<usize>> {
    let words = words(line);
    let mut who = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let word = word.trim_end_matches("'s");
        let next = words.get(i + 1).map_or("", String::as_str);
        let before = if i > 0 { words[i - 1].as_str() } else { "" };
        if matches!(word, "everyone" | "everybody")
            || word == "all" && (matches!(next, "of" | "agents" | "four" | "") || before == "you")
        {
            who.extend(0..4);
        } else if let Some(i) = agent::named(word) {
            who.push(i);
        } else if matches!(next, "one" | "agent") && word.parse::<usize>().is_err() {
            who.extend(agent_word(word));
        }
    }
    who.sort_unstable();
    who.dedup();
    (!who.is_empty()).then_some(who)
}

/// What a line does once the local model found the command it means, by that command's name.
pub fn meant(line: &str, name: &str, to: &To) -> Option<Order> {
    let who = mentioned(line);
    if commands::APP.iter().any(|(app, ..)| *app == name) {
        // Without one, "app" would not know what to open.
        return match (name, &who) {
            ("open", None) => None,
            ("graphs" | "settings" | "roadmap" | "keys", _) => app(name, None),
            _ => app(name, who),
        };
    }
    let command = commands::find(name)?;
    Some(Order::Run(who.unwrap_or_else(|| to.here.clone()), command))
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
            Self::Keys => "keys",
            Self::Roadmap => "roadmap",
            Self::Which(what) => what,
        }
    }

    pub fn who(&self) -> &[usize] {
        match self {
            Self::Tell(who, _) | Self::Run(who, _) | Self::Stop(who) | Self::Open(who) => who,
            Self::Full(i) | Self::Changes(i) | Self::Accept(i) | Self::Discard(i) => std::slice::from_ref(i),
            Self::Graphs | Self::Settings | Self::Keys | Self::Roadmap | Self::Which(_) => &[],
        }
    }

    /// The exact command to put in the prompt first, when this was not typed exactly: for what cannot
    /// be taken back, and for all that reaches an agent if it was the model that chose it (`loose`).
    pub fn check(&self, loose: bool) -> Option<String> {
        let name = match self {
            Self::Run(_, command) if loose || command.send == "/clear" => &command.name,
            Self::Stop(_) if loose => "stop",
            Self::Accept(_) => "accept",
            Self::Discard(_) => "discard",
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
            ("test everything", "[3] <run all tests>"),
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
    fn spelling_mistakes_in_commands() {
        for (line, sends, who) in [
            ("claer all", "/clear", &[0, 1, 2, 3][..]),
            ("comapct bravo", "/compact", &[1]),
            ("stauts", "Give me a short status update.", &[3]),
            ("rnu all tetss on chralie", "Run all tests.", &[2]),
            ("bravo: comit", "Commit your changes.", &[1]),
            ("commit yuor chnages please", "Commit your changes.", &[3]),
            ("disacrd bravo", "discard", &[1]),
        ] {
            // "rnu" is too short to say what it was.
            let found = misspelled(&line.replace("rnu", "run"), &to());
            assert_eq!(found.as_ref().map(|o| (o.verb(), o.who())), Some((sends, who)), "{line}");
        }
        for line in ["clear all", "fix the crash", "commit the parser", "tset the parser", "make a compcat layout", "bravo: use CSV"] {
            assert_eq!(misspelled(line, &to()), None, "{line}");
        }
    }

    #[test]
    fn a_meaning_found_by_the_model() {
        let order = |line, name| meant(line, name, &to());
        let clear = order("wipe everyone's memory", "clear").unwrap();
        assert_eq!((clear.verb(), clear.who().len(), clear.check(false).unwrap().as_str()), ("/clear", 4, "clear all"));
        let shrink = order("bravo is running out of room, shrink it", "compact").unwrap();
        assert_eq!((shrink.verb(), shrink.who(), shrink.check(false)), ("/compact", &[1][..], None));
        assert_eq!(shrink.check(true).unwrap(), "compact Bravo");
        let stop = order("everybody hold it", "stop").unwrap();
        assert_eq!((stop.check(true).as_deref(), stop.check(false)), (Some("stop all"), None));
        assert_eq!(read("compact Bravo", &to()), Some(shrink));
        // The agents get the command, not the words that led to it.
        let status = order("how is everyone doing", "status").unwrap();
        assert_eq!((status.verb(), status.who()), ("Give me a short status update.", &[0, 1, 2, 3][..]));
        assert_eq!(order("take alpha's work", "accept"), Some(Order::Accept(0)));
        assert_eq!(order("take it", "accept"), Some(Order::Which("accept")));
        assert_eq!(order("show me the charts", "graphs"), Some(Order::Graphs));
        assert_eq!(order("nonsense", "no such command"), None);
    }

    #[test]
    fn agents_can_be_renamed() {
        // Under names that no other test uses, because they are the same for the whole program.
        agent::rename([None, None, None, Some("Zeta")]);
        for who in ["Zeta", "zeta", "delta"] {
            assert_eq!(does(&format!("{who}: hi")), "[3] hi", "{who}");
        }
        assert_eq!(read("stop zeta", &to()), Some(Order::Stop(vec![3])));
        assert_eq!(does("compact zeta"), "[3] <compact>");
        agent::rename([None; 4]);
        assert!(agent::bad_name("two words").is_some() && agent::bad_name("All").is_some());
        assert!(agent::bad_name("7").is_some() && agent::bad_name("Zoë-2").is_none());
    }
}
