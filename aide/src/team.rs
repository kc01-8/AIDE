//! Agent styles: the names and colours of the four agents, one small file each.

use crate::agent::bad_name;
use crate::style::{Rgb, Rgb8, hex};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Team {
    /// The file's name, which is what the settings say.
    pub key: String,
    pub name: String,
    pub names: [String; 4],
    /// None is the style's.
    pub colors: [Option<Rgb8>; 4],
    pub own: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    names: [String; 4],
    colors: Option<[String; 4]>,
}

macro_rules! ours {
    ($($key:literal)*) => { [$(($key, include_str!(concat!("../agents/", $key, ".toml")))),*] };
}

const FILES: [(&str, &str); 5] = ours!("default" "greek" "planets" "stars" "roles");

/// Whether two of these are the same to the prompt.
pub fn twice(names: &[&str; 4]) -> Option<String> {
    let low = names.map(str::to_lowercase);
    (0..4).find(|&i| low[..i].contains(&low[i])).map(|i| names[i].to_owned())
}

impl Team {
    fn parse(key: &str, text: &str, own: bool) -> Result<Self, String> {
        let f: File = toml::from_str(text).map_err(|e| {
            let before = e.span().and_then(|s| text.get(..s.start)).unwrap_or_default();
            let line = before.matches('\n').count() + 1;
            format!("line {line}: {}", e.message().lines().next().unwrap_or_default())
        })?;
        if let Some((name, why)) = f.names.iter().find_map(|n| Some((n, bad_name(n)?))) {
            return Err(format!("an agent's name {why}, not \"{name}\""));
        }
        if let Some(name) = twice(&f.names.each_ref().map(String::as_str)) {
            return Err(format!("two agents are called \"{name}\""));
        }
        let mut colors = [None; 4];
        for (color, text) in colors.iter_mut().zip(f.colors.into_iter().flatten()) {
            if text != "style" {
                *color = Some(Rgb::try_from(text)?.0);
            }
        }
        Ok(Self { key: key.into(), name: f.name, names: f.names, colors, own })
    }

    pub fn usual() -> Self {
        let (key, text) = FILES[0];
        Self::parse(key, text, false).expect("a test reads it")
    }

    fn text(&self) -> String {
        let quoted = |s: &str| toml_edit::Value::from(s).to_string();
        let list = |all: Vec<String>| all.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(", ");
        let colors = self.colors.map(|c| c.map_or("style".into(), hex)).to_vec();
        format!("name = {}\nnames = [{}]\ncolors = [{}]\n", quoted(&self.name), list(self.names.to_vec()), list(colors))
    }
}

/// Ours, then the user's in the order of their names. Also what is wrong with those that do not work.
pub fn load(folder: &Path) -> (Vec<Team>, Vec<String>) {
    let mut teams: Vec<Team> = FILES.iter().map(|(key, text)| Team::parse(key, text, false).expect("a test reads them")).collect();
    let mut wrong = Vec::new();
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut files: Vec<_> = files.filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    files.sort();
    for file in files {
        let key = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let read = std::fs::read_to_string(&file).map_err(|e| e.to_string());
        match read.and_then(|text| Team::parse(&key, &text, true)) {
            Ok(team) => match teams.iter_mut().find(|t| t.key == key) {
                Some(ours) => *ours = team,
                None => teams.push(team),
            },
            Err(why) => wrong.push(format!("agents/{key}.toml, {why}")),
        }
    }
    (teams, wrong)
}

/// Saves it under its name, over an older one of the user's with that name. Gives its key.
pub fn save(folder: &Path, name: &str, names: [&str; 4], colors: [Option<Rgb8>; 4]) -> Result<String, String> {
    let words = name.to_lowercase();
    let words: Vec<_> = words.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut key = if words.is_empty() { "agents".into() } else { words.join("-") };
    // Ours stay as they are.
    if FILES.iter().any(|(ours, _)| *ours == key) {
        key += "-2";
    }
    let team = Team { key, name: name.into(), names: names.map(Into::into), colors, own: true };
    let file = folder.join(format!("{}.toml", team.key));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&file, team.text()))
        .map_err(|e| format!("could not write {}: {e}", file.display()))?;
    Ok(team.key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::AGENTS;

    #[test]
    fn ours_can_be_read_and_the_first_is_plain() {
        let (teams, wrong) = load(Path::new("/nowhere"));
        assert!(teams.len() == FILES.len() && wrong.is_empty());
        assert_eq!((teams[0].names.each_ref().map(String::as_str), teams[0].colors), (AGENTS, [None; 4]));
        // Red and green mean failing and passing.
        for [r, g, b] in teams.iter().flat_map(|t| t.colors).flatten() {
            assert!(!(r > 200 && g < 120 && b < 120) && !(g > 180 && r < 130 && b < 130), "{r} {g} {b}");
        }
    }

    #[test]
    fn what_is_saved_comes_back() {
        let folder = std::env::temp_dir().join(format!("aide-teams-{}", std::process::id()));
        let names = ["Ann", "Ben", "Cid", "Dee"];
        let colors = [Some([1, 2, 3]), None, None, Some([255, 0, 9])];
        assert_eq!(save(&folder, "The \"A\" team!", names, colors).unwrap(), "the-a-team");
        assert_eq!(save(&folder, "Planets", names, colors).unwrap(), "planets-2");
        std::fs::write(folder.join("bad.toml"), "name = \"x\"\nnames = [\"a\", \"A\", \"b\", \"c\"]").unwrap();
        let (teams, wrong) = load(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        let team = teams.iter().find(|t| t.key == "the-a-team").unwrap();
        assert_eq!((team.name.as_str(), team.names.each_ref().map(String::as_str), team.colors), ("The \"A\" team!", names, colors));
        assert_eq!(wrong, ["agents/bad.toml, two agents are called \"A\""]);
        assert_eq!(teams.len(), FILES.len() + 2);
    }
}
