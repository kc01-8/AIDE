//! The colours everything is drawn in. A style is one small file: see `styles/aide.toml`. Those in the
//! `styles` folder beside the settings come on top of ours. Ported from Claude Customizer's looks.

use crate::scene::Scene;
use iced::Color;
use serde::Deserialize;
use std::path::Path;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
pub use terminal::colors::Rgb8;
use terminal::colors::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb(pub Rgb8);

impl TryFrom<String> for Rgb {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        let hex = text.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii());
        let part = |i: usize| u8::from_str_radix(hex?.get(i..i + 2)?, 16).ok();
        match (part(0), part(2), part(4)) {
            (Some(r), Some(g), Some(b)) => Ok(Self([r, g, b])),
            _ => Err(format!("a color looks like \"#101418\", not \"{text}\"")),
        }
    }
}

pub fn hex([r, g, b]: Rgb8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn color([r, g, b]: Rgb8) -> Color {
    Color::from_rgb8(r, g, b)
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    Shaded,
    Flat,
    Fade,
    Rainbow,
    Spots,
    Swirl,
    Mushrooms,
    Code,
}

/// One of a style's colours, by its place in `Look::hues`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hue {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// Its file's name, which is what the settings say.
    pub key: String,
    pub name: String,
    pub background: Rgb8,
    pub text: Rgb8,
    pub hues: [Rgb8; 6],
    pub agents: [Rgb8; 4],
    pub fill: Fill,
    pub raised: bool,
    pub outlines: bool,
    pub scene: Option<Scene>,
    pub own: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    background: Rgb,
    text: Rgb,
    red: Rgb,
    green: Rgb,
    yellow: Rgb,
    blue: Rgb,
    magenta: Rgb,
    cyan: Rgb,
    agents: Option<[Rgb; 4]>,
    #[serde(default = "shaded")]
    fill: Fill,
    #[serde(default)]
    raised: bool,
    #[serde(default)]
    outlines: bool,
    scene: Option<Scene>,
}

fn shaded() -> Fill {
    Fill::Shaded
}

macro_rules! ours {
    ($($key:literal)*) => { [$(($key, include_str!(concat!("../styles/", $key, ".toml")))),*] };
}

pub const FILES: [(&str, &str); 32] = ours!(
    "aide" "midnight" "forest" "ember" "orchid" "slate" "dracula" "nord" "gruvbox" "tokyo" "catppuccin" "corpo"
    "sunrise" "world" "weather" "campfire" "blackout" "quote" "abyss" "lsd" "shroomz" "nyan" "vaporwave" "matrix"
    "doge" "hotdog" "lavalamp" "disco" "derp" "arcade" "sea" "space"
);

pub fn mix(a: Rgb8, b: Rgb8, share: f32) -> Rgb8 {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * share).round() as u8)
}

/// How well two colours can be told apart, from 1 to 21.
fn contrast(a: Rgb8, b: Rgb8) -> f32 {
    let light = |c: Rgb8| {
        let part = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Look {
    fn parse(key: &str, text: &str, own: bool) -> Result<Self, String> {
        let f: File = toml::from_str(text).map_err(|e| {
            let before = e.span().and_then(|s| text.get(..s.start)).unwrap_or_default();
            let line = before.matches('\n').count() + 1;
            format!("line {line}: {}", e.message().lines().next().unwrap_or_default())
        })?;
        let hues = [f.red.0, f.green.0, f.yellow.0, f.blue.0, f.magenta.0, f.cyan.0];
        let agents = f.agents.map_or([f.cyan.0, f.magenta.0, f.yellow.0, f.blue.0], |a| a.map(|c| c.0));
        let look = Self {
            key: key.into(),
            name: f.name,
            background: f.background.0,
            text: f.text.0,
            hues,
            agents,
            fill: f.fill,
            raised: f.raised,
            outlines: f.outlines,
            scene: f.scene,
            own,
        };
        if contrast(look.background, [255; 3]) < 12.0 {
            return Err("the background is too light, because Claude Code writes for a dark one".into());
        }
        if contrast(look.background, look.text) < 7.0 {
            return Err("the text is too close to the background to read".into());
        }
        let names = ["red", "green", "yellow", "blue", "magenta", "cyan"];
        if let Some(i) = (0..6).find(|&i| contrast(look.background, hues[i]) < 3.5) {
            return Err(format!("{} is too dim on the background", names[i]));
        }
        Ok(look)
    }

    /// Whether the graphs themselves move, and not only what is behind them.
    pub fn alive(&self) -> bool {
        let fill = matches!(self.fill, Fill::Code | Fill::Swirl | Fill::Rainbow | Fill::Mushrooms);
        fill || self.scene.is_some_and(|s| crate::scene::guest(s, 0, 0).is_some())
    }

    pub fn hue(&self, hue: Hue) -> Rgb8 {
        self.hues[hue as usize]
    }

    fn palette(&self) -> Palette {
        let (ground, ink) = (self.background, self.text);
        let mut base = [ink; 16];
        for (i, &hue) in self.hues.iter().enumerate() {
            base[i + 1] = hue;
            base[i + 9] = mix(hue, [255; 3], 0.3);
        }
        base[0] = mix(ground, ink, 0.1);
        base[7] = mix(ink, ground, 0.08);
        base[8] = mix(ground, ink, 0.44);
        base[15] = mix(ink, [255; 3], 0.5);
        Palette { foreground: ink, background: ground, selection: mix(ground, self.hues[3], 0.38), base }
    }
}

/// Ours, then the user's in the order of their names. Also what is wrong with those that do not work.
pub fn load(folder: &Path) -> (Vec<Look>, Vec<String>) {
    let mut looks: Vec<Look> =
        FILES.iter().map(|(key, text)| Look::parse(key, text, false).expect("a test reads them")).collect();
    let mut wrong = Vec::new();
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut files: Vec<_> = files.filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    files.sort();
    for file in files {
        let key = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let read = std::fs::read_to_string(&file).map_err(|e| e.to_string());
        match read.and_then(|text| Look::parse(&key, &text, true)) {
            Ok(look) => match looks.iter_mut().find(|l| l.key == key) {
                Some(ours) => *ours = look,
                None => looks.push(look),
            },
            Err(why) => wrong.push(format!("styles/{key}.toml, {why}")),
        }
    }
    (looks, wrong)
}

#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub ground: Rgb8,
    pub ink: Rgb8,
    pub quiet: Rgb8,
    pub accent: Rgb8,
    /// For what needs the user, brighter than anything else.
    pub attention: Rgb8,
    pub agents: [Rgb8; 4],
    /// Steps on the timeline: tests that passed or failed, docs, edits, and claims. None is the agent's own.
    pub acts: [Option<Rgb8>; 5],
    /// For old branches. No red or green: those mean failing and passing.
    pub lines: [Rgb8; 6],
}

static NOW: RwLock<Now> = RwLock::new(Now {
    ground: [8, 9, 15],
    ink: [214, 218, 234],
    quiet: [139, 147, 158],
    accent: [91, 157, 255],
    attention: [255, 233, 150],
    agents: [[92, 214, 232], [240, 130, 210], [255, 180, 77], [168, 130, 255]],
    acts: [None; 5],
    lines: [[90, 155, 255]; 6],
});

pub fn now() -> Now {
    *NOW.read().unwrap_or_else(|e| e.into_inner())
}

/// A colour of the user's own for steps on the timeline, or "agent" for that of the agent.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub enum Dot {
    Agent,
    Own(Rgb8),
}

