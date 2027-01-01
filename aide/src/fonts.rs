//! The font of the interface comes with AIDE. Text in a weight that no installed font has is not drawn at all.

use iced::advanced::graphics::text::{cosmic_text::fontdb::Database, font_system};
use std::borrow::Cow;

const OPEN_SANS: [&[u8]; 3] = [
    include_bytes!("../fonts/OpenSans-Regular.ttf"),
    include_bytes!("../fonts/OpenSans-SemiBold.ttf"),
    include_bytes!("../fonts/OpenSans-Bold.ttf"),
];
/// What is used for terminals if nothing else was chosen.
const FIXED: &str = "Noto Sans Mono";

/// Before anything is drawn.
pub fn load() {
    let mut system = font_system().write().unwrap_or_else(|e| e.into_inner());
    OPEN_SANS.into_iter().for_each(|font| system.load_font(Cow::Borrowed(font)));
    if !has(system.db(), FIXED)
        && let Some(name) = usual().filter(|name| has(system.db(), name))
    {
        system.raw().db_mut().set_monospace_family(name);
    }
}

fn has(fonts: &Database, name: &str) -> bool {
    fonts.faces().any(|f| f.families.iter().any(|(family, _)| family == name))
}

/// The system's own fixed-width font.
fn usual() -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family[0]}", "monospace"]).output().ok()?;
    String::from_utf8(out.stdout).ok().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::graphics::text::cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};

    /// As on a system without any fonts.
    #[test]
    fn every_weight_in_use_is_drawn() {
        let mut fonts = Database::new();
        OPEN_SANS.into_iter().for_each(|font| fonts.load_font_data(font.to_vec()));
        fonts.set_sans_serif_family("Open Sans");
        let mut system = FontSystem::new_with_locale_and_db("en-US".into(), fonts);
        for weight in [Weight::NORMAL, Weight::SEMIBOLD, Weight::BOLD] {
            let mut buffer = Buffer::new(&mut system, Metrics::new(13.0, 16.0));
            buffer.set_text("Start", &Attrs::new().family(Family::SansSerif).weight(weight), Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut system, false);
            let glyphs: Vec<_> = buffer.layout_runs().flat_map(|run| run.glyphs.iter().map(|g| g.glyph_id)).collect();
            assert!(glyphs.len() == 5 && !glyphs.contains(&0), "{weight:?}: {glyphs:?}");
        }
    }
}
