//! The page behind the Settings button. Everything on it is written to the settings file, and shows
//! once that has been read again.

use crate::scene::Scene;
use crate::workspace::NAMES;
use crate::keys::{self, Act, SCHEMAS};
use crate::look::{Area, Backdrop, Change, FAINTEST, TEXT};
use crate::press::{Face, Press, Status};
use crate::style::{self, Dot, Fill, Look, Rgb8};
use crate::claim::Mode;
use crate::master;
use crate::team::Team;
use crate::ui::{self, Kind, field, push, swatch, switch, words};
use crate::places::{self, Layout, Shape, Slot};
use crate::{App, MIDDLE, Message, agent, wayland};
use iced::widget::{canvas, column, container, row, space, text};
use iced::{Color, Element, Length, Rectangle, Renderer, Size, Theme, mouse};

/// What is on the page but not in the file yet.
#[derive(Debug, Default)]
pub struct Draft {
    /// The workspace whose agents are on show.
    pub place: usize,
    pub names: [String; 4],
    /// What to save the agents as.
    pub team: String,
    /// Why the name of one of them cannot be used.
    pub bad_name: Option<(usize, String)>,
    /// Of the agents, then of the timeline's dots.
    pub hex: [String; 9],
    /// Waiting for the new key of this.
    pub capture: Option<Act>,
    /// The command for new copies, and the editor, while they are typed.
    pub setup: Option<String>,
    pub editor: Option<String>,
    pub bad_key: Option<(Act, String)>,
    pub fonts: Vec<String>,
    /// Whose background is on show, with a color that is being typed.
    pub area: Area,
    pub ground: String,
    /// The path of an image that is being typed.
    pub image: Option<String>,
}

/// What the sliders set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slide {
    Window,
    Shapes,
    Text,
    /// Of the part that is on show.
    Opacity,
    Dim,
}

const COLOR_KEYS: [&str; 4] = ["alpha", "bravo", "charlie", "delta"];

const ACTION_KEYS: [&str; 5] = ["passed", "failed", "docs", "edits", "claims"];

/// Where the settings have something about the agents of a workspace.
fn within(place: usize, path: &[&'static str]) -> Vec<&'static str> {
    if place == 0 { path.to_vec() } else { [&["violet"], path].concat() }
}

pub fn about(place: usize, table: &'static str, i: usize) -> Vec<&'static str> {
    within(place, &[table, COLOR_KEYS[i]])
}

/// The setting behind a field of `Draft::hex`.
pub fn color_of(place: usize, i: usize) -> Vec<&'static str> {
    if i < 4 { about(place, "colors", i) } else { vec!["actions", ACTION_KEYS[i - 4]] }
}

/// Has a workspace use an agent style. What was changed by hand gives way to it.
pub fn put_on(place: usize, team: &str) -> Vec<Change> {
    vec![Change::none(&within(place, &["names"])), Change::none(&within(place, &["colors"])), Change::new(&within(place, &["team"]), team)]
}

pub fn fonts() -> Vec<String> {
    let mut system = iced::advanced::graphics::text::font_system().write().unwrap_or_else(|e| e.into_inner());
    let faces = system.raw().db().faces().filter(|f| f.monospaced);
    let mut names: Vec<String> = faces.filter_map(|f| Some(f.families.first()?.0.clone())).collect();
    names.retain(|name| !name.to_lowercase().contains("emoji"));
    names.sort_unstable();
    names.dedup();
    names
}

/// How wide a label is, so that the controls beside them line up.
const LABEL: f32 = 190.0;
const LONG: f32 = 290.0;
const SAMPLE: (f32, f32) = (136.0, 54.0);
/// An agent style, as wide as the longest names.
const CARD: f32 = 224.0;

fn note<'a>(label: impl Into<String>) -> iced::widget::Text<'a> {
    text(label.into()).size(12).color(style::quiet())
}

fn wrong<'a>(why: impl Into<String>) -> Element<'a, Message> {
    text(why.into()).size(12).color(style::attention()).into()
}

fn section<'a>(name: &'a str, inside: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![text(name).size(15).font(ui::bold()).color(style::accent()), inside.into()].spacing(12).into()
}

/// What it is, with its control right beside it.
fn line<'a>(name: impl Into<String>, width: f32, control: impl Into<Element<'a, Message>>) -> iced::widget::Row<'a, Message> {
    row![container(words(name)).width(width).clip(true), control.into()].spacing(9).align_y(MIDDLE)
}

