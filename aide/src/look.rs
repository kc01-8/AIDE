//! Backgrounds and see-through windows: the settings, and drawing them ahead of time.
//!
//! Each background becomes one finished picture of exactly the right size, made off the drawing
//! thread, so that a frame only has to copy it.

use iced::advanced::image::Handle;
use image::{ImageDecoder, ImageReader, imageops::FilterType};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use crate::keys::Keys;
use crate::places::Layout;
use crate::style::{Dot, Rgb, Rgb8};
use std::collections::BTreeMap;
use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

pub const EXAMPLE: &str = include_str!("../settings.example.toml");

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub style: String,
    pub font: Option<String>,
    pub text: Option<f32>,
    /// Blurs the desktop behind the window, where the desktop can.
    pub blur: bool,
    /// Leaves the title bar and edges to the desktop. Read when the window opens.
    pub system_frame: bool,
    /// Agents go on with their last conversation when they are opened again.
    pub resume: bool,
    /// Has an icon there, where the app stays when the window closes.
    pub tray: bool,
    /// How much the window bulges, as seen through a lens, from 0 to 1.
    #[serde(deserialize_with = "amount")]
    pub fisheye: f32,
    /// How dark its scanlines are, from 0 to 1.
    pub scanlines: f32,
    /// Around what has the keys, and what needs the user.
    pub glow: bool,
    /// Whether that and new dots on the timeline move.
    pub motion: bool,
    pub layout: Layout,
    /// How many to open in a project that is new to the app.
    pub agents: usize,
    /// The agent style. Names and colours below go before those in it.
    pub team: String,
    pub names: Names,
    pub colors: Colors,
    /// The same three for the second workspace.
    pub violet: Violet,
    pub actions: Actions,
    /// `schema`, and actions with a key of their own.
    pub keys: BTreeMap<String, String>,
    /// The Claude model that reads the master prompt, or "off".
    pub master: String,
    pub suggestions: bool,
    /// Whether the desktop says so when an agent needs the user or is done.
    pub notifications: bool,
    /// Whether to show what GitHub's checks say.
    pub github: bool,
    /// The command of the user's editor, if it is not the desktop's default.
    pub editor: Option<String>,
    /// A shell command for new copies of a project, by the project's folder.
    pub setup: BTreeMap<String, String>,
    /// Whether agents claim their work in the roadmap first, and who sees that.
    pub claims: crate::claim::Mode,
    /// How much of buttons, panels and lines shows, and of all text.
    pub ui_opacity: f32,
    pub text_opacity: f32,
    pub background: Backdrop,
    pub workspace: Workspaces,
    pub segment: Segments,
    pub agent: Agents,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: "aide".into(),
            font: None,
            text: None,
            blur: false,
            system_frame: false,
            resume: true,
            tray: true,
            fisheye: 0.0,
            scanlines: 0.0,
            glow: true,
            motion: true,
            layout: Default::default(),
            agents: 4,
            team: "default".into(),
            names: Default::default(),
            colors: Default::default(),
            violet: Violet::default(),
            actions: Default::default(),
            keys: Default::default(),
            master: "sonnet".into(),
            suggestions: true,
            notifications: true,
            github: true,
            editor: None,
            setup: Default::default(),
            claims: Default::default(),
            ui_opacity: 1.0,
            text_opacity: 1.0,
            background: Default::default(),
            workspace: Default::default(),
            segment: Default::default(),
            agent: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    alpha: Option<Rgb>,
    bravo: Option<Rgb>,
    charlie: Option<Rgb>,
    delta: Option<Rgb>,
}

