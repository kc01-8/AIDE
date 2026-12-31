//! Claude Code asks whether a folder is trusted before it starts there, and keeps the answer for the
//! whole project, copies included. AIDE only reads it, so that not every agent asks at once.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// Where Claude Code keeps that, and the account.
pub fn file() -> Option<PathBuf> {
    let folder = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(std::env::home_dir)?;
    Some(folder.join(".claude.json"))
}

pub fn given(root: &Path) -> bool {
    file().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|text| says(&text, root))
}

/// Trust in a folder also counts for those in it.
fn says(text: &str, root: &Path) -> bool {
    let all: Value = serde_json::from_str(text).unwrap_or_default();
    root.ancestors().any(|f| all["projects"][&*f.to_string_lossy()]["hasTrustDialogAccepted"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_counts_for_what_is_inside() {
        let text = r#"{"projects": {"/a/b": {"hasTrustDialogAccepted": true}, "/a/c": {"hasTrustDialogAccepted": false}}}"#;
        for (root, given) in [("/a/b", true), ("/a/b/d", true), ("/a/c", false), ("/a", false), ("/a/bc", false)] {
            assert_eq!(says(text, Path::new(root)), given, "{root}");
        }
        assert!(!says("{", Path::new("/a")));
    }
}