fn choice<'a>(label: impl Into<String>, on: bool, press: Message) -> Element<'a, Message> {
    push(label, if on { Kind::On } else { Kind::Plain }, press)
}

fn wrapped<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    row(items).spacing(8).wrap().vertical_spacing(8).into()
}

fn sample<'a>(look: &Look, on: bool) -> Element<'a, Message> {
    let (ground, ink) = (style::color(look.background), style::color(look.text));
    let [red, green, yellow, blue, magenta, cyan] = look.hues;
    let dots = [cyan, blue, magenta, yellow, red, green].map(|c| {
        let look = move |_: &Theme| ui::filled(style::color(c), 4.5);
        container(space()).width(9).height(9).style(look).into()
    });
    let inside = column![container(words(look.name.clone()).color(ink)).clip(true), row(dots).spacing(4)].spacing(8);
    let face = move |status| {
        let (line, thick) = match (on, status) {
            (true, _) => (style::ink(), 2.0),
            (_, Status::Hovered | Status::Pressed) => (ink.scale_alpha(0.6), 1.0),
            _ => (style::ink().scale_alpha(0.16), 1.0),
        };
        Face { back: ground, ink, line, thick, round: ui::ROUND }
    };
    Press::new(inside, face)
        .width(SAMPLE.0)
        .height(SAMPLE.1)
        .padding([9, 12])
        .on_press(Message::Change(vec![Change::new(&["style"], look.key.as_str())]))
        .into()
}

