#[derive(Debug, Clone, PartialEq)]
pub enum InputMode {
    Normal,
    Insert,
    /// Visual mode: cursor navigates freely; selection only active when `anchored` is true.
    Visual {
        start_col: usize,
        start_row: usize,
        cur_col: usize,
        cur_row: usize,
        /// False while navigating (no highlight); true after the user presses `v` to set the anchor.
        anchored: bool,
        /// True in Visual LINE: the selection spans whole rows.
        linewise: bool,
    },
    /// Inline tab-rename: buf holds the name being typed
    RenameTab {
        buf: String,
    },
    /// Scrollback search: query holds the pattern being typed.
    /// `history_pos` is `Some((idx, len))` while the user browses previous queries with ↑/↓.
    Search {
        query: String,
        history_pos: Option<(usize, usize)>,
    },
    /// Command palette: query filters actions; selected is index into filtered list
    CommandPalette {
        query: String,
        selected: usize,
    },
    /// Quit was triggered; waiting for save-session decision.
    QuitSave,
    /// Screenshot region selector: rectangle centered at (cx, cy).
    /// `half_w`/`half_h` are half the width and height of the selection.
    Screenshot {
        cx: u32,
        cy: u32,
        half_w: u32,
        half_h: u32,
    },
    /// User is typing a name for the screenshot before it is saved.
    ScreenshotName {
        cx: u32,
        cy: u32,
        half_w: u32,
        half_h: u32,
        name: String,
    },
}

impl InputMode {
    /// The Visual mode after its cursor moved `n` lines up or down through
    /// the text, of which the viewport scrolled `scrolled` (it stops at either
    /// end of the scrollback). The cursor keeps its viewport row for the lines
    /// that scrolled and walks towards the edge of a `grid_rows`-high viewport
    /// for the rest; the anchor follows the text. Every other field, and
    /// every other mode, is returned unchanged.
    pub fn visual_moved_lines(
        &self,
        up: bool,
        n: usize,
        scrolled: usize,
        grid_rows: usize,
    ) -> Self {
        let InputMode::Visual {
            start_col,
            start_row,
            cur_col,
            cur_row,
            anchored,
            linewise,
        } = *self
        else {
            return self.clone();
        };
        let rest = n.saturating_sub(scrolled);
        let (start_row, cur_row) = if up {
            (
                start_row.saturating_add(scrolled),
                cur_row.saturating_sub(rest),
            )
        } else {
            (
                start_row.saturating_sub(scrolled),
                cur_row
                    .saturating_add(rest)
                    .min(grid_rows.saturating_sub(1)),
            )
        };
        InputMode::Visual {
            start_col,
            start_row,
            cur_col,
            cur_row,
            anchored,
            linewise,
        }
    }
}

#[cfg(test)]
#[path = "mode_test.rs"]
mod tests;
