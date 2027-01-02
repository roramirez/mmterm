//! Text of a rectangular (Visual BLOCK) selection.

use super::{Cell, Grid};

impl Grid {
    /// Text inside the rectangle whose opposite corners are `(sc, sr)` and
    /// `(ec, er)`, in viewport coordinates: one line per row, each holding
    /// only the columns of the rectangle, trailing spaces trimmed.
    ///
    /// A wide character is copied whole when either of its halves is inside
    /// the rectangle, so an edge never splits one. Rows that are not on
    /// screen (an anchor scrolled out of the viewport) are left out.
    pub fn block_text(
        &self,
        sc: usize,
        sr: usize,
        ec: usize,
        er: usize,
        scroll_offset: usize,
    ) -> String {
        let (c0, c1) = (sc.min(ec), sc.max(ec));
        let (r0, r1) = (sr.min(er), sr.max(er));
        let lines: Vec<String> = (r0..=r1)
            .map_while(|row| self.view_row(row, scroll_offset))
            .map(|cells| block_row_text(cells, c0, c1))
            .collect();
        lines.join("\n")
    }

    /// Cells of viewport row `row` when the pane is scrolled back by
    /// `scroll_offset` lines; `None` when the row is below the live grid.
    fn view_row(&self, row: usize, scroll_offset: usize) -> Option<&[Cell]> {
        let sb_len = self.scrollback.len();
        let abs_row = sb_len.saturating_sub(scroll_offset) + row;
        if abs_row < sb_len {
            return Some(self.scrollback[abs_row].as_slice());
        }
        let live = abs_row - sb_len;
        let start = live.checked_mul(self.cols)?;
        self.cells.get(start..start + self.cols)
    }
}

/// Columns `c0..=c1` of one row, widened so a wide character cut by either
/// edge is taken whole; placeholder halves add no character of their own.
fn block_row_text(cells: &[Cell], c0: usize, c1: usize) -> String {
    let start = if cells.get(c0).is_some_and(|c| c.wide_cont) {
        c0.saturating_sub(1)
    } else {
        c0
    };
    let line: String = cells
        .iter()
        .take(c1.saturating_add(1))
        .skip(start)
        .filter(|c| !c.wide_cont)
        .map(|c| c.c)
        .collect();
    line.trim_end_matches(' ').to_string()
}

#[cfg(test)]
#[path = "grid_select_test.rs"]
mod tests;
