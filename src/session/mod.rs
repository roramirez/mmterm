use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub active_tab: usize,
    pub tabs: Vec<SavedTab>,
    /// Theme override for this scope; absent means use the global config theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Window geometry captured at save time; absent means use the config size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_state: Option<SavedWindowState>,
}

/// Persisted window geometry so a restored session reopens the way it was left.
/// `fullscreen` takes precedence over `maximized`; `width`/`height` are the last
/// known inner size used when neither flag is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWindowState {
    pub maximized: bool,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub name: Option<String>,
    /// Index into `pane_cwds` that was the active pane (DFS leaf order).
    pub active_pane: usize,
    /// CWD per pane in DFS leaf order; empty = fall back to $HOME.
    pub pane_cwds: Vec<PathBuf>,
    /// Command each pane runs when the session is restored, in the same order
    /// as `pane_cwds`. An empty string or a missing entry means a plain shell.
    /// Set from the "Set Pane Startup Command" prompt, by hand or by a script.
    #[serde(default, skip_serializing_if = "no_pane_commands")]
    pub pane_commands: Vec<String>,
    pub layout: SavedNode,
}

/// `true` when no pane has a command, so the field is left out of the file.
fn no_pane_commands(commands: &[String]) -> bool {
    commands.iter().all(|c| c.trim().is_empty())
}

/// The command saved for the pane in `slot`, or `None` for a plain shell
/// (missing entry, empty or blank string).
pub fn command_for_slot(commands: &[String], slot: usize) -> Option<&str> {
    commands
        .get(slot)
        .map(String::as_str)
        .filter(|c| !c.trim().is_empty())
}

/// The startup command to keep for a pane from what the user typed in the
/// prompt: trimmed, or `None` (plain shell) when it is empty or blank.
pub fn pane_command_from_input(text: &str) -> Option<String> {
    let command = text.trim();
    (!command.is_empty()).then(|| command.to_string())
}

/// The `pane_commands` list of a tab being saved: one entry per pane id of
/// `id_order` (DFS leaf order of the layout, the order of `pane_cwds`), `""`
/// for a pane without a command. Commands follow their pane, whatever splits
/// and closes did to the order since they were set.
pub fn pane_commands_in_order(
    id_order: &[usize],
    command_of: impl Fn(usize) -> Option<String>,
) -> Vec<String> {
    id_order
        .iter()
        .map(|&id| command_of(id).unwrap_or_default())
        .collect()
}

/// The bytes typed into a pane's shell to run its session command: the
/// command followed by Enter.
pub fn command_input(command: &str) -> Vec<u8> {
    let mut bytes = command.as_bytes().to_vec();
    bytes.push(b'\r');
    bytes
}

/// Which restored panes run their session command. `expected` is the number
/// of panes the tab was saved with and `spawned` the ids of those that
/// started, in slot order.
///
/// When every pane started, all of them run. When some failed, the saved
/// layout is dropped and only the first survivor stays on screen, so only
/// that one runs: a command must never run in a pane the user cannot see.
pub fn panes_running_commands<T>(expected: usize, spawned: &[T]) -> &[T] {
    if spawned.len() == expected {
        spawned
    } else {
        &spawned[..spawned.len().min(1)]
    }
}

/// The `(pane id, command)` pairs to run after restoring a tab. `spawned`
/// holds `(slot, pane id)` for every pane that started, so a command always
/// goes to the pane saved in its own slot even when an earlier pane failed.
pub fn commands_to_run<'a>(
    commands: &'a [String],
    expected: usize,
    spawned: &[(usize, usize)],
) -> Vec<(usize, &'a str)> {
    panes_running_commands(expected, spawned)
        .iter()
        .filter_map(|&(slot, id)| command_for_slot(commands, slot).map(|c| (id, c)))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SavedNode {
    Leaf {
        slot: usize,
    },
    Split {
        dir: SavedSplitDir,
        ratio: f32,
        a: Box<SavedNode>,
        b: Box<SavedNode>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum SavedSplitDir {
    H,
    V,
}

/// Returns the session file path for the given scope.
///
/// - `None`  → `~/.config/mmterm/session.toml` (default)
/// - `Some(name)` → `~/.config/mmterm/sessions/<name>.toml`
pub fn session_path_for(scope: Option<&str>) -> PathBuf {
    let base = dirs_next::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mmterm");
    match scope {
        None => base.join("session.toml"),
        Some(name) => base.join("sessions").join(format!("{name}.toml")),
    }
}

/// Returns a sorted list of saved scope names (stems of `*.toml` in the
/// `sessions/` sub-directory of the mmterm config dir).
pub fn list_scopes() -> Vec<String> {
    list_scopes_in(&{
        dirs_next::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("mmterm")
            .join("sessions")
    })
}

pub(crate) fn list_scopes_in(dir: &std::path::Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let raw = e.file_name();
            let s = raw.to_string_lossy();
            s.strip_suffix(".toml").map(|stem| stem.to_string())
        })
        .collect();
    names.sort();
    names
}

/// Directory that holds per-pane scrollback text files for the given scope.
/// - `None`  → `~/.mmterm/default/`
/// - `Some(name)` → `~/.mmterm/<name>/`
///
/// Each scope always gets its own sub-directory so sessions with identical
/// tab/pane counts never share files.
pub fn scrollback_dir_for(scope: Option<&str>) -> PathBuf {
    dirs_next::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".mmterm")
        .join(scope.unwrap_or("default"))
}

/// Path to the scrollback file for one pane slot within a tab.
pub fn scrollback_path_for(scope: Option<&str>, tab: usize, slot: usize) -> PathBuf {
    scrollback_dir_for(scope).join(format!("tab-{tab}-pane-{slot}.txt"))
}

/// Write scrollback lines to a file atomically (`.tmp` → rename).
pub(crate) fn save_scrollback(path: &Path, lines: &[String]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let content = lines.join("\n");
    let tmp = path.with_extension("txt.tmp");
    std::fs::write(&tmp, content.as_bytes())?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Read scrollback lines from a file. Returns an empty vec if the file is missing.
pub(crate) fn load_scrollback(path: &Path) -> Vec<String> {
    match std::fs::read_to_string(path) {
        Ok(s) if !s.is_empty() => s.lines().map(|l| l.to_string()).collect(),
        _ => vec![],
    }
}

pub(crate) fn save_to(path: &std::path::Path, session: &SavedSession) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let content =
        toml::to_string_pretty(session).map_err(|e| anyhow::anyhow!("serialize session: {e}"))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, &content)?;
    std::fs::rename(&tmp, path)?;
    log::info!("Session saved to {}", path.display());
    Ok(())
}

pub(crate) fn load_from(path: &std::path::Path) -> Option<SavedSession> {
    let raw = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return None,
    };
    match toml::from_str::<SavedSession>(&raw) {
        Ok(session) => {
            log::info!("Session loaded from {}", path.display());
            Some(session)
        }
        Err(e) => {
            log::warn!("Failed to parse session {}: {e}", path.display());
            None
        }
    }
}

#[cfg(test)]
#[path = "session_test.rs"]
mod tests;
