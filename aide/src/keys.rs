//! Which keys do what. A schema gives every action a key, and the settings may give one another.

use iced::keyboard::{Modifiers, key::Code, key::Physical};
use std::collections::BTreeMap;
use std::sync::RwLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Agent(usize),
    Prompt,
    Timeline,
    Graphs,
    Roadmap,
    StopAll,
    Keys,
    More,
    Fewer,
    /// The file the agent changed last, in the user's editor, and its folder.
    File,
    Folder,
    /// To the first or the second one.
    Workspace(usize),
    Images,
}

impl Act {
    pub const ALL: [Self; 17] = [
        Self::Agent(0),
        Self::Agent(1),
        Self::Agent(2),
        Self::Agent(3),
        Self::Prompt,
        Self::Timeline,
        Self::Graphs,
        Self::Roadmap,
        Self::StopAll,
        Self::Keys,
        Self::More,
        Self::Fewer,
        Self::File,
        Self::Folder,
        Self::Workspace(0),
        Self::Workspace(1),
        Self::Images,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Agent(i) => ["alpha", "bravo", "charlie", "delta"][i],
            Self::Prompt => "prompt",
            Self::Timeline => "timeline",
            Self::Graphs => "graphs",
            Self::Roadmap => "roadmap",
            Self::StopAll => "stop",
            Self::Keys => "keys",
            Self::More => "add",
            Self::Fewer => "remove",
            Self::File => "file",
            Self::Folder => "folder",
            Self::Workspace(i) => ["blue", "violet"][i],
            Self::Images => "images",
        }
    }

    pub fn words(self) -> String {
        match self {
            Self::Agent(i) => return crate::agent::name(i).into(),
            Self::Prompt => "Master prompt",
            Self::Timeline => "Timeline",
            Self::Graphs => "Graphs",
            Self::Roadmap => "Roadmap and changelog",
            Self::StopAll => "Stop all agents",
            Self::Keys => "Show all shortcuts",
            Self::More => "Add agent",
            Self::Fewer => "Remove agent",
            Self::File => "Open active file",
            Self::Folder => "Open agent folder",
            Self::Workspace(i) => ["Blue workspace", "Violet workspace"][i],
            Self::Images => "Reference images",
        }
        .into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub mods: Modifiers,
    pub code: Code,
}

