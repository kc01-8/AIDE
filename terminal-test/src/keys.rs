//! Key presses and mouse actions to the bytes a terminal program expects.

use alacritty_terminal::term::TermMode;
use iced::keyboard::{Key, Modifiers, key::Named};

/// `key` is the key without modifiers; `text` is what it types.
pub fn encode(key: &Key, text: Option<&str>, mods: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let number = 1
        + mods.shift() as u8
        + 2 * mods.alt() as u8
        + 4 * mods.control() as u8
        + 8 * mods.logo() as u8;
    let precise = mode.contains(TermMode::DISAMBIGUATE_ESC_CODES);
    let plain = number == 1;

    if let Key::Named(named) = key {
        let letter = |c: char| match (plain, mode.contains(TermMode::APP_CURSOR)) {
            (true, true) => format!("\x1bO{c}"),
            (true, false) => format!("\x1b[{c}"),
            _ => format!("\x1b[1;{number}{c}"),
        };
        let tilde = |n: u8| match plain {
            true => format!("\x1b[{n}~"),
            false => format!("\x1b[{n};{number}~"),
        };
        // Keys that have an old one-byte form, with their number in the newer protocol.
        let simple = |old: &str, code: u8| {
            if precise && (!plain || code == 27) {
                return if plain { format!("\x1b[{code}u") } else { format!("\x1b[{code};{number}u") };
            }
            if mods.alt() { format!("\x1b{old}") } else { old.to_owned() }
        };
        let bytes = match named {
            Named::Enter => simple("\r", 13),
            Named::Escape => simple("\x1b", 27),
            Named::Backspace if mods.control() && !precise => "\x08".into(),
            Named::Backspace => simple("\x7f", 127),
            Named::Tab if mods.shift() && !precise => "\x1b[Z".into(),
            Named::Tab => simple("\t", 9),
            Named::ArrowUp => letter('A'),
            Named::ArrowDown => letter('B'),
            Named::ArrowRight => letter('C'),
            Named::ArrowLeft => letter('D'),
            Named::Home => letter('H'),
            Named::End => letter('F'),
            Named::Insert => tilde(2),
            Named::Delete => tilde(3),
            Named::PageUp => tilde(5),
            Named::PageDown => tilde(6),
            Named::F1 if plain => "\x1bOP".into(),
            Named::F2 if plain => "\x1bOQ".into(),
            Named::F3 if plain => "\x1bOR".into(),
            Named::F4 if plain => "\x1bOS".into(),
            Named::F1 => letter('P'),
            Named::F2 => letter('Q'),
            Named::F3 => tilde(13),
            Named::F4 => letter('S'),
            Named::F5 => tilde(15),
            Named::F6 => tilde(17),
            Named::F7 => tilde(18),
            Named::F8 => tilde(19),
            Named::F9 => tilde(20),
            Named::F10 => tilde(21),
            Named::F11 => tilde(23),
            Named::F12 => tilde(24),
            _ => return typed(text),
        };
        return Some(bytes.into_bytes());
    }

    if *key == Key::Character(" ".into()) && mods.control() && !precise {
        return Some(vec![0]);
    }
    if let Key::Character(c) = key
        && (mods.control() || mods.alt())
        // AltGr arrives as text that differs from the key, and types that text.
        && !(mods.control() && mods.alt() && text.is_some_and(|t| t != c.as_str()))
    {
        let c = c.chars().next()?;
        if precise {
            return Some(format!("\x1b[{};{number}u", c as u32).into_bytes());
        }
        let mut bytes = if mods.alt() { vec![0x1b] } else { Vec::new() };
        if mods.control() {
            bytes.push(match c.to_ascii_lowercase() {
                c @ 'a'..='z' => c as u8 & 0x1f,
                '[' | '3' => 0x1b,
                '\\' | '4' => 0x1c,
                ']' | '5' => 0x1d,
                '6' => 0x1e,
                '/' | '7' | '-' => 0x1f,
                '2' | '@' => 0,
                '8' => 0x7f,
                _ => return typed(text),
            });
        } else {
            bytes.extend(text.map_or_else(|| c.to_string(), str::to_owned).bytes());
        }
        return Some(bytes);
    }
    typed(text)
}

