//! Files dropped on the window: shell quoting of the path and the decision of
//! which pane receives it. Everything but `App::handle_dropped_file` is pure.

use std::path::Path;

use crate::App;
use crate::input::InputMode;
use crate::input_ops::bracketed_paste_encode;

/// Characters that never need quoting in a POSIX shell word.
fn is_safe_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_./-+,:@%=".contains(&b)
}

/// Quote `bytes` so a shell reads them back as one literal word.
///
/// - only safe characters (`A-Za-z0-9_./-+,:@%=`): returned unchanged;
/// - otherwise wrapped in single quotes, an embedded `'` written as `'\''`;
/// - when the text holds a control character (newline, tab, ESC, DEL, C1…) or
///   bytes that are not valid UTF-8, ANSI-C quoting (`$'…'`) is used instead
///   and those bytes are written as `\n`, `\t`, `\r` or `\xHH`. No raw control
///   byte is ever emitted, so a newline in a file name cannot run a command
///   and an ESC cannot close a bracketed paste early. `$'…'` is understood by
///   bash, zsh and ksh; it is not POSIX `sh` and not fish.
/// - the empty string becomes `''`.
pub fn shell_quote_bytes(bytes: &[u8]) -> String {
    if !bytes.is_empty() && bytes.iter().all(|&b| is_safe_byte(b)) {
        // All ASCII, so this cannot be lossy.
        return String::from_utf8_lossy(bytes).into_owned();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) if !s.chars().any(char::is_control) => {
            format!("'{}'", s.replace('\'', "'\\''"))
        }
        _ => ansi_c_quote(bytes),
    }
}

fn push_hex(out: &mut String, bytes: &[u8]) {
    for b in bytes {
        out.push_str(&format!("\\x{b:02X}"));
    }
}

fn ansi_c_quote(bytes: &[u8]) -> String {
    let mut out = String::from("$'");
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '\'' => out.push_str("\\'"),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                c if c.is_control() => {
                    let mut buf = [0u8; 4];
                    push_hex(&mut out, c.encode_utf8(&mut buf).as_bytes());
                }
                c => out.push(c),
            }
        }
        push_hex(&mut out, chunk.invalid());
    }
    out.push('\'');
    out
}

/// Shell-quoted form of a dropped path, or `None` for an empty path.
///
/// On Unix the raw bytes are quoted, so a name that is not valid UTF-8 still
/// reaches the shell byte for byte (as `\xHH` escapes). Elsewhere the lossy
/// UTF-8 form is used.
pub fn quote_path(path: &Path) -> Option<String> {
    if path.as_os_str().is_empty() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(shell_quote_bytes(path.as_os_str().as_bytes()))
    }
    #[cfg(not(unix))]
    {
        Some(shell_quote_bytes(path.to_string_lossy().as_bytes()))
    }
}

/// The text typed for a dropped path: the quoted path and one space, so
/// several files dropped together end up as space-separated words.
pub fn drop_text(path: &Path) -> Option<String> {
    quote_path(path).map(|q| format!("{q} "))
}

/// Where a dropped path goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    /// The drop is discarded.
    Ignore,
    /// Type the path into pane `pane`. `enter_insert` is true when the tab
    /// must first leave Normal / Visual mode.
    Pane { pane: usize, enter_insert: bool },
}

/// Decide what a drop does.
///
/// - `blocked` (`AppState::tab_bar_mouse_blocked()`: a dialog, the config
///   panel or a rename / search / palette / screenshot prompt is open) → ignored;
/// - Insert → typed as is; Normal / Visual → the tab switches to Insert first,
///   because a drop is an explicit request to type and silently discarding it
///   would look like a bug; any other mode → ignored;
/// - the pane under the pointer receives it when the pointer position is
///   known and over a pane (`hovered`); otherwise, or while a pane is zoomed
///   (the zoomed pane covers the others), the active pane does.
pub fn drop_target(
    blocked: bool,
    mode: &InputMode,
    zoomed: bool,
    hovered: Option<usize>,
    active: usize,
) -> DropTarget {
    if blocked {
        return DropTarget::Ignore;
    }
    let enter_insert = match mode {
        InputMode::Insert => false,
        InputMode::Normal | InputMode::Visual { .. } => true,
        _ => return DropTarget::Ignore,
    };
    let pane = match hovered {
        Some(id) if !zoomed => id,
        _ => active,
    };
    DropTarget::Pane { pane, enter_insert }
}

impl App {
    /// Pointer position in physical pixels at the time of a drop, when the
    /// platform can tell. winit sends no `CursorMoved` while a drag is in
    /// progress, so the last recorded `mouse_pos` is stale and is not used.
    fn drop_pointer_pos(&self) -> Option<(f64, f64)> {
        #[cfg(target_os = "macos")]
        {
            self.window
                .as_deref()
                .and_then(crate::macos_pointer::pointer_in_window)
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    /// A file or folder was dropped on the window: type its quoted path into
    /// the pane chosen by `drop_target`. The multi-line paste confirmation
    /// does not apply: the quoted text never contains a raw newline.
    pub(crate) fn handle_dropped_file(&mut self, path: &Path) {
        let Some(text) = drop_text(path) else {
            return;
        };
        let hovered = self
            .drop_pointer_pos()
            .and_then(|(px, py)| self.pane_at_pixel(px, py));
        let focus_before = self.focused_pane();
        let target = drop_target(
            self.state.tab_bar_mouse_blocked(),
            self.state.mode(),
            self.tab().zoomed,
            hovered,
            focus_before.1,
        );
        let DropTarget::Pane { pane, enter_insert } = target else {
            return;
        };
        if !self.tab().panes.contains_key(&pane) {
            return;
        }
        if enter_insert {
            self.state.set_mode(InputMode::Insert);
        }
        if pane != focus_before.1 {
            self.tab_mut().active = pane;
            self.send_pane_focus_seq(focus_before.0, focus_before.1, false);
            self.send_pane_focus_seq(focus_before.0, pane, true);
        }
        if let Some(entry) = self.tab_mut().panes.get_mut(&pane) {
            // Back to the live view so the typed path is visible.
            entry.pane.scroll_offset = 0;
            let bracketed = entry.pane.grid_read().is_some_and(|g| g.bracketed_paste);
            let data = bracketed_paste_encode(&text, bracketed);
            if let Err(e) = entry.pty.write_input(&data) {
                log::warn!("dropped path not written to the pane: {e}");
            }
        }
        self.request_redraw();
    }
}

#[cfg(test)]
#[path = "drop_test.rs"]
mod tests;
