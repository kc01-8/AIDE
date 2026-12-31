//! Web links on the screen: those a program marks as links, and addresses in plain text.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;

/// Rows an address in plain text may be spread over.
const MOST: i32 = 12;

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub url: String,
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

/// The link at a place in the text, if there is one.
pub fn at<T: EventListener>(term: &Term<T>, at: Point) -> Option<Link> {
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
        return Some(Link { url: marked.uri().to_owned(), start, end }).filter(|l| safe(&l.url));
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
    let (first, end) = address(&letters, (at.line - top).0 as usize * width + at.column.0)?;
    let url: String = letters[first..end].iter().collect();
    Some(Link { url, start: place(first), end: place(end - 1) }).filter(|l| safe(&l.url))
}

/// Opens it in the user's browser.
pub fn open(url: String) {
    std::thread::spawn(move || {
        if let Err(e) = std::process::Command::new("xdg-open").arg(&url).stdout(std::process::Stdio::null()).status() {
            eprintln!("could not run xdg-open: {e}");
        }
    });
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
        at(&screen(text), Point::new(Line(line), Column(column))).map(|l| l.url)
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
}
