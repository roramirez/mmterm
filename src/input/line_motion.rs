//! Motions that stay on the cursor's line: first non-blank (`^`) and the
//! character searches (`f` / `t` / `F` / `T`). Pure functions over the grid;
//! `row` and `col` are viewport coordinates, as in `motion`.

use unicode_width::UnicodeWidthChar;

use crate::terminal::grid::Grid;

/// Which way a character search runs and where it lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindKind {
    /// `f` — onto the next occurrence to the right.
    Forward,
    /// `t` — just before the next occurrence to the right.
    ForwardTill,
    /// `F` — onto the previous occurrence to the left.
    Backward,
    /// `T` — just after the previous occurrence to the left.
    BackwardTill,
}

impl FindKind {
    /// The same search in the opposite direction (`,`).
    pub fn reversed(self) -> Self {
        match self {
            FindKind::Forward => FindKind::Backward,
            FindKind::ForwardTill => FindKind::BackwardTill,
            FindKind::Backward => FindKind::Forward,
            FindKind::BackwardTill => FindKind::ForwardTill,
        }
    }

    fn forward(self) -> bool {
        matches!(self, FindKind::Forward | FindKind::ForwardTill)
    }

    fn till(self) -> bool {
        matches!(self, FindKind::ForwardTill | FindKind::BackwardTill)
    }
}

fn char_at(grid: &Grid, scroll_offset: usize, row: usize, col: usize) -> char {
    grid.cell_char_at(row, col, scroll_offset).unwrap_or(' ')
}

fn is_wide(c: char) -> bool {
    UnicodeWidthChar::width(c) == Some(2)
}

/// True when `col` is the right half of a two-column character. That cell
/// holds a blank, so it is recognised by the wide character to its left.
fn is_wide_tail(grid: &Grid, scroll_offset: usize, row: usize, col: usize) -> bool {
    col > 0
        && char_at(grid, scroll_offset, row, col) == ' '
        && is_wide(char_at(grid, scroll_offset, row, col - 1))
}

/// Column of the first non-blank character on the row (`^`); column 0 when
/// the row is empty.
pub fn first_non_blank(
    grid: &Grid,
    scroll_offset: usize,
    _col: usize,
    row: usize,
) -> (usize, usize) {
    let col = (0..grid.cols)
        .find(|&c| char_at(grid, scroll_offset, row, c) != ' ')
        .unwrap_or(0);
    (col, row)
}

/// Where the cursor lands for a match at column `hit`.
fn landing(grid: &Grid, scroll_offset: usize, row: usize, hit: usize, kind: FindKind) -> usize {
    match kind {
        FindKind::Forward | FindKind::Backward => hit,
        FindKind::ForwardTill => {
            let before = hit.saturating_sub(1);
            if is_wide_tail(grid, scroll_offset, row, before) {
                before - 1
            } else {
                before
            }
        }
        FindKind::BackwardTill => {
            let width = if is_wide(char_at(grid, scroll_offset, row, hit)) {
                2
            } else {
                1
            };
            (hit + width).min(grid.cols.saturating_sub(1))
        }
    }
}

/// Search the cursor's row for the `count`-th occurrence of `ch` (`f`, `t`,
/// `F`, `T`) and return the column to move to, or `None` when the row does
/// not hold that many occurrences in that direction.
///
/// The search never leaves the row and never matches the cursor's own cell.
/// The right half of a two-column character is not a cell of its own: it is
/// never matched and never landed on. `repeat` is set for `;` and `,`: a
/// "till" search then skips an occurrence the cursor is already resting
/// against, so repeating it advances instead of staying put.
#[allow(clippy::too_many_arguments)]
pub fn find_char(
    grid: &Grid,
    scroll_offset: usize,
    col: usize,
    row: usize,
    kind: FindKind,
    ch: char,
    count: usize,
    repeat: bool,
) -> Option<usize> {
    let is_hit = |c: &usize| {
        char_at(grid, scroll_offset, row, *c) == ch && !is_wide_tail(grid, scroll_offset, row, *c)
    };
    let keep =
        |c: &usize| !(repeat && kind.till() && landing(grid, scroll_offset, row, *c, kind) == col);
    let nth = count.max(1) - 1;
    let hit = if kind.forward() {
        (col.saturating_add(1)..grid.cols)
            .filter(is_hit)
            .filter(keep)
            .nth(nth)
    } else {
        (0..col.min(grid.cols))
            .rev()
            .filter(is_hit)
            .filter(keep)
            .nth(nth)
    }?;
    Some(landing(grid, scroll_offset, row, hit, kind))
}

#[cfg(test)]
#[path = "line_motion_test.rs"]
mod tests;
