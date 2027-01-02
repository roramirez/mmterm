//! Plain-text save/restore of a grid's scrollback and screen, used by session
//! persistence.

use super::{Cell, Grid, cell_with_colors, marks};

impl Grid {
    /// Extract scrollback + live grid as plain text for session persistence.
    /// Each cell contributes its base character followed by its combining marks.
    /// Wide-char placeholder cells (wide_cont) are skipped so icons and other
    /// double-width glyphs don't leave a phantom space when restored.
    /// Soft-wrapped physical rows are joined into one logical line, so the text
    /// is independent of the width it was captured at and re-wraps to whatever
    /// size the window has when restored.
    /// Trailing whitespace per line and trailing empty lines are stripped.
    pub fn scrollback_as_text(&self) -> Vec<String> {
        fn push_row<'a>(
            lines: &mut Vec<String>,
            current: &mut String,
            cells: impl Iterator<Item = &'a Cell>,
            soft_wrapped: bool,
        ) {
            for cell in cells.filter(|c| !c.wide_cont) {
                cell.push_text(current);
            }
            if !soft_wrapped {
                lines.push(current.trim_end().to_string());
                current.clear();
            }
        }

        let mut lines = Vec::with_capacity(self.scrollback.len() + self.rows);
        let mut current = String::new();
        for (i, row) in self.scrollback.iter().enumerate() {
            let wrapped = self.scrollback_wrapped.get(i).copied().unwrap_or(false);
            push_row(&mut lines, &mut current, row.iter(), wrapped);
        }
        for r in 0..self.rows {
            let wrapped = self.row_wrapped.get(r).copied().unwrap_or(false);
            let cells = (0..self.cols).map(|c| self.cell(c, r));
            push_row(&mut lines, &mut current, cells, wrapped);
        }
        if !current.is_empty() {
            lines.push(current.trim_end().to_string());
        }
        while lines.last().map(|l: &String| l.is_empty()).unwrap_or(false) {
            lines.pop();
        }
        lines
    }

    /// Convert one saved plain-text logical line into physical rows of `cols`
    /// cells, as `(row, soft_wrapped)` pairs. Wide Unicode characters (display
    /// width 2) become wide+wide_cont cell pairs. Lines longer than `cols` wrap
    /// onto further rows flagged as soft-wrapped, so a later resize reflows them.
    /// Zero-width characters attach to the cell before them, as `write_char`
    /// does; one with nothing before it on the line is dropped.
    fn line_to_rows(&self, line: &str) -> Vec<(Vec<Cell>, bool)> {
        use unicode_width::UnicodeWidthChar;
        let mut cells: Vec<Cell> = Vec::with_capacity(line.len());
        for c in line.chars() {
            let width = c.width();
            if width == Some(0) {
                let base = match cells.len() {
                    0 => continue,
                    n if n >= 2 && cells[n - 1].wide_cont => n - 2,
                    n => n - 1,
                };
                cells[base].marks = marks::append(cells[base].marks, c);
            } else if width.unwrap_or(1) == 2 {
                // A wide pair cannot fit in a single-column grid; drop it.
                if self.cols < 2 {
                    continue;
                }
                let mut wide = cell_with_colors(c, self.default_fg, self.default_bg);
                wide.wide = true;
                cells.push(wide);
                let mut cont = cell_with_colors(' ', self.default_fg, self.default_bg);
                cont.wide_cont = true;
                cells.push(cont);
            } else {
                cells.push(cell_with_colors(c, self.default_fg, self.default_bg));
            }
        }
        let blank = cell_with_colors(' ', self.default_fg, self.default_bg);
        Self::split_logical_line(&cells, self.cols, &blank)
    }

    /// Populate the scrollback buffer from saved plain-text logical lines.
    /// Wide Unicode characters (display width 2) are stored as wide+wide_cont cell pairs.
    /// Existing scrollback is cleared. Rows beyond `scrollback_max` (oldest) are dropped.
    pub fn inject_scrollback_lines(&mut self, lines: &[String]) {
        let rows = lines.iter().flat_map(|l| self.line_to_rows(l)).collect();
        self.set_scrollback_rows(rows);
    }

    /// Replace the scrollback with `rows`, keeping the newest `scrollback_max`.
    fn set_scrollback_rows(&mut self, rows: Vec<(Vec<Cell>, bool)>) {
        self.scrollback.clear();
        self.scrollback_wrapped.clear();
        for (row, soft_wrap) in rows {
            self.push_scrollback(row, soft_wrap);
        }
    }

    /// Restore saved text after a session reload: the most recent lines fill the
    /// live screen so the incoming shell prompt continues right below them, and
    /// older lines go to scrollback. The cursor is parked on the row after the
    /// last restored line, leaving the bottom row free for that first prompt.
    ///
    /// Any content already written to the live grid (e.g. a prompt the freshly
    /// spawned shell printed before this runs) is overwritten — restore is
    /// expected to run immediately after spawn, before the shell emits output.
    pub fn restore_screen(&mut self, lines: &[String]) {
        // Reserve the bottom row for the incoming prompt.
        let avail = self.rows.saturating_sub(1).max(1);
        let mut rows: Vec<(Vec<Cell>, bool)> =
            lines.iter().flat_map(|l| self.line_to_rows(l)).collect();
        let live = rows.split_off(rows.len().saturating_sub(avail));
        self.set_scrollback_rows(rows);

        let blank = cell_with_colors(' ', self.default_fg, self.default_bg);
        self.cells.fill(blank);
        for wrapped in self.row_wrapped.iter_mut() {
            *wrapped = false;
        }
        let live_count = live.len();
        for (r, (row, soft_wrap)) in live.into_iter().enumerate() {
            let base = r * self.cols;
            for (c, cell) in row.into_iter().enumerate() {
                self.cells[base + c] = cell;
            }
            self.row_wrapped[r] = soft_wrap;
        }
        self.cursor_row = live_count.min(self.rows - 1);
        self.cursor_col = 0;
    }
}

#[cfg(test)]
#[path = "grid_persist_test.rs"]
mod tests;