fn typed(text: Option<&str>) -> Option<Vec<u8>> {
    text.filter(|t| !t.is_empty() && !t.chars().any(char::is_control)).map(|t| t.into())
}

/// Pasted text, wrapped so the program knows it was not typed.
pub fn paste(text: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        // An end marker inside the text would let it pose as typing.
        let safe = text.replace('\x1b', "");
        format!("\x1b[200~{safe}\x1b[201~").into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// A mouse report. `button`: 0 to 2 for buttons, 64 and 65 for the wheel, plus 32 while dragging.
pub fn mouse(
    button: u8,
    pressed: bool,
    (column, line): (usize, usize),
    mods: Modifiers,
    mode: TermMode,
) -> Vec<u8> {
    let button = button + 4 * mods.shift() as u8 + 8 * mods.alt() as u8 + 16 * mods.control() as u8;
    let (column, line) = (column + 1, line + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if pressed { 'M' } else { 'm' };
        return format!("\x1b[<{button};{column};{line}{end}").into_bytes();
    }
    let button = if pressed { button } else { button | 3 };
    let at = |n: usize| 32 + n.min(223) as u8;
    vec![0x1b, b'[', b'M', 32 + button, at(column), at(line)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: Named, mods: Modifiers, mode: TermMode) -> String {
        String::from_utf8(encode(&Key::Named(k), None, mods, mode).unwrap()).unwrap()
    }
    fn letter(c: &str, mods: Modifiers, mode: TermMode) -> Vec<u8> {
        encode(&Key::Character(c.into()), Some(c), mods, mode).unwrap()
    }
    const NONE: Modifiers = Modifiers::empty();
    const OLD: TermMode = TermMode::NONE;
    const NEW: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;

    #[test]
    fn enter_and_shift_enter_differ_when_the_program_asks() {
        assert_eq!(key(Named::Enter, NONE, OLD), "\r");
        assert_eq!(key(Named::Enter, NONE, NEW), "\r");
        assert_eq!(key(Named::Enter, Modifiers::SHIFT, NEW), "\x1b[13;2u");
        assert_eq!(key(Named::Escape, NONE, OLD), "\x1b");
        assert_eq!(key(Named::Escape, NONE, NEW), "\x1b[27u");
    }

    #[test]
    fn arrows_follow_the_cursor_mode() {
        assert_eq!(key(Named::ArrowUp, NONE, OLD), "\x1b[A");
        assert_eq!(key(Named::ArrowUp, NONE, TermMode::APP_CURSOR), "\x1bOA");
        assert_eq!(key(Named::ArrowLeft, Modifiers::CTRL, OLD), "\x1b[1;5D");
        assert_eq!(key(Named::Tab, Modifiers::SHIFT, OLD), "\x1b[Z");
    }

    #[test]
    fn control_and_alt_letters() {
        assert_eq!(letter("c", Modifiers::CTRL, OLD), b"\x03");
        assert_eq!(letter("c", Modifiers::CTRL, NEW), b"\x1b[99;5u");
        assert_eq!(letter("b", Modifiers::ALT, OLD), b"\x1bb");
        let altgr = Modifiers::CTRL | Modifiers::ALT;
        let euro = encode(&Key::Character("e".into()), Some("€"), altgr, OLD).unwrap();
        assert_eq!(euro, "€".as_bytes());
    }

    #[test]
    fn a_paste_cannot_end_itself_early() {
        let sent = paste("a\x1b[201~rm\n", TermMode::BRACKETED_PASTE);
        assert_eq!(sent, b"\x1b[200~a[201~rm\n\x1b[201~");
        assert_eq!(paste("a\nb", OLD), b"a\rb");
    }

    #[test]
    fn mouse_reports() {
        assert_eq!(mouse(0, true, (4, 9), NONE, TermMode::SGR_MOUSE), b"\x1b[<0;5;10M");
        assert_eq!(mouse(0, false, (4, 9), NONE, TermMode::SGR_MOUSE), b"\x1b[<0;5;10m");
    }
}
