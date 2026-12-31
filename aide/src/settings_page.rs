//! The page behind the Settings button. Everything on it is written to the settings file, and shows
//! once that has been read again.

use crate::keys::{self, Act, SCHEMAS};
use crate::look::{Change, TEXT};
use crate::press::{Face, Press, Status};
use crate::project::AGENTS;
use crate::style::{self, Fill, Look, Rgb8};
use crate::reader::{Health, OLDEST};
use crate::ui::{self, Kind, field, push, swatch, switch, words};
use crate::{App, MIDDLE, Message, agent, commands, look, wayland};
use iced::widget::{column, container, row, space, text};
use iced::{Element, Length, Theme};

/// What is on the page but not in the file yet.
#[derive(Debug, Default)]
pub struct Draft {
    pub names: [String; 4],
    /// Why the name of one of them cannot be used.
    pub bad_name: Option<(usize, String)>,
    pub hex: [String; 4],
    /// Waiting for the new key of this.
    pub capture: Option<Act>,
    pub bad_key: Option<(Act, String)>,
    pub fonts: Vec<String>,
    /// A command being written: what to type, and what the agent gets.
    pub command: (String, String),
    /// The one it replaces.
    pub editing: Option<String>,
    pub bad_command: Option<&'static str>,
}

const COLOR_KEYS: [&str; 4] = ["alpha", "bravo", "charlie", "delta"];