const CODES: [(Code, &str); 65] = {
    use Code::*;
    [
        (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"),
        (KeyI, "I"), (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"), (KeyN, "N"), (KeyO, "O"), (KeyP, "P"),
        (KeyQ, "Q"), (KeyR, "R"), (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"),
        (KeyY, "Y"), (KeyZ, "Z"), (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"),
        (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"), (ArrowUp, "Up"),
        (ArrowDown, "Down"), (ArrowLeft, "Left"), (ArrowRight, "Right"), (Backquote, "~"), (Backspace, "Backspace"),
        (Enter, "Enter"), (Space, "Space"), (Tab, "Tab"), (Home, "Home"), (End, "End"), (PageUp, "PageUp"),
        (PageDown, "PageDown"), (Delete, "Delete"), (Insert, "Insert"), (Minus, "Minus"), (Equal, "Plus"), (F1, "F1"), (F2, "F2"),
        (F3, "F3"), (F4, "F4"), (F5, "F5"), (F6, "F6"), (F7, "F7"), (F8, "F8"), (F9, "F9"), (F10, "F10"),
        (F11, "F11"), (F12, "F12"),
    ]
};

const MODS: [(Modifiers, &str); 4] = [
    (Modifiers::CTRL, "Ctrl"),
    (Modifiers::ALT, "Alt"),
    (Modifiers::SHIFT, "Shift"),
    (Modifiers::LOGO, "Super"),
];

impl Combo {
    /// From what was just pressed. Says why it cannot be used.
    pub fn new(code: Code, mods: Modifiers) -> Result<Self, String> {
        if !CODES.iter().any(|c| c.0 == code) {
            return Err("That key cannot be used.".into());
        }
        if !mods.intersects(Modifiers::ALT | Modifiers::CTRL | Modifiers::LOGO) {
            return Err("Use it with Alt, Ctrl or Super, or it would no longer reach the agents.".into());
        }
        Ok(Self { code, mods })
    }

    fn parse(text: &str) -> Result<Self, String> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop().unwrap_or_default();
        let code = CODES.iter().find(|c| c.1.eq_ignore_ascii_case(last)).map(|c| c.0);
        let mut mods = Modifiers::empty();
        for part in parts {
            let found = MODS.iter().find(|m| m.1.eq_ignore_ascii_case(part));
            mods |= found.ok_or(format!("\"{part}\" is not one of Ctrl, Alt, Shift and Super"))?.0;
        }
        Self::new(code.ok_or(format!("there is no key called \"{last}\""))?, mods)
    }

    pub fn words(self) -> String {
        let mods = MODS.iter().filter(|m| self.mods.contains(m.0)).map(|m| m.1);
        let key = CODES.iter().find(|c| c.0 == self.code).map_or("?", |c| c.1);
        mods.chain([key]).collect::<Vec<_>>().join("+")
    }

    fn is(self, key: &Physical, mods: Modifiers) -> bool {
        // With or without Shift, which makes ~ and + of those keys.
        let shift = if matches!(self.code, Code::Backquote | Code::Equal) { Modifiers::SHIFT } else { Modifiers::empty() };
        let key = match key {
            Physical::Code(Code::NumpadAdd) => Physical::Code(Code::Equal),
            Physical::Code(Code::NumpadSubtract) => Physical::Code(Code::Minus),
            key => *key,
        };
        key == Physical::Code(self.code) && (mods | shift) == (self.mods | shift)
    }
}

/// Name in the settings, name for people, and what goes with the four agents, the prompt, the timeline,
/// graphs, roadmap, stop all, the keys, one agent more or fewer, the file, the folder, the two workspaces, and the
/// reference images. Desktops keep Alt+~ for themselves.
pub const SCHEMAS: [(&str, &str, [&str; 17]); 4] = [
    ("alt", "Alt and arrows", ["Alt+1", "Alt+2", "Alt+3", "Alt+4", "Alt+Up", "Alt+Down", "Alt+G", "Alt+R", "Alt+Backspace", "Ctrl+~", "Alt+Plus", "Alt+Minus", "Alt+E", "Alt+Shift+E", "Alt+Left", "Alt+Right", "Alt+I"]),
    ("vim", "Alt and J K", ["Alt+1", "Alt+2", "Alt+3", "Alt+4", "Alt+K", "Alt+J", "Alt+G", "Alt+R", "Alt+Backspace", "Ctrl+~", "Alt+Plus", "Alt+Minus", "Alt+E", "Alt+Shift+E", "Alt+H", "Alt+L", "Alt+I"]),
    ("function", "Function keys", ["Ctrl+F1", "Ctrl+F2", "Ctrl+F3", "Ctrl+F4", "Ctrl+F5", "Ctrl+F6", "Ctrl+F7", "Ctrl+F8", "Ctrl+F12", "Ctrl+~", "Ctrl+F9", "Ctrl+F10", "Ctrl+F11", "Ctrl+Shift+F11", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F7"]),
    ("ctrl-shift", "Ctrl and Shift", ["Ctrl+Shift+1", "Ctrl+Shift+2", "Ctrl+Shift+3", "Ctrl+Shift+4", "Ctrl+Shift+Up", "Ctrl+Shift+Down", "Ctrl+Shift+G", "Ctrl+Shift+R", "Ctrl+Shift+Backspace", "Ctrl+~", "Ctrl+Shift+Plus", "Ctrl+Shift+Minus", "Ctrl+Shift+E", "Ctrl+Shift+F", "Ctrl+Shift+Left", "Ctrl+Shift+Right", "Ctrl+Shift+I"]),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keys([Combo; 17]);

impl Keys {
    /// `own` are the settings under [keys]: `schema`, and actions with a key of their own.
    pub fn new(own: &BTreeMap<String, String>) -> Result<Self, String> {
        let schema = own.get("schema").map_or("alt", String::as_str);
        let schema = SCHEMAS.iter().find(|s| s.0 == schema).ok_or_else(|| {
            let names: Vec<_> = SCHEMAS.iter().map(|s| s.0).collect();
            format!("settings: there is no key schema \"{schema}\", only {}", names.join(", "))
        })?;
        if let Some(odd) = own.keys().find(|k| *k != "schema" && !Act::ALL.iter().any(|a| a.key() == *k)) {
            return Err(format!("settings: \"{odd}\" under [keys] is not something keys can do"));
        }
        let mut all = [Combo { mods: Modifiers::ALT, code: Code::F1 }; 17];
        for (i, act) in Act::ALL.iter().enumerate() {
            let text = own.get(act.key()).map_or(schema.2[i], String::as_str);
            all[i] = Combo::parse(text).map_err(|why| format!("settings: the key for {}: {why}", act.key()))?;
        }
        for (i, combo) in all.iter().enumerate() {
            if let Some(other) = all[..i].iter().position(|c| c == combo) {
                let (a, b) = (Act::ALL[other].key(), Act::ALL[i].key());
                return Err(format!("settings: {a} and {b} both have the key {}", combo.words()));
            }
        }
        Ok(Self(all))
    }

    pub fn of(&self, act: Act) -> Combo {
        self.0[Act::ALL.iter().position(|a| *a == act).expect("all are there")]
    }

    pub fn act(&self, key: &Physical, mods: Modifiers) -> Option<Act> {
        self.0.iter().position(|c| c.is(key, mods)).map(|i| Act::ALL[i])
    }
}

static NOW: RwLock<Option<Keys>> = RwLock::new(None);

/// The same everywhere, because terminals ask too: they leave these keys alone.
pub fn now() -> Keys {
    let set = *NOW.read().unwrap_or_else(|e| e.into_inner());
    set.unwrap_or_else(|| Keys::new(&BTreeMap::new()).expect("a test reads the schemas"))
}

pub fn set(keys: Keys) {
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = Some(keys);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(own: &[(&str, &str)]) -> Result<Keys, String> {
        Keys::new(&own.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    #[test]
    fn every_schema_works_and_reads_back() {
        for (name, _, combos) in SCHEMAS {
            let k = keys(&[("schema", name)]).unwrap();
            for (act, text) in Act::ALL.iter().zip(combos) {
                assert_eq!(k.of(*act).words(), text);
                assert_eq!(k.act(&Physical::Code(k.of(*act).code), k.of(*act).mods), Some(*act));
            }
        }
    }

    #[test]
    fn own_keys_and_mistakes() {
        let k = keys(&[("graphs", "ctrl + alt + g")]).unwrap();
        let g = Physical::Code(Code::KeyG);
        assert_eq!(k.act(&g, Modifiers::CTRL | Modifiers::ALT), Some(Act::Graphs));
        assert_eq!((k.act(&g, Modifiers::ALT), k.act(&g, Modifiers::empty())), (None, None));
        let tilde = Physical::Code(Code::Backquote);
        assert_eq!(k.act(&tilde, Modifiers::CTRL | Modifiers::SHIFT), Some(Act::Keys));
        assert_eq!(k.act(&tilde, Modifiers::CTRL), Some(Act::Keys));
        for (code, act) in [(Code::Equal, Act::More), (Code::NumpadAdd, Act::More), (Code::Minus, Act::Fewer), (Code::NumpadSubtract, Act::Fewer)] {
            assert_eq!(k.act(&Physical::Code(code), Modifiers::ALT), Some(act));
        }
        assert_eq!(k.act(&Physical::Code(Code::Equal), Modifiers::ALT | Modifiers::SHIFT), Some(Act::More));
        for (own, says) in [
            (("graphs", "Alt+R"), "graphs and roadmap both"),
            (("graphs", "G"), "Use it with Alt"),
            (("graphs", "Hyper+G"), "\"Hyper\" is not"),
            (("graphs", "Alt+Foo"), "no key called"),
            (("dance", "Alt+D"), "\"dance\""),
            (("schema", "emacs"), "no key schema"),
        ] {
            let why = keys(&[own]).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }
}