/// A small picture of how agents share the space.
struct Icon(&'static [Slot], Color);

const ICON: Size = Size::new(26.0, 18.0);

impl<M> canvas::Program<M> for Icon {
    type State = ();

    fn draw(&self, _: &(), r: &Renderer, _: &Theme, area: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(r, area.size());
        for &at in self.0 {
            let part = places::slot(ICON, 2.0, at);
            let shape = canvas::Path::rounded_rectangle(part.position(), part.size(), 2.0.into());
            frame.fill(&shape, self.1.scale_alpha(style::clear()[0]));
        }
        vec![frame.into_geometry()]
    }
}

impl App {
    pub(super) fn settings_page(&self) -> Element<'_, Message> {
        let page = column![
            section("Style", self.styles()),
            section("Backgrounds and transparency", self.backgrounds()),
            section("Agents", self.agents()),
            section("Worktrees", self.copies()),
            section("Layout", self.layout()),
            section("Timeline colors", self.dots()),
            section("Master prompt", self.master_prompt()),
            section("Roadmap claims", self.claims()),
            section("GitHub", self.github()),
            section("Keyboard shortcuts", self.key_list()),
            section("Font", self.terminals()),
            section("Window", self.window_part()),
            section("Files", self.files()),
        ];
        let page = container(page.spacing(28).width(Length::Fill).max_width(1180)).padding([18, 22]).center_x(Length::Fill);
        ui::scroll(page).into()
    }

    fn styles(&self) -> Element<'_, Message> {
        let mut all: Vec<_> = self.looks.iter().map(|l| sample(l, l.key == self.look.key)).collect();
        let own = container(words("New style")).center_x(Length::Fill).center_y(Length::Fill);
        let own = ui::button_in(own, style::ink(), Kind::Plain).width(SAMPLE.0).height(SAMPLE.1).padding(0);
        all.push(own.on_press(Message::OwnStyle).into());
        wrapped(all)
    }

    fn backgrounds(&self) -> Element<'_, Message> {
        let s = &self.settings;
        // A slider keeps room for its handle, so its label is narrower.
        let slide = |what: Slide, least: f32, now: f32| {
            ui::percent(least * 100.0, (now * 100.0).round(), move |v| Message::Slide(what, v / 100.0), Message::Slid(what))
        };
        let mut all = column![].spacing(4);
        if wayland() {
            all = all.push(line("Window opacity", LABEL - 12.0, slide(Slide::Window, 0.0, s.background.opacity)).height(30));
        }
        all = all.push(line("UI elements opacity", LABEL - 12.0, slide(Slide::Shapes, 0.0, s.ui_opacity)).height(30));
        all = all.push(line("Text opacity", LABEL - 12.0, slide(Slide::Text, FAINTEST, s.text_opacity)).height(30));
        if wayland() {
            let blur = switch(s.blur, |on| Message::Change(vec![Change::new(&["blur"], on)]));
            all = all.push(line("Blur background", LABEL, blur).height(30));
        }
        let area = self.draft.area;
        let parts = Area::ALL.map(|a| {
            let name = match a {
                Area::App => "Global",
                Area::Workspace => "All agents",
                Area::Bar => "Top bar",
                Area::Prompt => "Master prompt",
                Area::Timeline => "Timeline",
                Area::Usage => "Usage",
                Area::Panel => "Roadmap",
                Area::Graphs => "Graphs",
                Area::Agent(i) => ["Agent 1", "Agent 2", "Agent 3", "Agent 4"][i],
            };
            choice(name, a == area, Message::Ground(a))
        });
        let table = area.table(self.here.place);
        let path = |key: &'static str| [&table[..], &[key]].concat();
        let own = if area == Area::App { Some(&s.background) } else { s.at(area, self.here.place) };
        let usual = Backdrop::default();
        let now = own.unwrap_or(&usual);
        let undo = |key| ui::undo(Message::Change(vec![Change::none(&path(key))]));

        let set = now.image.as_ref().map(|i| i.display().to_string()).unwrap_or_default();
        let shown = self.draft.image.as_ref().unwrap_or(&set);
        let image = field(shown, "None", 330.0, |typed| Message::GroundImage(typed, false));
        let image = image.on_submit(Message::GroundImage(shown.clone(), true));
        let mut image = line("Image", LABEL, image).push(push("Choose…", Kind::Plain, Message::PickImage));
        if now.image.is_some() {
            image = image.push(undo("image"));
        }
        let [_, _, yellow, blue, magenta, cyan] = self.look.hues;
        let ground = self.look.background;
        let mut colors = row![swatch(ground, now.color.is_none(), true, Message::Change(vec![Change::none(&path("color"))]))].spacing(2);
        for c in [[0; 3], style::mix(ground, blue, 0.25), style::mix(ground, magenta, 0.25), style::mix(ground, cyan, 0.25), style::mix(ground, yellow, 0.25), self.look.text] {
            let on = now.color.is_some_and(|own| own.0 == c);
            colors = colors.push(swatch(c, on, false, Message::Change(vec![Change::new(&path("color"), style::hex(c))])));
        }
        let hint = style::hex(now.color.map_or(ground, |c| c.0));
        let color = line("Color", LABEL, colors).push(field(&self.draft.ground, &hint, 86.0, Message::GroundHex));
        let mut part = column![wrapped(parts.into()), image.height(30), color.height(30)].spacing(6);
        if now.image.is_some() {
            part = part.push(line("Image tint", LABEL - 12.0, slide(Slide::Dim, 0.0, now.dim)).height(30));
        }
        // The app's own is the window's.
        if area != Area::App {
            part = part.push(line("Opacity", LABEL - 12.0, slide(Slide::Opacity, 0.0, now.opacity)).height(30));
        }
        column![all, part].spacing(14).into()
    }

    fn agents(&self) -> Element<'_, Message> {
        let place = self.draft.place;
        let (_, names, own) = self.settings.agents_of(place);
        let (own, names, worn) = (own.all(), names.all(), &self.teams_on[place]);
        let [_, _, yellow, blue, magenta, cyan] = self.look.hues;
        let mix = style::mix;
        // No red or green: those mean failing and passing.
        let choices = [cyan, blue, magenta, yellow, mix(blue, magenta, 0.5), mix(cyan, blue, 0.5), self.look.text];
        let rows = (0..4).map(|i| {
            let name = field(&self.draft.names[i], &worn.names[i], 150.0, move |name| Message::Name(i, name));
            let usual = worn.colors[i].unwrap_or(self.look.agents[i]);
            let set = |change| Message::Change(vec![change]);
            let mut colors = row![swatch(usual, own[i].is_none(), true, set(Change::none(&about(place, "colors", i))))].spacing(2);
            for c in choices {
                colors = colors.push(swatch(c, own[i] == Some(c), false, set(Change::new(&about(place, "colors", i), style::hex(c)))));
            }
            let hex = field(&self.draft.hex[i], &style::hex(own[i].unwrap_or(usual)), 86.0, move |hex| Message::Hex(i, hex));
            let shown = words(agent::name_in(place, i)).font(ui::bold()).color(style::color(own[i].unwrap_or(usual)));
            let mut line = row![name, colors, hex].spacing(9).align_y(MIDDLE);
            if own[i].is_some() || names[i].is_some() {
                line = line.push(ui::undo(Message::UndoAgent(i)));
            }
            line = line.push(shown);
            if let Some((_, why)) = self.draft.bad_name.as_ref().filter(|bad| bad.0 == i) {
                line = line.push(wrong(why.as_str()));
            }
            line.height(28).into()
        });
        let teams = self.teams.iter().map(|t| self.team_card(t)).collect();
        let name = field(&self.draft.team, "My agents", 150.0, Message::TeamName);
        let ready = !self.draft.team.trim().is_empty() && self.draft.bad_name.is_none();
        let save = ui::button_in(words("Save"), style::accent(), Kind::On).on_press_maybe(ready.then_some(Message::SaveTeam));
        let save = row![name.on_submit_maybe(ready.then_some(Message::SaveTeam)), save].spacing(9).align_y(MIDDLE);
        let which = (0..2).map(|p| choice(NAMES[p].to_owned(), p == place, Message::AgentsOf(p)));
        column![line("Workspace", LABEL, row(which).spacing(6)), wrapped(teams), column(rows).spacing(9), save].spacing(14).into()
    }

    /// Everyone's name in their color.
    fn team_card<'a>(&self, team: &'a Team) -> Element<'a, Message> {
        let on = team.key == self.teams_on[self.draft.place].key;
        let names = (0..4).map(|i| {
            let color = team.colors[i].unwrap_or(self.look.agents[i]);
            text(team.names[i].as_str()).size(11).wrapping(text::Wrapping::None).color(style::color(color)).into()
        });
        let inside = column![container(words(team.name.as_str())).clip(true), container(row(names).spacing(7)).clip(true)].spacing(3);
        let face = move |status| {
            let ink = style::ink();
            let (line, thick) = match (on, status) {
                (true, _) => (ink, 2.0),
                (_, Status::Hovered | Status::Pressed) => (ink.scale_alpha(0.6), 1.0),
                _ => (ink.scale_alpha(0.16), 1.0),
            };
            Face { back: ink.scale_alpha(0.03), ink, line, thick, round: ui::ROUND }
        };
        let load = put_on(self.draft.place, &team.key);
        Press::new(inside, face).width(CARD).height(SAMPLE.1).padding([8, 12]).on_press(Message::Change(load)).into()
    }

    fn layout(&self) -> Element<'_, Message> {
        let now = self.settings.layout;
        let pick = |label: &'static str, agents: usize, key: &'static str, shape: Shape| {
            let on = shape == if agents == 2 { now.two } else { now.three };
            let slots = Layout { two: shape, three: shape }.slots(agents);
            let color = if on { style::accent() } else { style::ink() };
            let icon = canvas(Icon(slots, color.scale_alpha(if on { 0.9 } else { 0.45 }))).width(ICON.width).height(ICON.height);
            let value = if shape == Shape::Portrait { "portrait" } else { "landscape" };
            ui::button_in(row![icon, words(label)].spacing(9).align_y(MIDDLE), color, if on { Kind::On } else { Kind::Plain })
                .on_press(Message::Change(vec![Change::new(&["layout", key], value)]))
        };
        let two = row![pick("Portrait", 2, "two", Shape::Portrait), pick("Landscape", 2, "two", Shape::Landscape)];
        let three = row![
            pick("Portrait", 3, "three", Shape::Portrait),
            pick("Landscape", 3, "three", Shape::Landscape),
        ];
        column![
            line("Two agents", LABEL, two.spacing(6)),
            line("Three agents", LABEL, three.spacing(6)),
            line("Default agents", LABEL, self.how_many()),
        ]
        .spacing(8)
        .into()
    }

    /// How many agents a new project starts with.
    fn how_many(&self) -> Element<'_, Message> {
        let pick = |n: i64| choice(n.to_string(), self.agents_at_first() as i64 == n, Message::Change(vec![Change::new(&["agents"], n)]));
        row((1..=4).map(pick)).spacing(6).into()
    }

    /// The first start: what most people want to choose before anything runs.
    pub(super) fn setup_page(&self) -> Element<'_, Message> {
        let teams = self.teams.iter().map(|t| self.team_card(t)).collect();
        let agents = column![line("Number of agents", LABEL, self.how_many()), wrapped(teams)].spacing(12);
        let start = ui::button_in(words("Start").font(ui::bold()), style::accent(), Kind::Main).padding([8, 26]);
        let page = column![
            section("Project", self.project_list()),
            section("Agents", agents),
            section("Style", self.styles()),
            section("Keyboard shortcuts", self.schemas()),
        ];
        let page = container(page.spacing(26).width(Length::Fill).max_width(960)).padding([18, 22]).center_x(Length::Fill);
        let about: Element<_> = match &self.here.start.wrong {
            Some(why) => wrong(why.as_str()),
            None => note("You can change these later in Settings.").into(),
        };
        // Never off: who cannot go on has to be told why.
        let start = row![start.on_press(Message::Open(None)), about].spacing(14).align_y(MIDDLE);
        let missing = !master::installed() && self.program.is_empty();
        let missing = missing.then(|| wrong("Claude Code is not installed. Get it at claude.com/claude-code"));
        let start = column![].push_maybe(missing).push(start).spacing(10).width(Length::Fill).max_width(960);
        let start = container(start).padding([12, 22]).center_x(Length::Fill);
        // Below what scrolls, so that it is there in a small window too.
        column![ui::scroll(page).height(Length::Fill), start].into()
    }

    fn claims(&self) -> Element<'_, Message> {
        let now = self.settings.claims;
        let all = [("Shared", "shared", Mode::Shared), ("Local", "local", Mode::Local), ("Off", "off", Mode::Off)];
        let all = all.map(|(label, key, mode)| choice(label, now == mode, Message::Change(vec![Change::new(&["claims"], key)])));
        let about = match now {
            Mode::Shared => "Agents claim roadmap items before they start. Claims are pushed to the Git remote with your Git name.",
            Mode::Local => "Agents claim roadmap items before they start. Claims stay on this computer.",
            Mode::Off => "Agents start without claiming roadmap items.",
        };
        column![row(all).spacing(6), note(about)].spacing(8).into()
    }

    fn dots(&self) -> Element<'_, Message> {
        let own = self.settings.actions.all();
        let [red, green, yellow, blue, magenta, cyan] = self.look.hues;
        let names = ["Tests passed", "Tests failed", "Docs", "Edits", "Roadmap claims"];
        let usual = [Some(green), Some(red), Some(yellow), None, Some(blue)];
        let rows = (0..5).map(|i| {
            let path = color_of(0, 4 + i);
            let set = |value: String| Message::Change(vec![Change::new(&path, value)]);
            let none = Message::Change(vec![Change::none(&path)]);
            // Red and green stay with the tests.
            let choices = if i < 2 { vec![green, red, cyan, blue, magenta, yellow] } else { vec![yellow, cyan, blue, magenta, self.look.text] };
            let mut colors = row![].spacing(2);
            if let Some(usual) = usual[i] {
                colors = colors.push(swatch(usual, own[i].is_none(), true, none.clone()));
            }
            for c in choices.into_iter().filter(|c| Some(*c) != usual[i]) {
                colors = colors.push(swatch(c, own[i] == Some(Dot::Own(c)), false, set(style::hex(c))));
            }
            let hint = style::now().acts[i].map_or("#rrggbb".into(), style::hex);
            let hex = field(&self.draft.hex[4 + i], &hint, 86.0, move |hex| Message::Hex(4 + i, hex));
            let agents = own[i] == Some(Dot::Agent) || own[i].is_none() && usual[i].is_none();
            let agents = choice("Agent color", agents, if usual[i].is_none() { none } else { set("agent".into()) });
            line(names[i], LABEL, container(colors).width(170)).push(hex).push(agents).into()
        });
        column(rows).spacing(8).into()
    }

    fn master_prompt(&self) -> Element<'_, Message> {
        let now = self.settings.master.as_str();
        let models = [("Sonnet", "sonnet"), ("Haiku", "haiku"), ("Off", master::OFF)];
        let models = models.map(|(label, model)| choice(label, now == model, Message::Change(vec![Change::new(&["master"], model)])));
        let about = match now {
            master::OFF => "Messages go to the first free agent.",
            _ if self.master.is_none() => "Requires Claude Code.",
            _ => "Uses your Claude plan.",
        };
        let model = line("Model", LONG, row(models).spacing(6)).push(note(about));
        let suggest = |on| Message::Change(vec![Change::new(&["suggestions"], on)]);
        let suggest = line("Suggest commands", LONG, switch(self.settings.suggestions, suggest));
        column![model.height(30), suggest.height(30)].spacing(4).into()
    }

    fn schemas(&self) -> Element<'_, Message> {
        let now = self.settings.keys.get("schema").map_or("alt", String::as_str);
        let one = |(name, words, _): &(&'static str, &'static str, _)| {
            let change = vec![Change::none(&["keys"]), Change::new(&["keys", "schema"], *name)];
            choice(*words, now == *name, Message::Change(change))
        };
        wrapped(SCHEMAS.iter().map(one).collect())
    }

    fn key_list(&self) -> Element<'_, Message> {
        let one = |act: Act| {
            let waits = self.draft.capture == Some(act);
            let inside: Element<_> = match waits {
                true => words("Press a shortcut").into(),
                false => ui::caps(&keys::now().of(act).words()),
            };
            let (color, kind) = if waits { (style::accent(), Kind::On) } else { (style::ink(), Kind::Bare) };
            let key = ui::button_in(inside, color, kind).padding([4, 6]).on_press(Message::Capture(act));
            // The caps line up with the other controls, not the edge around them.
            let mut line = line(act.words(), LABEL - 6.0, key);
            if self.settings.keys.contains_key(act.key()) {
                line = line.push(ui::undo(Message::Change(vec![Change::none(&["keys", act.key()])])));
            }
            if let Some((_, why)) = self.draft.bad_key.as_ref().filter(|bad| bad.0 == act) {
                line = line.push(wrong(why.as_str()));
            }
            line.height(30).into()
        };
        column![self.schemas(), column(Act::ALL.map(one)).spacing(2)].spacing(12).into()
    }

    fn terminals(&self) -> Element<'_, Message> {
        let now = self.text_size();
        let step = |by: f32| {
            let to = (now + by).clamp(*TEXT.start(), *TEXT.end());
            (to != now).then(|| Message::Change(vec![Change::new(&["text"], f64::from(to))]))
        };
        let size = line("Text size", LABEL, ui::stepper(format!("{now}"), step(-1.0), step(1.0)));
        let font = self.font_name();
        let mut fonts = vec![choice("System default", font.is_none(), Message::Change(vec![Change::none(&["font"])]))];
        for name in &self.draft.fonts {
            let change = Change::new(&["font"], name.as_str());
            fonts.push(choice(name.as_str(), font.as_ref() == Some(name), Message::Change(vec![change])));
        }
        column![size, wrapped(fonts)].spacing(12).into()
    }

    fn window_part(&self) -> Element<'_, Message> {
        let turn = |words: &'static str, key: &'static str, on: bool| {
            line(words, LONG, switch(on, move |on| Message::Change(vec![Change::new(&[key], on)]))).height(30)
        };
        let frame = self.settings.system_frame;
        let mut title = turn("Use system title bar and borders", "system_frame", frame);
        // Only while the open window still has the other kind.
        if frame == self.own_frame {
            title = title.push(note("Restart required."));
        }
        let tray = turn("Close to tray", "tray", self.settings.tray);
        let resume = turn("Resume on startup", "resume", self.settings.resume);
        let notes = turn("Notifications", "notifications", self.settings.notifications);
        let glow = turn("Glow", "glow", self.settings.glow);
        let motion = turn("Motion", "motion", self.settings.motion);
        column![title, resume, tray, notes, glow, motion].spacing(4).into()
    }

    fn github(&self) -> Element<'_, Message> {
        let on = self.settings.github;
        let show = line("Show checks and pull requests", LONG, switch(on, |on| Message::Change(vec![Change::new(&["github"], on)]))).height(30);
        let missing = on && terminal::path::find("gh").is_none();
        column![show].push_maybe(missing.then(|| note("Requires the GitHub CLI. Install gh, then run: gh auth login"))).spacing(6).into()
    }

    fn copies(&self) -> Element<'_, Message> {
        let Some(project) = self.here.project.as_ref().filter(|p| p.git) else {
            return note("Requires a Git repository.").into();
        };
        let set = self.settings.setup.get(&project.root().display().to_string());
        let shown = self.draft.setup.as_ref().or(set).map_or("", String::as_str);
        let command = line("Setup command", LABEL, field(shown, "npm install", 330.0, Message::Setup)).height(30);
        let about = note("Runs once in each new worktree. Files listed in .worktreeinclude are copied too, or .env files by default.");
        column![command, about].spacing(6).into()
    }

    fn files(&self) -> Element<'_, Message> {
        let open = |words, name| push(words, Kind::Plain, Message::OpenFile(name));
        let shown = self.draft.editor.as_ref().or(self.settings.editor.as_ref()).map_or("", String::as_str);
        let editor = line("Editor", LABEL, field(shown, "System default", 330.0, Message::Editor)).height(30);
        let files = wrapped(vec![
            open("Settings", "settings.toml"),
            open("Graphs", "graphs.toml"),
            open("Styles", "styles"),
            open("Agents", "agents"),
        ]);
        column![editor, files].spacing(12).into()
    }
}

