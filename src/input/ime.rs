//! Input-method (IME) composition: pure decisions, no window and no PTY.
//!
//! winit reports a composition as `WindowEvent::Ime`: `Preedit` while the text
//! is being composed and `Commit` with the final text. On macOS, once IME is
//! allowed on the window, winit runs every key-down through the system input
//! context; a key the input method consumed (a dead key, a letter that extends
//! a composition, the Enter that confirms it) is reported only as an `Ime`
//! event and a key it did not consume only as `KeyboardInput`, so one key
//! press never yields both.

use unicode_width::UnicodeWidthStr;
use winit::event::Ime;

use super::InputMode;

/// The in-progress composition. Session-only, never persisted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// Byte range of the input method's cursor inside `text`, when it has one.
    pub cursor: Option<(usize, usize)>,
}

/// What is open on top of the input mode when an IME event arrives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImeContext {
    /// Passthrough mode: every key goes straight to the PTY.
    pub passthrough: bool,
    /// A confirmation dialog or the config panel owns the keyboard.
    pub dialog_open: bool,
    /// `Ctrl+W` was pressed and the next key picks a pane command.
    pub ctrl_w_pending: bool,
}

/// Where committed text goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitTarget {
    Pty,
    RenameTab,
    Search,
    CommandPalette,
    ScreenshotName,
    Ignore,
}

/// Decide where a commit goes, mirroring the order in which key presses are
/// dispatched: passthrough, dialogs, text prompts, the `Ctrl+W` prefix and
/// finally the input mode. Only Insert mode types into the shell.
pub fn commit_target(mode: &InputMode, ctx: &ImeContext) -> CommitTarget {
    if ctx.passthrough {
        return CommitTarget::Pty;
    }
    if ctx.dialog_open {
        return CommitTarget::Ignore;
    }
    match mode {
        InputMode::RenameTab { .. } => CommitTarget::RenameTab,
        InputMode::Search { .. } => CommitTarget::Search,
        InputMode::CommandPalette { .. } => CommitTarget::CommandPalette,
        InputMode::ScreenshotName { .. } => CommitTarget::ScreenshotName,
        InputMode::Insert if !ctx.ctrl_w_pending => CommitTarget::Pty,
        _ => CommitTarget::Ignore,
    }
}

/// Whether the window should let the input method compose right now. It is
/// allowed only where text is typed, so single-key commands (Normal and
/// Visual mode, the key after `Ctrl+W`, dialog answers) reach mmterm as plain
/// key presses even while a composing input source is selected.
pub fn ime_allowed(enabled: bool, mode: &InputMode, ctx: &ImeContext) -> bool {
    enabled && commit_target(mode, ctx) != CommitTarget::Ignore
}

/// The composition after `event`. An empty preedit, a commit and `Disabled`
/// all end it; `Enabled` leaves it as it was.
pub fn preedit_after(current: Option<Preedit>, event: &Ime) -> Option<Preedit> {
    match event {
        Ime::Enabled => current,
        Ime::Preedit(text, _) if text.is_empty() => None,
        Ime::Preedit(text, cursor) => Some(Preedit {
            text: text.clone(),
            cursor: *cursor,
        }),
        Ime::Commit(_) | Ime::Disabled => None,
    }
}

/// What to do with a key press given the composition state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositionKey {
    /// No composition: handle the key normally.
    Deliver,
    /// The key belongs to the input method: drop it.
    Swallow,
    /// Escape: drop it and also forget the composition, so a composition the
    /// input method abandoned without telling us can never lock the keyboard.
    SwallowAndClear,
}

/// A key press that arrives while a composition is in progress belongs to the
/// input method and must not also reach the PTY or a key binding.
pub fn composition_key(preedit: Option<&Preedit>, is_escape: bool) -> CompositionKey {
    match (preedit, is_escape) {
        (None, _) => CompositionKey::Deliver,
        (Some(_), true) => CompositionKey::SwallowAndClear,
        (Some(_), false) => CompositionKey::Swallow,
    }
}

/// Committed text with control characters removed, for the text prompts.
pub fn prompt_text(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// Width of `text` in terminal cells (wide characters take two).
pub fn text_cols(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Cells before the input method's cursor inside the preedit text, or `None`
/// when it reports no cursor or an offset that is not a character boundary.
pub fn cursor_cols(preedit: &Preedit) -> Option<usize> {
    let (start, _) = preedit.cursor?;
    preedit.text.get(..start).map(text_cols)
}

/// The cell the composition is anchored to: the terminal cursor while typing
/// into the shell at the live view, otherwise the bottom-left cell of the pane
/// (the cursor row is not meaningful when scrolled back or in a prompt).
pub fn preedit_anchor(
    at_terminal_cursor: bool,
    cursor: (usize, usize),
    cols: usize,
    rows: usize,
) -> (usize, usize) {
    if at_terminal_cursor && cols > 0 && rows > 0 {
        (cursor.0.min(cols - 1), cursor.1.min(rows - 1))
    } else {
        (0, rows.saturating_sub(1))
    }
}

/// Pixel rectangle `[x, y, w, h]` covering `width_cols` cells starting at
/// `anchor`, kept inside the pane: text that would run past the right edge is
/// shifted left and, if still too long, cut to the pane width. This is both
/// where the preedit is drawn and the area reported to the input method for
/// placing its candidate window. `None` when nothing of it fits.
pub fn cell_area(
    pane_rect: [u32; 4],
    padding: u32,
    cell_width: u32,
    cell_height: u32,
    anchor: (usize, usize),
    width_cols: usize,
) -> Option<[u32; 4]> {
    let [rx, ry, rw, rh] = pane_rect;
    let left = rx.saturating_add(padding);
    let right = rx.saturating_add(rw.saturating_sub(padding));
    let bottom = ry.saturating_add(rh.saturating_sub(padding));
    let col = u32::try_from(anchor.0).ok()?;
    let row = u32::try_from(anchor.1).ok()?;
    let cols = u32::try_from(width_cols.max(1)).ok()?;

    let y = ry
        .saturating_add(padding)
        .saturating_add(row.saturating_mul(cell_height));
    if cell_width == 0 || cell_height == 0 || y.saturating_add(cell_height) > bottom {
        return None;
    }
    let avail = right.saturating_sub(left);
    let w = cols.saturating_mul(cell_width).min(avail);
    if w == 0 {
        return None;
    }
    let x = left
        .saturating_add(col.saturating_mul(cell_width))
        .min(right - w);
    Some([x, y, w, cell_height])
}

#[cfg(test)]
#[path = "ime_test.rs"]
mod tests;
