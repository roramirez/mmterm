//! What a Visual selection copies, for each selection shape.

use super::mode::VisualKind;
use crate::terminal::grid::Grid;

/// Text of the selection between the anchor `start` and the cursor `cur`
/// (`(col, row)`, viewport coordinates) for the given shape.
pub(crate) fn selection_text(
    grid: &Grid,
    kind: VisualKind,
    start: (usize, usize),
    cur: (usize, usize),
    scroll_offset: usize,
) -> String {
    let (start_col, start_row) = start;
    let (cur_col, cur_row) = cur;
    match kind {
        VisualKind::Char => {
            grid.selected_text(start_col, start_row, cur_col, cur_row, scroll_offset)
        }
        VisualKind::Line => {
            let last = grid.cols.saturating_sub(1);
            grid.selected_text(0, start_row, last, cur_row, scroll_offset)
        }
        VisualKind::Block => grid.block_text(start_col, start_row, cur_col, cur_row, scroll_offset),
    }
}

/// Shape of a selection started by dragging the mouse: a rectangle while Alt
/// (Option on macOS) is held, characterwise otherwise.
pub(crate) fn mouse_selection_kind(alt: bool) -> VisualKind {
    if alt {
        VisualKind::Block
    } else {
        VisualKind::Char
    }
}

#[cfg(test)]
#[path = "selection_test.rs"]
mod tests;