impl Colors {
    pub fn all(&self) -> [Option<Rgb8>; 4] {
        [self.alpha, self.bravo, self.charlie, self.delta].map(|c| c.map(|c| c.0))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Violet {
    pub team: Option<String>,
    pub names: Names,
    pub colors: Colors,
}

/// 0.1.3 only had fisheye on and off.
fn amount<'de, D: serde::Deserializer<'de>>(from: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Amount {
        On(bool),
        Much(f32),
    }
    Ok(match Amount::deserialize(from)? {
        Amount::On(on) => f32::from(u8::from(on)) * 0.4,
        Amount::Much(much) => much,
    })
}

impl Settings {
    /// Has the renderer use the fisheye effect and the scanlines.
    pub fn show_lens(&self) {
        iced_tiny_skia::lens::set(iced_tiny_skia::lens::Lens { fisheye: self.fisheye, scanlines: self.scanlines });
    }

    /// The agent style of a workspace, and the names and colours that go before those in it.
    pub fn agents_of(&self, place: usize) -> (&str, &Names, &Colors) {
        if place == 0 {
            return (&self.team, &self.names, &self.colors);
        }
        // Others than in the first one, so that nobody takes one for the other.
        let usual = if self.team == "planets" { "stars" } else { "planets" };
        (self.violet.team.as_deref().unwrap_or(usual), &self.violet.names, &self.violet.colors)
    }
}

/// The colours of the dots on the timeline.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actions {
    passed: Option<Dot>,
    failed: Option<Dot>,
    docs: Option<Dot>,
    edits: Option<Dot>,
    claims: Option<Dot>,
}

impl Actions {
    pub fn all(&self) -> [Option<Dot>; 5] {
        [self.passed, self.failed, self.docs, self.edits, self.claims]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Names {
    alpha: Option<String>,
    bravo: Option<String>,
    charlie: Option<String>,
    delta: Option<String>,
}

impl Names {
    pub fn all(&self) -> [Option<&str>; 4] {
        [&self.alpha, &self.bravo, &self.charlie, &self.delta].map(Option::as_deref)
    }

    fn check(&self) -> Result<(), String> {
        let names = self.all();
        for (i, name) in names.iter().enumerate() {
            let Some(name) = name else { continue };
            if let Some(why) = crate::agent::bad_name(name) {
                return Err(format!("settings: an agent's name {why}, not \"{name}\""));
            }
            // Whether it is also the name of one without a name here depends on the agent style.
            if names[..i].iter().flatten().any(|n| n.to_lowercase() == name.to_lowercase()) {
                return Err(format!("settings: two agents are called \"{name}\""));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Workspaces {
    pub blue: Option<Backdrop>,
    pub violet: Option<Backdrop>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Segments {
    pub bar: Option<Backdrop>,
    pub prompt: Option<Backdrop>,
    pub timeline: Option<Backdrop>,
    pub usage: Option<Backdrop>,
    pub panel: Option<Backdrop>,
    pub graphs: Option<Backdrop>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Agents {
    alpha: Option<Backdrop>,
    bravo: Option<Backdrop>,
    charlie: Option<Backdrop>,
    delta: Option<Backdrop>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Backdrop {
    pub image: Option<PathBuf>,
    /// The style's background unless the user says something else.
    pub color: Option<Rgb>,
    /// How much it hides what is behind it.
    pub opacity: f32,
    /// How strongly the colour covers the image.
    pub dim: f32,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self { image: None, color: None, opacity: 1.0, dim: 0.7 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Area {
    #[default]
    App,
    Workspace,
    Bar,
    Prompt,
    Timeline,
    Usage,
    Panel,
    Graphs,
    Agent(usize),
}

impl Area {
    pub const ALL: [Self; 12] = [
        Self::App,
        Self::Workspace,
        Self::Bar,
        Self::Prompt,
        Self::Timeline,
        Self::Usage,
        Self::Panel,
        Self::Graphs,
        Self::Agent(0),
        Self::Agent(1),
        Self::Agent(2),
        Self::Agent(3),
    ];

    /// The tables it is in, in the settings.
    pub fn table(self, place: usize) -> Vec<&'static str> {
        match self {
            Self::App => vec!["background"],
            Self::Workspace => vec!["workspace", ["blue", "violet"][place]],
            Self::Bar => vec!["segment", "bar"],
            Self::Prompt => vec!["segment", "prompt"],
            Self::Timeline => vec!["segment", "timeline"],
            Self::Usage => vec!["segment", "usage"],
            Self::Panel => vec!["segment", "panel"],
            Self::Graphs => vec!["segment", "graphs"],
            Self::Agent(i) => vec!["agent", ["alpha", "bravo", "charlie", "delta"][i]],
        }
    }
}

impl Settings {
    /// Relative image paths start at the folder the settings are in.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => return Err(format!("could not read {}: {e}", path.display())),
        };
        Self::parse(&text, path.parent().unwrap_or(Path::new("")))
    }

    fn parse(text: &str, folder: &Path) -> Result<Self, String> {
        let mut s: Self = toml::from_str(text).map_err(|e| {
            let before = e.span().and_then(|s| text.get(..s.start)).unwrap_or_default();
            let line = before.matches('\n').count() + 1;
            format!("settings, line {line}: {}", e.message().lines().next().unwrap_or_default())
        })?;
        s.names.check()?;
        s.violet.names.check()?;
        Keys::new(&s.keys)?;
        if s.master.is_empty() || s.master.starts_with('-') || s.master.contains(char::is_whitespace) {
            return Err("settings: master is a Claude model, such as \"sonnet\", or \"off\"".into());
        }
        if s.text.is_some_and(|t| !TEXT.contains(&t)) {
            return Err("settings: text goes from 6 to 40 points".into());
        }
        if !(0.0..=1.0).contains(&s.ui_opacity) || !(FAINTEST..=1.0).contains(&s.text_opacity) {
            return Err(format!("settings: ui_opacity goes from 0 to 1, and text_opacity from {FAINTEST} to 1"));
        }
        if !(0.0..=1.0).contains(&s.fisheye) || !(0.0..=1.0).contains(&s.scanlines) {
            return Err("settings: fisheye and scanlines go from 0 to 1".into());
        }
        for b in s.backdrops() {
            if !(0.0..=1.0).contains(&b.opacity) || !(0.0..=1.0).contains(&b.dim) {
                return Err("settings: opacity and dim go from 0 to 1".into());
            }
            if let Some(path) = &mut b.image {
                *path = match (path.strip_prefix("~"), std::env::home_dir()) {
                    (Ok(rest), Some(home)) => home.join(rest),
                    _ => folder.join(&*path),
                };
            }
        }
        Ok(s)
    }

    fn backdrops(&mut self) -> impl Iterator<Item = &mut Backdrop> {
        let (segment, agents) = (&mut self.segment, &mut self.agent);
        let special = [
            &mut self.workspace.blue,
            &mut self.workspace.violet,
            &mut segment.bar,
            &mut segment.prompt,
            &mut segment.timeline,
            &mut segment.usage,
            &mut segment.panel,
            &mut segment.graphs,
            &mut agents.alpha,
            &mut agents.bravo,
            &mut agents.charlie,
            &mut agents.delta,
        ];
        special.into_iter().flatten().chain([&mut self.background])
    }

    /// What has to be painted there. The app's plain colour is not: the window is cleared to it.
    pub fn at(&self, area: Area, place: usize) -> Option<&Backdrop> {
        match area {
            Area::App => Some(&self.background).filter(|b| b.image.is_some()),
            Area::Workspace => [&self.workspace.blue, &self.workspace.violet][place].as_ref(),
            Area::Bar => self.segment.bar.as_ref(),
            Area::Prompt => self.segment.prompt.as_ref(),
            Area::Timeline => self.segment.timeline.as_ref(),
            Area::Usage => self.segment.usage.as_ref(),
            Area::Panel => self.segment.panel.as_ref(),
            Area::Graphs => self.segment.graphs.as_ref(),
            Area::Agent(0) => self.agent.alpha.as_ref(),
            Area::Agent(1) => self.agent.bravo.as_ref(),
            Area::Agent(2) => self.agent.charlie.as_ref(),
            Area::Agent(_) => self.agent.delta.as_ref(),
        }
    }

    /// What the user set there, to change it.
    pub fn own(&mut self, area: Area, place: usize) -> &mut Backdrop {
        let (segment, agent) = (&mut self.segment, &mut self.agent);
        let own = match area {
            Area::App => return &mut self.background,
            Area::Workspace => [&mut self.workspace.blue, &mut self.workspace.violet].into_iter().nth(place),
            Area::Bar => Some(&mut segment.bar),
            Area::Prompt => Some(&mut segment.prompt),
            Area::Timeline => Some(&mut segment.timeline),
            Area::Usage => Some(&mut segment.usage),
            Area::Panel => Some(&mut segment.panel),
            Area::Graphs => Some(&mut segment.graphs),
            Area::Agent(i) => [&mut agent.alpha, &mut agent.bravo, &mut agent.charlie, &mut agent.delta].into_iter().nth(i),
        };
        own.map_or(&mut self.background, |own| own.get_or_insert_default())
    }

    pub fn clear(&self) -> iced::Color {
        let b = &self.background;
        let [r, g, b_] = b.color();
        let alpha = if b.image.is_some() { 0.0 } else { b.opacity };
        iced::Color::from_rgba8(r, g, b_, alpha)
    }
}

impl Backdrop {
    pub fn colored(&self) -> Self {
        Self { color: Some(Rgb(self.color())), ..self.clone() }
    }

    fn color(&self) -> Rgb8 {
        self.color.map_or_else(|| crate::style::now().ground, |c| c.0)
    }

    /// Paints it at this size in real pixels. Slow for large images.
    /// `round` is the radius of its corners, in pixels.
    pub fn paint(&self, (w, h): (u32, u32), round: f32) -> Result<Handle, String> {
        let alpha = (self.opacity * 255.0).round() as u8;
        let [r, g, b] = self.color();
        let Some(path) = &self.image else {
            let mut pixels = [r, g, b, alpha].repeat((w * h) as usize);
            round_off(&mut pixels, (w, h), round);
            return Ok(Handle::from_rgba(w, h, pixels));
        };
        let read = || -> image::ImageResult<image::DynamicImage> {
            let mut file = ImageReader::open(path)?.with_guessed_format()?.into_decoder()?;
            let turned = file.orientation()?;
            let mut image = image::DynamicImage::from_decoder(file)?;
            image.apply_orientation(turned);
            Ok(image)
        };
        let image = read().map_err(|e| format!("could not show {}: {e}", path.display()))?;
        let mut image = image.resize_to_fill(w, h, FilterType::Triangle).into_rgba8();
        for p in image.pixels_mut() {
            // See-through parts of the image show the colour.
            let show = p[3] as f32 / 255.0 * (1.0 - self.dim);
            for (c, color) in p.0.iter_mut().zip([r, g, b]) {
                *c = (*c as f32 * show + color as f32 * (1.0 - show)).round() as u8;
            }
            p[3] = alpha;
        }
        let mut pixels = image.into_raw();
        round_off(&mut pixels, (w, h), round);
        Ok(Handle::from_rgba(w, h, pixels))
    }
}

/// Makes the corners of a picture see-through.
fn round_off(pixels: &mut [u8], (w, h): (u32, u32), radius: f32) {
    let radius = radius.min(w as f32 / 2.0).min(h as f32 / 2.0);
    let side = radius.ceil() as u32;
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (radius - x as f32 - 0.5, radius - y as f32 - 0.5);
            let cover = (radius - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            if dx <= 0.0 || dy <= 0.0 || cover == 1.0 {
                continue;
            }
            for (x, y) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] {
                let alpha = &mut pixels[((y * w + x) * 4 + 3) as usize];
                *alpha = (*alpha as f32 * cover).round() as u8;
            }
        }
    }
}

/// Text that cannot be seen could not be brought back either.
pub const FAINTEST: f32 = 0.2;

pub const TEXT: std::ops::RangeInclusive<f32> = 6.0..=40.0;

/// A new value for one setting, or none to go back to what it is without one.
#[derive(Debug, Clone)]
pub struct Change {
    pub path: Vec<String>,
    pub value: Option<Value>,
}

impl Change {
    pub fn new(path: &[&str], value: impl Into<Value>) -> Self {
        Self { path: path.iter().map(|p| p.to_string()).collect(), value: Some(value.into()) }
    }

    pub fn none(path: &[&str]) -> Self {
        Self { path: path.iter().map(|p| p.to_string()).collect(), value: None }
    }
}

/// Changes the file, and leaves everything else in it as the user wrote it.
pub fn change(file: &Path, changes: &[Change]) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {}: {e}", file.display()))?;
    let text = changed(&text, changes)?;
    std::fs::write(file, text).map_err(|e| format!("could not write {}: {e}", file.display()))
}

fn changed(text: &str, changes: &[Change]) -> Result<String, String> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|_| "The settings file has a mistake in it. Correct that before changing anything here.".to_owned())?;
    for Change { path, value } in changes {
        let (name, tables) = path.split_last().ok_or("a setting needs a name")?;
        match value {
            Some(value) => {
                // What was only offered so far stays above the tables, or it would become part of one.
                if tables.first().is_some_and(|t| !doc.contains_key(t)) {
                    let offered = doc.trailing().as_str().unwrap_or_default().trim_end().to_owned();
                    let before = if offered.is_empty() { "\n".into() } else { format!("{offered}\n\n") };
                    let mut table = Table::new();
                    table.decor_mut().set_prefix(before);
                    doc.set_trailing("");
                    doc.insert(&tables[0], Item::Table(table));
                }
                let mut table: &mut dyn TableLike = doc.as_table_mut();
                for t in tables {
                    let next = table.entry(t).or_insert_with(|| Item::Table(Table::new()));
                    table = next.as_table_like_mut().ok_or(format!("settings: {t} should be a table"))?;
                }
                let mut value = value.clone();
                // In its place, because a new entry would lose the comments around the old one.
                match table.get_mut(name) {
                    Some(old) => {
                        if let Some(old) = old.as_value() {
                            *value.decor_mut() = old.decor().clone();
                        }
                        *old = Item::Value(value);
                    }
                    None => {
                        table.insert(name, Item::Value(value));
                    }
                }
            }
            None => {
                let mut table: Option<&mut dyn TableLike> = Some(doc.as_table_mut());
                for t in tables {
                    table = table.and_then(|table| table.get_mut(t)?.as_table_like_mut());
                }
                // An emptied table stays, with the comments around it.
                table.map(|table| table.remove(name));
            }
        }
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Settings, String> {
        Settings::parse(text, Path::new("/conf"))
    }

    #[test]
    fn the_example_changes_nothing_until_edited() {
        assert_eq!(parse(EXAMPLE).unwrap(), Settings::default());
        // Every line it offers must work once uncommented.
        let offered: Vec<&str> = EXAMPLE.lines().filter_map(|l| l.strip_prefix("#: ")).collect();
        let s = parse(&offered.join("\n")).unwrap();
        let offered = [Area::App, Area::Workspace, Area::Bar, Area::Agent(0)];
        assert!(offered.iter().all(|&a| s.at(a, 0).is_some()), "{s:?}");
    }

    #[test]
    fn paths_and_mistakes() {
        let s = parse("[agent.bravo]\nimage = 'a.png'").unwrap();
        assert_eq!(s.at(Area::Agent(1), 0).unwrap().image.as_deref(), Some(Path::new("/conf/a.png")));
        assert_eq!(s.at(Area::Agent(0), 0), None);
        for (text, says) in [
            ("[background]\ncolor = 'red'", "line 2: a color looks like"),
            ("[agent.zulu]\n", "line 1: unknown field"),
            ("[background]\ncolour = 'red'", "line 2: unknown field"),
            ("[background]\nopacity = 1.5", "from 0 to 1"),
            ("scanlines = 2", "from 0 to 1"),
        ] {
            let why = parse(text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn colour_covers_the_image_as_asked() {
        let path = std::env::temp_dir().join(format!("aide-test-{}.png", std::process::id()));
        image::RgbImage::from_pixel(40, 10, image::Rgb([200, 100, 0])).save(&path).unwrap();
        let b = Backdrop { image: Some(path.clone()), color: Some(Rgb([0; 3])), opacity: 0.5, dim: 0.5 };
        let Ok(Handle::Rgba { width, height, pixels, .. }) = b.paint((8, 6), 0.0) else { panic!() };
        std::fs::remove_file(&path).unwrap();
        assert_eq!((width, height, &pixels[..4]), (8, 6, &[100, 50, 0, 128][..]));
        assert!(b.paint((8, 6), 0.0).unwrap_err().contains("could not show"));
    }

    #[test]
    fn changes_keep_the_rest_of_the_file() {
        let set = |text: &str, changes: &[Change]| changed(text, changes).unwrap();
        let new = set(EXAMPLE, &[Change::new(&["names", "alpha"], "Builder"), Change::new(&["style"], "nord")]);
        let read = parse(&new).unwrap();
        assert_eq!((read.style.as_str(), read.names.all()[0]), ("nord", Some("Builder")));
        assert!(new.starts_with("# Settings for AIDE"), "{new}");
        // Everything on offer can still be switched on, above the new table.
        let more = parse(&new.replace("#: blur", "blur").replace("#: text", "text")).unwrap();
        assert!(more.blur && more.text.is_some());
        // As 0.1.3 wrote it.
        assert_eq!(parse("fisheye = true").unwrap().fisheye, 0.4);
        assert_eq!(parse("fisheye = 1").unwrap().fisheye, 1.0);

        let own = "# mine\nstyle = \"ember\" # warm\n\n[names] # who\nalpha = \"Ann\"\nbravo = \"Bo\"\n# end\n";
        let new = set(own, &[Change::new(&["style"], "nord"), Change::none(&["names", "alpha"]), Change::none(&["keys"])]);
        assert_eq!(new, own.replace("ember", "nord").replace("alpha = \"Ann\"\n", ""));
        let new = set("", &[Change::new(&["background", "opacity"], 0.9), Change::new(&["colors", "bravo"], "#112233")]);
        assert_eq!(parse(&new).unwrap().colors.all()[1], Some([0x11, 0x22, 0x33]));
        assert!(changed("a = = 1", &[]).is_err());
    }
}
