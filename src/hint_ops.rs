//! Keyboard hints on `AppState`: entering the mode, resolving the keys typed
//! in it and leaving it. Matching and labelling are in `input::hints`.

use std::time::{Duration, Instant};

use winit::keyboard::Key;

use crate::app_state::{AppEffect, AppState};
use crate::input::InputMode;
use crate::input::hints::{self, Hint, HintCommand, HintKey};

/// Shown in the status bar when there is nothing on screen to label.
pub(crate) const NO_HINTS_NOTICE: &str = "no hints on screen";

/// How long a status bar notice stays up.
pub(crate) const NOTICE_DURATION: Duration = Duration::from_secs(2);

impl AppState {
    /// Scan the rows the active pane shows and enter hints mode. Only from
    /// Insert, Normal and Visual; with nothing to label the mode is not
    /// entered and the status bar says so.
    pub(crate) fn do_open_hints(&mut self) -> Vec<AppEffect> {
        if !matches!(
            self.mode(),
            InputMode::Insert | InputMode::Normal | InputMode::Visual { .. }
        ) {
            return vec![];
        }
        let rows = self
            .active_entry()
            .and_then(|e| {
                e.pane
                    .grid_read()
                    .map(|g| hints::visible_rows(&g, e.pane.scroll_offset))
            })
            .unwrap_or_default();
        self.enter_hints(hints::find_hints(&rows), Instant::now())
    }

    /// Enter hints mode with `found`, or post the "nothing found" notice.
    pub(crate) fn enter_hints(&mut self, found: Vec<Hint>, now: Instant) -> Vec<AppEffect> {
        if self.tabs.is_empty() {
            return vec![];
        }
        if found.is_empty() {
            self.status_notice = Some((NO_HINTS_NOTICE.to_string(), now + NOTICE_DURATION));
            return vec![AppEffect::Redraw];
        }
        let return_normal = matches!(self.mode(), InputMode::Normal);
        self.set_mode(InputMode::Hints {
            hints: found,
            typed: String::new(),
            return_normal,
        });
        vec![AppEffect::Redraw]
    }

    /// Leave hints mode for the mode it was entered from (a selection is not
    /// restored: Visual returns to Insert). No-op in any other mode.
    pub(crate) fn cancel_hints(&mut self) -> bool {
        self.cancel_hints_in_tab(self.active_tab)
    }

    /// `cancel_hints` for the tab at `tab_idx`. Returns whether it was in hints mode.
    pub(crate) fn cancel_hints_in_tab(&mut self, tab_idx: usize) -> bool {
        let Some(tab) = self.tabs.get_mut(tab_idx) else {
            return false;
        };
        let InputMode::Hints { return_normal, .. } = &tab.mode else {
            return false;
        };
        tab.mode = if *return_normal {
            InputMode::Normal
        } else {
            InputMode::Insert
        };
        true
    }

    /// A key press in hints mode. `chord` is true with Ctrl, Alt or Cmd held.
    /// A completed label leaves the mode and opens or copies its match; a
    /// letter that starts a label narrows the labels shown; Backspace takes
    /// a letter back; a modifier on its own does nothing; anything else
    /// cancels.
    pub(crate) fn apply_hint_key(&mut self, key: &Key, chord: bool) -> Vec<AppEffect> {
        let InputMode::Hints {
            hints,
            typed,
            return_normal,
        } = self.mode()
        else {
            return vec![];
        };
        match hints::hint_key(hints, typed, key, chord) {
            HintKey::Ignore => vec![],
            HintKey::Cancel => {
                self.cancel_hints();
                vec![AppEffect::Redraw]
            }
            HintKey::Pending(typed) => {
                let mode = InputMode::Hints {
                    hints: hints.clone(),
                    typed,
                    return_normal: *return_normal,
                };
                self.set_mode(mode);
                vec![AppEffect::Redraw]
            }
            HintKey::Chosen { index, copy } => {
                let effect = match hints::hint_command(&hints[index], copy) {
                    HintCommand::Open(url) => AppEffect::OpenUrl(url),
                    HintCommand::Copy(text) => AppEffect::CopyText(text),
                };
                self.cancel_hints();
                vec![effect, AppEffect::Redraw]
            }
        }
    }

    /// The transient status bar message, if one is up at `now`.
    pub(crate) fn status_notice_at(&self, now: Instant) -> Option<&str> {
        self.status_notice
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(text, _)| text.as_str())
    }
}

#[cfg(test)]
#[path = "hint_ops_test.rs"]
mod tests;
