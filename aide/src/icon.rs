//! The app's icon. On X11 the window carries it. On Wayland the desktop looks it up by the app's
//! name, so it has to be installed once.

use iced::window::{self, Icon};
use std::path::{Path, PathBuf};

pub const APP: &str = "aide";
const PICTURE: &[u8] = include_bytes!("../icon.png");
const DRAWING: &str = include_str!("../icon.svg");

pub fn icon() -> Option<Icon> {
    let picture = image::load_from_memory(PICTURE).ok()?.into_rgba8();
    let (w, h) = picture.dimensions();
    window::icon::from_rgba(picture.into_raw(), w, h).ok()
}

pub fn picture(side: u32) -> Option<image::RgbaImage> {
    let picture = image::load_from_memory(PICTURE).ok()?;
    Some(picture.resize_exact(side, side, image::imageops::FilterType::CatmullRom).into_rgba8())
}

/// Adds the icon and a desktop entry for this user. Returns the files it wrote.
pub fn install() -> Result<Vec<PathBuf>, String> {
    let home = || std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share"));
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(home).ok_or("no home folder")?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    // Quoted as the desktop entry rules ask.
    let program: String = program.to_string_lossy().chars().flat_map(|c| match c {
        '"' | '`' | '$' | '\\' => vec!['\\', c],
        c => vec![c],
    }).collect();
    // Not in the menu: the app needs to be told which project to open.
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=AIDE\nComment=Direct up to four Claude Code agents\n\
         Exec=\"{program}\" %f\nIcon={APP}\nStartupWMClass={APP}\nCategories=Development;\nNoDisplay=true\n"
    );
    let files = [
        (data.join(format!("icons/hicolor/scalable/apps/{APP}.svg")), DRAWING.as_bytes()),
        (data.join(format!("icons/hicolor/256x256/apps/{APP}.png")), PICTURE),
        (data.join(format!("applications/{APP}.desktop")), entry.as_bytes()),
    ];
    let mut written = Vec::new();
    for (file, content) in files {
        let folder = file.parent().unwrap_or(&data);
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&file, content))
            .map_err(|e| format!("{}: {e}", file.display()))?;
        written.push(file);
    }
    // A running desktop may remember that there was no such icon. Without these tools it only takes
    // until the next login.
    let run = |tool: &str, args: &[&str]| _ = std::process::Command::new(tool).args(args).status();
    run("xdg-icon-resource", &["forceupdate", "--mode", "user"]);
    let kde = "org.kde.KIconLoader.iconChanged";
    run("dbus-send", &["--session", "--type=signal", "/KIconLoader", kde, "int32:0"]);
    Ok(written)
}
