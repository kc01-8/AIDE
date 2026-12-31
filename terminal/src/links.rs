//! Web links and files on the screen: those a program marks as links, and addresses and paths in plain text.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use std::path::{Path, PathBuf};

/// Rows an address in plain text may be spread over.
const MOST: i32 = 12;

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Web(String),
    /// A file or folder that is there, and a line in it.
    File(PathBuf, Option<u32>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub to: Target,
    pub start: Point,
    pub end: Point,
}

impl Link {
    pub fn contains(&self, p: Point) -> bool {
        self.start <= p && p <= self.end
    }
}

/// Only what a browser opens. Anything else could start some other program.
fn safe(url: &str) -> bool {
    let start = url.split_once("://").map(|(scheme, rest)| (scheme.to_ascii_lowercase(), !rest.is_empty()));
    matches!(start, Some((s, true)) if s == "http" || s == "https") && !url.contains(|c: char| c.is_control() || c.is_whitespace())
}

/// The address at the letter `at`, with its first letter and the one after its last.
fn address(letters: &[char], at: usize) -> Option<(usize, usize)> {
    let ends = |c: char| c.is_whitespace() || c.is_control() || "<>\"{}|\\^`".contains(c) || ('\u{2500}'..='\u{259f}').contains(&c);
    let starts = |i: usize| ["http://", "https://"].iter().any(|s| letters[i..].iter().copied().take(s.len()).eq(s.chars()));
    let first = (0..=at).rev().take_while(|&i| !ends(letters[i])).filter(|&i| starts(i)).last()?;
    let mut end = letters[first..].iter().position(|&c| ends(c)).map_or(letters.len(), |n| first + n);
    // What closes the sentence around it does not belong to it.
    while let Some(&last) = letters[first..end].last() {
        let count = |c: char| letters[first..end].iter().filter(|&&l| l == c).count();
        let extra = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | '…' => true,
            ')' => count(')') > count('('),
            ']' => count(']') > count('['),
            _ => false,
        };
        if !extra {
            break;
        }
        end -= 1;
    }
    (at < end).then_some((first, end))
}

/// The word around the letter `at` that may be a path, with its first letter and the one after its last.
fn word(letters: &[char], at: usize) -> Option<(usize, usize)> {
    let ends = |c: char| c.is_whitespace() || c.is_control() || "<>\"'`|(){},;=".contains(c) || ('\u{2500}'..='\u{259f}').contains(&c);
    if ends(*letters.get(at)?) {
        return None;
    }
    let first = (0..=at).rev().take_while(|&i| !ends(letters[i])).last()?;
    let end = letters[at..].iter().position(|&c| ends(c)).map_or(letters.len(), |n| at + n);
    let end = end - letters[first..end].iter().rev().take_while(|c| ".:!?…".contains(**c)).count();
    (at < end).then_some((first, end))
}

/// "src/main.rs:12:5" is a file and a line.
fn with_line(text: &str) -> (&str, Option<u32>) {
    let mut parts = text.splitn(3, ':');
    let (file, line) = (parts.next().unwrap_or_default(), parts.next().and_then(|n| n.split('-').next()?.parse().ok()));
    if line.is_some() { (file, line) } else { (text, None) }
}

/// The file that `text` names, seen from `folder`, if it is there.
pub fn file(text: &str, folder: &Path) -> Option<(PathBuf, Option<u32>)> {
    let (name, line) = with_line(text.trim_start_matches('@'));
    if !name.contains(['.', '/']) || !name.contains(|c: char| c.is_alphanumeric()) {
        return None;
    }
    let place = |name: &str| match name.strip_prefix("~/") {
        Some(rest) => std::env::home_dir().map(|h| h.join(rest)),
        None => Some(folder.join(name)),
    };
    // Git writes a/ and b/ before the names in a diff.
    let names = [Some(name), name.strip_prefix("a/").or(name.strip_prefix("b/"))];
    let found = names.into_iter().flatten().filter_map(place).find(|p| p.exists())?;
    Some((found, line))
}

/// "file:///a%20b#L3" is a file and a line too.
fn local(uri: &str) -> Option<(PathBuf, Option<u32>)> {
    use std::os::unix::ffi::OsStringExt;
    let rest = &uri.strip_prefix("file://")?;
    let (path, mark) = rest[rest.find('/')?..].split_once('#').unwrap_or((&rest[rest.find('/')?..], ""));
    let digit = |b: Option<u8>| (b? as char).to_digit(16);
    let (mut bytes, mut out) = (path.bytes(), Vec::new());
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' { (digit(bytes.next())? * 16 + digit(bytes.next())?) as u8 } else { b });
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(out));
    if path.exists() {
        return Some((path, mark.trim_start_matches('L').split('-').next()?.parse().ok()));
    }
    file(path.to_str()?, Path::new("/"))
}

fn target(url: &str) -> Option<Target> {
    if safe(url) { Some(Target::Web(url.to_owned())) } else { local(url).map(|(path, line)| Target::File(path, line)) }
}

