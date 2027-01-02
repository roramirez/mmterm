//! Writing your own themes: starting a new theme file from an existing one,
//! and noticing when the file of the theme on screen is edited.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::BUNDLED;

/// How often the theme file on screen is checked for edits.
const WATCH_INTERVAL: Duration = Duration::from_millis(500);

/// A theme name is also a file name, so it is kept to characters that cannot
/// leave the themes directory.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// `content` with its `name = "…"` line set to `name` (added when missing).
fn with_name(content: &str, name: &str) -> String {
    let line = format!("name        = \"{name}\"");
    let is_name = |l: &str| l.split('=').next().is_some_and(|k| k.trim() == "name");
    if !content.lines().any(is_name) {
        return format!("{line}\n{content}");
    }
    let mut out = String::with_capacity(content.len() + name.len());
    for l in content.lines() {
        out.push_str(if is_name(l) { &line } else { l });
        out.push('\n');
    }
    out
}

/// Creates `themes_dir/<name>.toml` as a copy of the theme `base` (the bundled
/// default when `base` cannot be read) and returns its path. Never overwrites
/// an existing theme.
pub fn create_theme(name: &str, base: &str, themes_dir: &Path) -> Result<PathBuf, String> {
    if !valid_name(name) {
        return Err(format!(
            "invalid theme name \"{name}\" — use letters, digits, '-', '_' or '.'"
        ));
    }
    std::fs::create_dir_all(themes_dir)
        .map_err(|e| format!("could not create {}: {e}", themes_dir.display()))?;
    let content = std::fs::read_to_string(themes_dir.join(format!("{base}.toml")))
        .unwrap_or_else(|_| BUNDLED[0].1.to_string());
    let path = themes_dir.join(format!("{name}.toml"));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                format!("theme \"{name}\" already exists — {}", path.display())
            }
            _ => format!("could not create {}: {e}", path.display()),
        })?;
    file.write_all(with_name(&content, name).as_bytes())
        .map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path)
}

/// Remembers which theme file is on screen and when it was last written, so
/// saving the file from an editor re-applies the theme without a restart.
pub struct ThemeWatch {
    name: String,
    stamp: Option<SystemTime>,
    checked: Instant,
}

impl ThemeWatch {
    pub fn new(name: &str, themes_dir: &Path, now: Instant) -> Self {
        Self {
            name: name.to_string(),
            stamp: stamp(name, themes_dir),
            checked: now,
        }
    }

    /// The theme being watched.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the theme file was written since the last call. The file is
    /// looked at no more than once per `WATCH_INTERVAL`; each edit is reported
    /// once. A file that disappears is not an edit.
    pub fn changed(&mut self, themes_dir: &Path, now: Instant) -> bool {
        if now.saturating_duration_since(self.checked) < WATCH_INTERVAL {
            return false;
        }
        self.checked = now;
        let current = stamp(&self.name, themes_dir);
        let changed = current.is_some() && current != self.stamp;
        self.stamp = current;
        changed
    }
}

fn stamp(name: &str, themes_dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(themes_dir.join(format!("{name}.toml")))
        .and_then(|m| m.modified())
        .ok()
}

#[cfg(test)]
#[path = "custom_test.rs"]
mod tests;
