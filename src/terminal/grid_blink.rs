//! Blinking text (SGR 5 / 6): whether any of it is on screen.

use super::Grid;

#[cfg(test)]
#[path = "grid_blink_test.rs"]
mod tests;

impl Grid {
    /// True when at least one cell with the blink attribute holds a visible
    /// character in the viewport shown at `scroll_offset` (0 = live screen,
    /// `n` = scrolled `n` lines back into the scrollback).
    ///
    /// Blank cells do not count: hiding their glyph changes nothing, so they
    /// need no blink timer.
    pub fn has_visible_blink(&self, scroll_offset: usize) -> bool {
        let sb_len = self.scrollback.len();
        let first = sb_len.saturating_sub(scroll_offset);
        (first..first + self.rows).any(|abs_row| {
            if abs_row < sb_len {
                self.scrollback[abs_row]
                    .iter()
                    .take(self.cols)
                    .any(|c| c.blink && c.c != ' ')
            } else {
                let row = abs_row - sb_len;
                row < self.rows
                    && (0..self.cols).any(|col| {
                        let c = self.cell(col, row);
                        c.blink && c.c != ' '
                    })
            }
        })
    }
}