/// The link at a place in the text, if there is one. Paths are seen from `folder`, and left alone without.
pub fn at<T: EventListener>(term: &Term<T>, at: Point, folder: Option<&Path>) -> Option<Link> {
    let (grid, last) = (term.grid(), term.last_column());
    let next = |p: Point| match p.column < last {
        true => Some(Point::new(p.line, p.column + 1)),
        false => (p.line < term.bottommost_line()).then(|| Point::new(p.line + 1, Column(0))),
    };
    let before = |p: Point| match p.column > Column(0) {
        true => Some(Point::new(p.line, p.column - 1)),
        false => (p.line > term.topmost_line()).then(|| Point::new(p.line - 1, last)),
    };
    if let Some(marked) = grid[at].hyperlink() {
        let same = |p: &Point| grid[*p].hyperlink().as_ref() == Some(&marked);
        let start = std::iter::successors(Some(at), |p| before(*p).filter(same)).last()?;
        let end = std::iter::successors(Some(at), |p| next(*p).filter(same)).last()?;
        let to = target(marked.uri()).filter(|to| folder.is_some() || matches!(to, Target::Web(_)))?;
        return Some(Link { to, start, end });
    }
    let goes_on = |line: Line| grid[line][last].flags.contains(Flags::WRAPLINE);
    let mut top = at.line;
    while top > term.topmost_line() && at.line - top < MOST && goes_on(top - 1) {
        top -= 1;
    }
    let mut bottom = at.line;
    while bottom < term.bottommost_line() && bottom - at.line < MOST && goes_on(bottom) {
        bottom += 1;
    }
    let width = last.0 + 1;
    let letters: Vec<char> = (top.0..=bottom.0).flat_map(|l| (0..width).map(move |c| grid[Line(l)][Column(c)].c)).collect();
    let place = |i: usize| Point::new(top + i / width, Column(i % width));
    let here = (at.line - top).0 as usize * width + at.column.0;
    let text = |(first, end): (usize, usize)| letters[first..end].iter().collect::<String>();
    let link = |to, (first, end)| Link { to, start: place(first), end: place(end - 1) };
    if let Some(found) = address(&letters, here) {
        return Some(text(found)).filter(|url| safe(url)).map(|url| link(Target::Web(url), found));
    }
    let found = word(&letters, here)?;
    let (path, line) = file(&text(found), folder?)?;
    Some(link(Target::File(path, line), found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::{Config, test::TermSize};
    use alacritty_terminal::vte::ansi::Processor;

    fn screen(text: &str) -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(20, 5), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, text.as_bytes());
        term
    }

    fn found(text: &str, line: i32, column: usize) -> Option<String> {
        let link = at(&screen(text), Point::new(Line(line), Column(column)), None)?;
        if let Target::Web(url) = link.to { Some(url) } else { None }
    }

    #[test]
    fn finds_addresses() {
        assert_eq!(found("see http://a.b/c.", 0, 8).as_deref(), Some("http://a.b/c"));
        assert_eq!(found("see http://a.b/c.", 0, 16), None);
        assert_eq!(found("see http://a.b/c.", 0, 1), None);
        assert_eq!(found("(http://a.b/x(1))", 0, 5).as_deref(), Some("http://a.b/x(1)"));
        assert_eq!(found("│http://a.b│", 0, 3).as_deref(), Some("http://a.b"));
        assert_eq!(found("no file:///etc", 0, 6), None);
        assert_eq!(found("http://", 0, 2), None);
    }

    #[test]
    fn follows_one_over_the_edge() {
        let text = "https://example.com/a/long/one next";
        for (line, column) in [(0, 0), (0, 19), (1, 3)] {
            assert_eq!(found(text, line, column).as_deref(), Some("https://example.com/a/long/one"));
        }
        assert_eq!(found(text, 1, 12), None);
        // Another line, not the same one going on.
        assert_eq!(found("https://example.com/\r\nnext", 0, 4).as_deref(), Some("https://example.com/"));
    }

    #[test]
    fn opens_only_web_addresses_that_a_program_marks() {
        let marked = |url: &str| format!("\x1b]8;;{url}\x1b\\docs\x1b]8;;\x1b\\ more");
        assert_eq!(found(&marked("https://a.b/c"), 0, 2).as_deref(), Some("https://a.b/c"));
        assert_eq!(found(&marked("https://a.b/c"), 0, 6), None);
        for bad in ["file:///etc/passwd", "javascript:x", "-x", "ssh://a"] {
            assert_eq!(found(&marked(bad), 0, 2), None, "{bad}");
        }
    }

    #[test]
    fn finds_files_that_are_there() {
        let folder = std::env::temp_dir().join(format!("aide-links-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src/a b.rs"), "").unwrap();
        std::fs::write(folder.join("src/a.rs"), "").unwrap();
        let find = |text: &str, column| match at(&screen(text), Point::new(Line(0), Column(column)), Some(&folder))?.to {
            Target::File(path, line) => Some((path.strip_prefix(&folder).unwrap().to_str()?.to_owned(), line)),
            Target::Web(_) => None,
        };
        let a = |line| Some(("src/a.rs".to_owned(), line));
        assert_eq!(find("Update(src/a.rs)", 9), a(None));
        assert_eq!(find("in src/a.rs:12:5:", 5), a(Some(12)));
        assert_eq!(find("+++ b/src/a.rs.", 5), a(None));
        assert_eq!(find("see src/b.rs", 5), None);
        assert_eq!(find("src and more", 1), None);
        let marked = format!("\x1b]8;;file://{}/src/a%20b.rs#L3\x1b\\file\x1b]8;;\x1b\\", folder.display());
        assert_eq!(find(&marked, 1), Some(("src/a b.rs".into(), Some(3))));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