pub fn about(table: &'static str, i: usize) -> [&'static str; 2] {
    [table, COLOR_KEYS[i]]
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

impl App {
    pub(super) fn settings_page(&self) -> Element<'_, Message> {
        let page = column![
            section("Style", self.styles()),
            section("Agents", self.agents()),
            section("Commands", self.command_list()),
            section("Keys", self.key_list()),
            section("Terminals", self.terminals()),
            section("Window", self.window_part()),
            section("Files", self.files()),
        ];
        let page = container(page.spacing(28).width(Length::Fill).max_width(1180)).padding([18, 22]).center_x(Length::Fill);
        ui::scroll(page).into()
    }

    fn styles(&self) -> Element<'_, Message> {
        let mut all: Vec<_> = self.looks.iter().map(|l| sample(l, l.key == self.look.key)).collect();
        let own = container(words("Make your own")).center_x(Length::Fill).center_y(Length::Fill);
        let own = ui::button_in(own, style::ink(), Kind::Plain).width(SAMPLE.0).height(SAMPLE.1).padding(0);
        all.push(own.on_press(Message::OwnStyle).into());
        wrapped(all)
    }

    fn agents(&self) -> Element<'_, Message> {
        let own = self.settings.colors.all();
        let [_, _, yellow, blue, magenta, cyan] = self.look.hues;
        let mix = style::mix;
        // No red or green: those mean failing and passing.
        let choices = [cyan, blue, magenta, yellow, mix(blue, magenta, 0.5), mix(cyan, blue, 0.5), self.look.text];
        let rows = (0..4).map(|i| {
            let name = field(&self.draft.names[i], AGENTS[i], 150.0, move |name| Message::Name(i, name));
            let usual = Message::Change(vec![Change::none(&about("colors", i))]);
            let mut colors = row![].spacing(2);
            for c in choices {
                let change = Change::new(&about("colors", i), style::hex(c));
                colors = colors.push(swatch(c, own[i] == Some(c), Message::Change(vec![change])));
            }
            let hex = field(&self.draft.hex[i], &style::hex(style::now().agents[i]), 86.0, move |hex| Message::Hex(i, hex));
            let shown = words(agent::name(i)).font(ui::bold()).color(agent::color(i));
            let mut line = row![name, choice("Style's color", own[i].is_none(), usual), colors, hex, shown].spacing(9).align_y(MIDDLE);
            if let Some((_, why)) = self.draft.bad_name.as_ref().filter(|bad| bad.0 == i) {
                line = line.push(wrong(why.as_str()));
            }
            line.into()
        });
        column(rows).spacing(9).into()
    }

    fn command_list(&self) -> Element<'_, Message> {
        let on = self.settings.model != look::NO_MODEL;
        let turn = |on| {
            let change = if on { Change::none(&["model"]) } else { Change::new(&["model"], look::NO_MODEL) };
            Message::Change(vec![change])
        };
        let mut model = line("Match other wordings", LONG, switch(on, turn));
        let (state, next) = match &self.health {
            _ if !on => (String::new(), None),
            Health::Unknown => ("Looking for the local model".into(), None),
            Health::Ready => ("Uses a local model. Nothing you type leaves this computer.".into(), None),
            Health::Slow => ("This computer is too slow for the local model.".into(), None),
            Health::Downloading(percent) => (format!("Downloading, {percent}%"), None),
            Health::Missing => ("Needs a local model, 3.2 GB".into(), Some(("Download", Message::Download))),
            Health::NoOllama => ("Needs Ollama, a free program".into(), Some(("Get Ollama", Message::GetOllama))),
            Health::Old(has) => (format!("Needs Ollama {OLDEST} or newer. You have {has}."), Some(("Update Ollama", Message::GetOllama))),
        };
        model = model.push(note(state));
        if let Some((label, press)) = next {
            model = model.push(push(label, Kind::Main, press));
        }
        let suggest = |on| Message::Change(vec![Change::new(&["suggestions"], on)]);
        let suggest = line("Suggest commands", LONG, switch(self.settings.suggestions, suggest));
        let switches = column![model.height(30), suggest.height(30)].spacing(4);

        let small = |name, press| ui::button_in(words(name).size(12), style::ink(), Kind::Plain).padding([2, 9]).on_press(press);
        let known = commands::now();
        let mut list = column![row![container(note("Command")).width(LABEL), note("Sends exactly")].spacing(9)].spacing(4);
        for c in known.iter() {
            let send = container(words(c.send.as_str()).color(style::quiet())).width(420).clip(true);
            let mut line = line(c.name.as_str(), LABEL, send).push(small("Edit", Message::EditCommand(c.name.clone())));
            if c.own {
                let label = if commands::is_ours(&c.name) { "Reset" } else { "Remove" };
                line = line.push(small(label, Message::RemoveCommand(c.name.clone())));
            }
            list = list.push(line.height(26));
        }
        let (name, send) = &self.draft.command;
        let add = if self.draft.editing.is_some() { "Save" } else { "Add" };
        let mut new = row![
            field(name, "New command", LABEL, Message::CommandName).on_submit(Message::AddCommand),
            field(send, "Exact text to send", 420.0, Message::CommandSend).on_submit(Message::AddCommand),
            push(add, if name.is_empty() { Kind::Plain } else { Kind::Main }, Message::AddCommand),
        ];
        if let Some(why) = self.draft.bad_command {
            new = new.push(wrong(why));
        }
        let list = list.push(space().height(2)).push(new.spacing(9).align_y(MIDDLE));

        let mut app: Vec<Element<_>> =
            commands::APP.iter().map(|(name, does, _)| line(*name, 110.0, note(*does)).height(22).into()).collect();
        let rest = app.split_off(app.len().div_ceil(2));
        let app = row![column(app).width(LABEL + 130.0), column(rest)].spacing(16);
        let app = column![note("In AIDE itself"), app].spacing(6);
        column![switches, list, app].spacing(16).into()
    }

    fn key_list(&self) -> Element<'_, Message> {
        let now = self.settings.keys.get("schema").map_or("alt", String::as_str);
        let schemas = SCHEMAS.iter().map(|(name, words, _)| {
            let change = vec![Change::none(&["keys"]), Change::new(&["keys", "schema"], *name)];
            choice(*words, now == *name, Message::Change(change))
        });
        let one = |act: Act| {
            let waits = self.draft.capture == Some(act);
            let inside: Element<_> = match waits {
                true => words("Press the new keys").into(),
                false => ui::caps(&keys::now().of(act).words()),
            };
            let (color, kind) = if waits { (style::accent(), Kind::On) } else { (style::ink(), Kind::Bare) };
            let key = ui::button_in(inside, color, kind).padding([4, 6]).on_press(Message::Capture(act));
            // The caps line up with the other controls, not the edge around them.
            let mut line = line(act.words(), LABEL - 6.0, key);
            if self.settings.keys.contains_key(act.key()) {
                line = line.push(push("Reset", Kind::Plain, Message::Change(vec![Change::none(&["keys", act.key()])])));
            }
            if let Some((_, why)) = self.draft.bad_key.as_ref().filter(|bad| bad.0 == act) {
                line = line.push(wrong(why.as_str()));
            }
            line.height(30).into()
        };
        column![wrapped(schemas.collect()), column(Act::ALL.map(one)).spacing(2)].spacing(12).into()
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
            title = title.push(note("Restart AIDE to see this."));
        }
        let mut all = column![title].spacing(4);
        if wayland() {
            let now = (self.settings.background.opacity * 100.0).round();
            let step = |by: f32| {
                let to = (now + by).clamp(10.0, 100.0);
                (to != now).then(|| Message::Change(vec![Change::new(&["background", "opacity"], f64::from(to) / 100.0)]))
            };
            all = all.push(line("Opacity", LONG, ui::stepper(format!("{now}%"), step(-5.0), step(5.0))).height(30));
            all = all.push(turn("Blur what is behind the window", "blur", self.settings.blur));
        }
        all.into()
    }

    fn files(&self) -> Element<'_, Message> {
        let open = |words, name| push(words, Kind::Plain, Message::OpenFile(name));
        wrapped(vec![
            open("Settings and backgrounds", "settings.toml"),
            open("Graphs", "graphs.toml"),
            open("Your styles", "styles"),
        ])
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
    };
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
        let nyan = looks.iter().find(|l| l.key == "nyan").unwrap();
        std::fs::write(folder.join("x.toml"), own_style(nyan, "Mine")).unwrap();
        let (looks, wrong) = style::load(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(wrong.is_empty(), "{wrong:?}");
        let mine = looks.last().unwrap().clone();
        assert_eq!(mine, Look { key: "x".into(), name: "Mine".into(), own: true, ..nyan.clone() });
    }
}