impl TryFrom<String> for Dot {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        if text == "agent" { Ok(Self::Agent) } else { Rgb::try_from(text).map(|c| Self::Own(c.0)) }
    }
}

/// Whether the second workspace is on show, which has another accent.
static VIOLET: AtomicBool = AtomicBool::new(false);

/// Takes on the accent of a workspace.
pub fn visit(place: usize) {
    VIOLET.store(place == 1, Ordering::Relaxed);
    let mut now = NOW.write().unwrap_or_else(|e| e.into_inner());
    now.accent = accents(now.lines)[place];
}

/// Of both workspaces.
pub fn accents(lines: [Rgb8; 6]) -> [Rgb8; 2] {
    [lines[0], mix(lines[0], lines[1], 0.55)]
}

/// Puts a style on, with the colours the user gave agents and steps.
pub fn wear(look: &Look, agents: [Option<Rgb8>; 4], acts: [Option<Dot>; 5]) {
    let [red, green, yellow, blue, magenta, cyan] = look.hues;
    let usual = [Some(green), Some(red), Some(yellow), None, Some(blue)];
    let quiet = mix(look.background, look.text, 0.62);
    let lines = [blue, magenta, yellow, cyan, mix(blue, magenta, 0.5), quiet];
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = Now {
        ground: look.background,
        ink: look.text,
        quiet,
        accent: accents(lines)[usize::from(VIOLET.load(Ordering::Relaxed))],
        attention: mix(yellow, [255, 255, 190], 0.65),
        agents: std::array::from_fn(|i| agents[i].unwrap_or(look.agents[i])),
        acts: std::array::from_fn(|i| match acts[i] {
            Some(Dot::Agent) => None,
            Some(Dot::Own(color)) => Some(color),
            None => usual[i],
        }),
        lines,
    };
    colors::set(look.palette());
}

/// How much of shapes and of text shows, from 0 to 1, in all of the window.
pub fn see_through(shapes: f32, text: f32) {
    colors::set_clear(shapes, text);
    iced_tiny_skia::set_clear(shapes, text);
}

pub fn clear() -> [f32; 2] {
    colors::clear().map(|c| f32::from(c) / 255.0)
}

pub fn ground() -> Color {
    color(now().ground)
}

pub fn ink() -> Color {
    color(now().ink)
}

pub fn quiet() -> Color {
    color(now().quiet)
}

pub fn accent() -> Color {
    color(now().accent)
}

pub fn attention() -> Color {
    color(now().attention)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_styles_can_be_read_and_the_users_come_on_top() {
        let folder = std::env::temp_dir().join(format!("aide-styles-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (looks, wrong) = load(&folder);
        assert_eq!((looks.len(), wrong.len(), looks[0].key.as_str()), (FILES.len(), 0, "aide"));

        let example = FILES[0].1;
        std::fs::write(folder.join("mine.toml"), example.replace("AIDE\"", "Mine\"")).unwrap();
        std::fs::write(folder.join("nord.toml"), example.replace("AIDE\"", "My Nord\"")).unwrap();
        std::fs::write(folder.join("white.toml"), example.replace("#08090f", "#ffffff")).unwrap();
        std::fs::write(folder.join("odd.toml"), example.replace("cyan =", "teal =")).unwrap();
        let (looks, wrong) = load(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!((looks.len(), looks[FILES.len()].name.as_str(), looks[FILES.len()].own), (FILES.len() + 1, "Mine", true));
        assert_eq!(looks.iter().find(|l| l.key == "nord").unwrap().name, "My Nord");
        assert_eq!(wrong.len(), 2);
        assert!(wrong[0].starts_with("styles/odd.toml, line ") && wrong[1].contains("too light"), "{wrong:?}");
    }
}
