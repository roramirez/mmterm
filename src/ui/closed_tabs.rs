//! Recently closed tabs, kept so the last one can be reopened.
//!
//! Only a description of each tab is remembered (position, name, layout,
//! working directories): its shells are gone. Session-only, never persisted.

use std::collections::VecDeque;

use crate::session::SavedTab;

/// How many closed tabs are remembered; closing one more forgets the oldest.
pub const MAX_CLOSED_TABS: usize = 10;

/// A closed tab: where it sat in the bar and what it looked like.
#[derive(Debug, Clone)]
pub struct ClosedTab {
    /// Index the tab had in the bar when it was closed.
    pub index: usize,
    pub tab: SavedTab,
}

/// Bounded stack of closed tabs, newest on top.
#[derive(Debug)]
pub struct ClosedTabs {
    entries: VecDeque<ClosedTab>,
    capacity: usize,
}

impl Default for ClosedTabs {
    fn default() -> Self {
        Self::with_capacity(MAX_CLOSED_TABS)
    }
}

impl ClosedTabs {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity,
        }
    }

    /// Remember a tab that was just closed, forgetting the oldest one when
    /// the stack is full.
    pub fn push(&mut self, closed: ClosedTab) {
        if self.capacity == 0 {
            return;
        }
        while self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(closed);
    }

    /// Take the most recently closed tab, if any.
    pub fn pop(&mut self) -> Option<ClosedTab> {
        self.entries.pop_back()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Where a reopened tab goes: its old position, or the end of the bar when
/// fewer tabs are open now than when it was closed.
pub fn reopen_index(saved_index: usize, tab_count: usize) -> usize {
    saved_index.min(tab_count)
}

/// The index a tab has after another tab is inserted at `inserted`: tabs at
/// or after the insertion point move one place to the right.
pub fn index_after_insert(index: usize, inserted: usize) -> usize {
    if index >= inserted { index + 1 } else { index }
}

#[cfg(test)]
#[path = "closed_tabs_test.rs"]
mod tests;
