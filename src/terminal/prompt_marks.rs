//! Rows where a shell prompt started (OSC 133 `A`), so the view can jump
//! from one prompt to the previous or the next.
//!
//! Rows are exposed in the absolute coordinate space scrollback search uses:
//! `0..sb_len` is the scrollback (oldest first) and `sb_len..sb_len + rows`
//! is the live grid. A line that scrolls from the live grid into the
//! scrollback keeps its absolute row, so nothing has to be updated on the
//! per-line scroll path. Only the eviction of the oldest scrollback lines
//! shifts every row down, and that is recorded in a single counter instead of
//! rewriting each mark.

use std::collections::VecDeque;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PromptMarks {
    /// `absolute row + evicted`, strictly ascending.
    rows: VecDeque<usize>,
    /// Lines removed from the front of the scrollback since the start.
    evicted: usize,
}

/// Direction of a prompt jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptDir {
    Prev,
    Next,
}

impl PromptMarks {
    /// Remember a prompt starting at `abs_row`. Marks at or below that row
    /// are stale (the shell is drawing a prompt above where an older one was,
    /// e.g. after the screen was cleared) and are dropped, which also keeps
    /// one mark per row at most.
    pub fn record(&mut self, abs_row: usize) {
        let stored = abs_row + self.evicted;
        while self.rows.back().is_some_and(|&last| last >= stored) {
            self.rows.pop_back();
        }
        self.rows.push_back(stored);
    }

    /// The `n` oldest scrollback lines are gone: marks on them are dropped
    /// and every other mark moves up by `n` rows.
    pub fn evict(&mut self, n: usize) {
        self.evicted += n;
        while self.rows.front().is_some_and(|&first| first < self.evicted) {
            self.rows.pop_front();
        }
    }

    /// Drop the marks at `abs_row` and below it. Returns whether any mark
    /// was dropped.
    pub fn truncate_from(&mut self, abs_row: usize) -> bool {
        let stored = abs_row + self.evicted;
        let keep = self.rows.partition_point(|&row| row < stored);
        let dropped = keep < self.rows.len();
        self.rows.truncate(keep);
        dropped
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Absolute rows of the marks, ascending.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().map(|&row| row - self.evicted)
    }

    /// The closest mark strictly above `abs_row`.
    pub fn prev_before(&self, abs_row: usize) -> Option<usize> {
        let stored = abs_row + self.evicted;
        let idx = self.rows.partition_point(|&row| row < stored);
        let row = *self.rows.get(idx.checked_sub(1)?)?;
        Some(row - self.evicted)
    }

    /// The closest mark strictly below `abs_row`.
    pub fn next_after(&self, abs_row: usize) -> Option<usize> {
        let stored = abs_row + self.evicted;
        let idx = self.rows.partition_point(|&row| row <= stored);
        self.rows.get(idx).map(|&row| row - self.evicted)
    }

    /// Take every mark out (as absolute rows) ahead of a reflow, returning
    /// them with the eviction count `finish_reflow` needs.
    pub fn begin_reflow(&mut self) -> (Vec<usize>, usize) {
        let rows = self.iter().collect();
        self.rows.clear();
        (rows, self.evicted)
    }

    /// Put the marks back after a reflow. `produced` are their new positions
    /// counted over every row the reflow produced, oldest first, before any
    /// eviction it caused; `evicted_before` is what `begin_reflow` returned.
    pub fn finish_reflow(&mut self, produced: impl Iterator<Item = usize>, evicted_before: usize) {
        self.rows.clear();
        for index in produced {
            let stored = index + evicted_before;
            if stored >= self.evicted && self.rows.back().is_none_or(|&last| last < stored) {
                self.rows.push_back(stored);
            }
        }
    }
}

/// Scroll offset that puts the previous / next prompt on the top row of the
/// viewport, or `None` when there is no prompt in that direction.
///
/// The reference point is the top row of the viewport, so repeated jumps walk
/// the prompts one by one. A prompt that is still in the live grid cannot be
/// brought to the top row; jumping to it returns to the live view (offset 0).
pub fn jump_scroll_offset(
    marks: &PromptMarks,
    sb_len: usize,
    scroll_offset: usize,
    dir: PromptDir,
) -> Option<usize> {
    let top = sb_len.saturating_sub(scroll_offset);
    let target = match dir {
        PromptDir::Prev => marks.prev_before(top)?,
        PromptDir::Next => marks.next_after(top)?,
    };
    let offset = sb_len.saturating_sub(target);
    (offset != scroll_offset).then_some(offset)
}

/// First physical row of each logical line, given the soft-wrap flag of
/// every physical row (`true` = the row continues on the next one).
pub fn logical_line_starts(wrapped: impl Iterator<Item = bool>) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut at_start = true;
    for (row, soft_wrapped) in wrapped.enumerate() {
        if at_start {
            starts.push(row);
        }
        at_start = !soft_wrapped;
    }
    starts
}

/// Where each old row ends up after the grid is re-wrapped to a new width.
///
/// Built while the reflow runs: the scrollback first, then the live grid.
/// New positions count every row the reflow produces, oldest first.
#[derive(Debug)]
pub struct ReflowMap {
    old_cols: usize,
    new_cols: usize,
    /// Old rows below this index keep their index (nothing was re-wrapped).
    identity_below: usize,
    /// Per logical line: its first old row, its first new row and how many
    /// new rows it takes.
    old_starts: Vec<usize>,
    new_starts: Vec<usize>,
    new_lens: Vec<usize>,
    /// Old rows at or past this index no longer exist.
    old_end: usize,
    produced: usize,
}

impl ReflowMap {
    pub fn new(old_cols: usize, new_cols: usize) -> Self {
        Self {
            old_cols,
            new_cols: new_cols.max(1),
            identity_below: 0,
            old_starts: Vec::new(),
            new_starts: Vec::new(),
            new_lens: Vec::new(),
            old_end: 0,
            produced: 0,
        }
    }

    /// The first `rows` old rows were left as they are.
    pub fn keep_prefix(&mut self, rows: usize) {
        self.identity_below = rows;
        self.produced = rows;
        self.old_end = self.old_end.max(rows);
    }

    /// A logical line that started at `old_start` and now takes `new_len`
    /// rows, placed right after everything produced so far.
    pub fn push_line(&mut self, old_start: usize, new_len: usize) {
        self.old_starts.push(old_start);
        self.new_starts.push(self.produced);
        self.new_lens.push(new_len);
        self.produced += new_len;
    }

    /// Old rows at or past `end` were dropped by the resize.
    pub fn set_old_end(&mut self, end: usize) {
        self.old_end = end;
    }

    /// New position of `old_row`, or `None` when the row is gone. A row in
    /// the middle of a wrapped line follows the text it started with.
    pub fn map(&self, old_row: usize) -> Option<usize> {
        if old_row < self.identity_below {
            return Some(old_row);
        }
        if old_row >= self.old_end {
            return None;
        }
        let line = self
            .old_starts
            .partition_point(|&start| start <= old_row)
            .checked_sub(1)?;
        let depth = old_row - self.old_starts[line];
        let chunk =
            (depth * self.old_cols / self.new_cols).min(self.new_lens[line].saturating_sub(1));
        Some(self.new_starts[line] + chunk)
    }
}

#[cfg(test)]
#[path = "prompt_marks_test.rs"]
mod tests;
