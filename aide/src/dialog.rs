//! The desktop's own dialog to choose a file or a folder, through its portal.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PLACE: &str = "/org/freedesktop/portal/desktop";

/// None if the user chose none. Waits until they are done.
pub fn image() -> Result<Option<PathBuf>, String> {
    let only = only_images();
    ask("Background image", vec![only]).map(first).map_err(|e| format!("No file dialog here ({e}). Type the path of the image instead."))
}

/// The same for a folder.
pub fn folder() -> Result<Option<PathBuf>, String> {
    ask("Project folder", vec![("directory", Value::from(true))]).map(first).map_err(|e| format!("No file dialog here ({e}). Type the folder's path instead."))
}

/// Any number of images. Empty if the user chose none.
pub fn images() -> Result<Vec<PathBuf>, String> {
    let how = vec![only_images(), ("multiple", Value::from(true))];
    ask("Reference images", how).map_err(|e| format!("No file dialog here ({e}). Copy the images in your file manager and paste them here instead."))
}

fn only_images() -> (&'static str, Value<'static>) {
    let kinds: Vec<(u32, &str)> = vec![(1, "image/png"), (1, "image/jpeg"), (1, "image/webp")];
    ("filters", Value::from(vec![("Images", kinds)]))
}

fn first(all: Vec<PathBuf>) -> Option<PathBuf> {
    all.into_iter().next()
}

/// The files that were copied, as addresses or as paths, one on each line.
pub fn paths(copied: &str) -> Vec<PathBuf> {
    let one = |l: &str| path(l).or_else(|| l.starts_with('/').then(|| l.into()));
    copied.lines().map(str::trim).filter_map(one).filter(|p: &PathBuf| p.is_file()).collect()
}

fn ask(title: &str, how: Vec<(&str, Value<'_>)>) -> zbus::Result<Vec<PathBuf>> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let bus = Connection::session()?;
    let me = bus.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let token = format!("aide{}_{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    // Listens first, or a quick answer would be missed.
    let request = Proxy::new(&bus, PORTAL, format!("{PLACE}/request/{me}/{token}"), "org.freedesktop.portal.Request")?;
    let mut answers = request.receive_signal("Response")?;
    let options = how.into_iter().chain([("handle_token", Value::from(token.as_str()))]).collect::<HashMap<_, _>>();
    let dialogs = Proxy::new(&bus, PORTAL, PLACE, "org.freedesktop.portal.FileChooser")?;
    let _: OwnedObjectPath = dialogs.call("OpenFile", &("", title, options))?;
    let Some(answer) = answers.next() else { return Ok(Vec::new()) };
    let (code, mut found): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize()?;
    let uris = found.remove("uris").filter(|_| code == 0).and_then(|v| Vec::<String>::try_from(v).ok());
    Ok(uris.unwrap_or_default().iter().filter_map(|u| path(u)).collect())
}

/// "file:///a%20b" to its path.
fn path(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let mut rest = uri.strip_prefix("file://")?.bytes();
    let mut out = Vec::new();
    while let Some(b) = rest.next() {
        let digit = |b: Option<u8>| (b? as char).to_digit(16);
        out.push(if b == b'%' { (digit(rest.next())? * 16 + digit(rest.next())?) as u8 } else { b });
    }
    out.starts_with(b"/").then(|| std::ffi::OsString::from_vec(out).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_become_paths() {
        assert_eq!(path("file:///home/me/A%20b%C3%A9.png"), Some("/home/me/A bé.png".into()));
        assert!(path("https://example.org/a.png").is_none() && path("file:///a%2").is_none());
    }

    /// On a bus with something that answers for the desktop: see `tools/portal.py`.
    #[test]
    #[ignore]
    fn asks_the_portal() {
        assert_eq!(image(), Ok(Some("/tmp/a b.png".into())));
        assert_eq!(image(), Ok(None));
        assert!(image().is_err());
    }
}
