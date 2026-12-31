//! Our copy of the docs-system plugin, for agents of users who do not have it. It is what `/docs-init`
//! comes from. The files are in `docs-system/`, unchanged from https://github.com/kc01-8/docs-system.

use std::path::{Path, PathBuf};

pub const PLUGIN: &str = "docs-system";
/// Works with the user's own plugin and with ours.
pub const INIT: &str = "/docs-system:docs-init";

macro_rules! files {
    ($($name:literal)*) => { [$(($name, include_str!(concat!("../docs-system/", $name)))),*] };
}

const FILES: [(&str, &str); 15] = files!(
    ".claude-plugin/plugin.json" ".claude-plugin/marketplace.json" "LICENSE" "README.md"
    "skills/docs-init/SKILL.md" "skills/docs-check/SKILL.md" "skills/docs-update/SKILL.md"
    "skills/docs-archive/SKILL.md" "templates/CLAUDE.md.tmpl" "templates/DOCS/README.md.tmpl"
    "templates/DOCS/ARCHITECTURE.md.tmpl" "templates/DOCS/MODULE_MAP.md.tmpl"
    "templates/DOCS/USER_MANUAL.md.tmpl" "templates/DOCS/CHANGELOG.md.tmpl"
    "templates/DOCS/ROADMAP.md.tmpl"
);

/// Puts the plugin in `data`, where this version is not there yet, and returns its folder.
pub fn plugin(data: &Path) -> Result<PathBuf, String> {
    let folder = data.join(PLUGIN);
    for (name, text) in FILES {
        let file = folder.join(name);
        if std::fs::read_to_string(&file).is_ok_and(|there| there == text) {
            continue;
        }
        let write = || {
            std::fs::create_dir_all(file.parent().unwrap_or(&folder))?;
            std::fs::write(&file, text)
        };
        write().map_err(|e| format!("could not write {}: {e}", file.display()))?;
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugin_is_complete() {
        let data = std::env::temp_dir().join(format!("aide-docs-{}", std::process::id()));
        let folder = plugin(&data).unwrap();
        fn count(folder: &Path) -> usize {
            let all = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path());
            all.map(|p| if p.is_dir() { count(&p) } else { 1 }).sum()
        }
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs-system");
        assert_eq!((count(&folder), count(&source)), (15, 15));
        std::fs::remove_dir_all(data).unwrap();
    }
}
