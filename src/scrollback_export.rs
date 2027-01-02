//! Export of a pane's scrollback and visible screen as plain text: to a file
//! next to the session logs, or to a temporary file opened in the user's
//! editor. Naming, path building and the editor command are pure functions;
//! the `impl App` at the bottom does the I/O.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::App;
use crate::logging;

/// Where an export goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    /// A timestamped file in the log directory.
    File,
    /// A temporary file, opened in the editor.
    Editor,
}

/// The timestamp part of an export file name, e.g. `20270102T153045`.
pub fn export_stamp(now: chrono::NaiveDateTime) -> String {
    now.format("%Y%m%dT%H%M%S").to_string()
}

/// File name of an export taken at `stamp` (see [`export_stamp`]) of pane
/// `pane_id`.
pub fn export_file_name(stamp: &str, pane_id: usize) -> String {
    format!("mmterm-scrollback-{stamp}-pane{pane_id}.txt")
}

/// Path of a saved export: the session-log directory (`logging.log_dir`,
/// `~/.mmterm` when empty) plus the export file name.
pub fn save_path(log_dir: &str, stamp: &str, pane_id: usize) -> PathBuf {
    Path::new(&logging::resolve_log_dir(log_dir)).join(export_file_name(stamp, pane_id))
}

/// Path of the temporary export handed to the editor.
pub fn temp_path(temp_dir: &Path, stamp: &str, pane_id: usize) -> PathBuf {
    temp_dir.join(export_file_name(stamp, pane_id))
}

/// The file content for the logical lines of a pane: one line each, every
/// line newline-terminated. No lines gives an empty file.
pub fn export_text(lines: &[String]) -> String {
    let mut text = String::with_capacity(lines.iter().map(|l| l.len() + 1).sum());
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// The editor to run: `$VISUAL`, else `$EDITOR`; a blank value counts as
/// unset. `None` means neither is set.
pub fn editor_program(visual: Option<&str>, editor: Option<&str>) -> Option<String> {
    [visual, editor]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|v| !v.is_empty())
        .map(str::to_string)
}

/// `path` as a single shell word: wrapped in single quotes, with every
/// single quote inside written as `'\''`.
pub fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

/// The bytes typed into a fresh shell to open `path` in `editor`: the editor
/// exactly as the variable holds it (so `code -w` keeps its argument), the
/// quoted path, and Enter.
pub fn editor_input(editor: &str, path: &Path) -> Vec<u8> {
    format!("{editor} {}\r", shell_quote(path)).into_bytes()
}

/// The sibling file an export is written to before being renamed into place.
fn partial_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

/// Create `path` for writing, readable by the owner only: a pane's output
/// can hold anything that was on screen.
fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)
}

/// Write `text` to `path` atomically: the directory is created if missing,
/// the text goes to `<path>.tmp` and that file is renamed over `path`, so a
/// reader never sees a half-written export.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let partial = partial_path(path);
    let written = create_private(&partial).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    });
    let result = written.and_then(|()| std::fs::rename(&partial, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

impl App {
    /// The active pane's id and its scrollback plus visible screen as text.
    fn active_pane_text(&self) -> Option<(usize, String)> {
        let tab = self.state.tabs.get(self.state.active_tab)?;
        let entry = tab.panes.get(&tab.active)?;
        let grid = entry.pane.grid_read()?;
        Some((tab.active, export_text(&grid.scrollback_as_text())))
    }

    /// Export the active pane's scrollback and visible screen to `target`.
    pub(crate) fn do_export_scrollback(&mut self, target: ExportTarget) {
        let Some((pane_id, text)) = self.active_pane_text() else {
            return;
        };
        let stamp = export_stamp(chrono::Local::now().naive_local());
        let path = match target {
            ExportTarget::File => save_path(&self.state.config.logging.log_dir, &stamp, pane_id),
            ExportTarget::Editor => temp_path(&std::env::temp_dir(), &stamp, pane_id),
        };
        if let Err(e) = write_atomic(&path, &text) {
            log::warn!("scrollback export to {} failed: {e}", path.display());
            return;
        }
        log::info!("scrollback exported: {}", path.display());
        match target {
            // Reported the way a screenshot is: its path lands on the clipboard.
            ExportTarget::File => self
                .state
                .copy_text_to_clipboard(path.to_string_lossy().into_owned()),
            ExportTarget::Editor => self.open_in_editor(&path),
        }
    }

    /// Open `path` in `$VISUAL` / `$EDITOR` in a new tab; with neither set,
    /// or when the tab cannot be opened, hand it to the platform opener.
    fn open_in_editor(&mut self, path: &Path) {
        let visual = std::env::var("VISUAL").ok();
        let editor = std::env::var("EDITOR").ok();
        let typed = editor_program(visual.as_deref(), editor.as_deref())
            .is_some_and(|program| self.run_in_new_tab(&editor_input(&program, path)));
        if !typed {
            crate::input::mouse_ops::open_url(&path.to_string_lossy());
        }
    }

    /// Open a tab and type `input` into its shell. False when the tab could
    /// not be opened or written to.
    fn run_in_new_tab(&mut self, input: &[u8]) -> bool {
        let tabs_before = self.state.tabs.len();
        self.do_new_tab();
        if self.state.tabs.len() == tabs_before {
            return false;
        }
        let active = self.tab().active;
        let typed = self
            .tab_mut()
            .panes
            .get_mut(&active)
            .is_some_and(|entry| entry.pty.write_input(input).is_ok());
        self.request_redraw();
        typed
    }
}

#[cfg(test)]
#[path = "scrollback_export_test.rs"]
mod tests;