/// A file for a style of the user's own, which begins as the one in use.
pub fn own_style(look: &Look, name: &str) -> String {
    let hex = |c: Rgb8| style::hex(c);
    let [red, green, yellow, blue, magenta, cyan] = look.hues.map(hex);
    let agents = look.agents.map(|c| format!("\"{}\"", hex(c))).join(", ");
    let fill = match look.fill {
        Fill::Shaded => "shaded",
        Fill::Flat => "flat",
        Fill::Fade => "fade",
        Fill::Rainbow => "rainbow",
        Fill::Spots => "spots",
        Fill::Swirl => "swirl",
        Fill::Mushrooms => "mushrooms",
        Fill::Code => "code",
    };
    let scene = look.scene.map(|s| match s {
        Scene::World => "world",
        Scene::Weather => "weather",
    });
    // The comments of our own style explain each part.
    let mut text = String::new();
    for line in style::FILES[0].1.lines().skip_while(|l| !l.is_empty()) {
        let value = match line.split(" = ").next().unwrap_or_default() {
            "name" => format!("\"{name}\""),
            "background" => format!("\"{}\"", hex(look.background)),
            "text" => format!("\"{}\"", hex(look.text)),
            "red" => format!("\"{red}\""),
            "green" => format!("\"{green}\""),
            "yellow" => format!("\"{yellow}\""),
            "blue" => format!("\"{blue}\""),
            "magenta" => format!("\"{magenta}\""),
            "cyan" => format!("\"{cyan}\""),
            "agents" => format!("[{agents}]"),
            "fill" => format!("\"{fill}\""),
            "raised" => look.raised.to_string(),
            "outlines" => look.outlines.to_string(),
            "# scene" if let Some(scene) = scene => {
                text += &format!("scene = \"{scene}\"\n");
                continue;
            }
            _ => {
                text += line;
                text += "\n";
                continue;
            }
        };
        text += &format!("{} = {value}\n", line.split(" = ").next().unwrap_or_default());
    }
    format!("# A style for AIDE. Changes show as soon as you save this file.\n{text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_of_ones_own_begins_as_the_one_in_use() {
        let folder = std::env::temp_dir().join(format!("aide-own-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (looks, _) = style::load(&folder);
        for key in ["nyan", "world", "weather"] {
            let theirs = looks.iter().find(|l| l.key == key).unwrap();
            std::fs::write(folder.join("x.toml"), own_style(theirs, "Mine")).unwrap();
            let (looks, wrong) = style::load(&folder);
            assert!(wrong.is_empty(), "{wrong:?}");
            let mine = looks.last().unwrap().clone();
            assert_eq!(mine, Look { key: "x".into(), name: "Mine".into(), own: true, ..theirs.clone() });
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
