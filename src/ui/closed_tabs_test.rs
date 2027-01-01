use super::*;
use crate::session::SavedNode;

fn closed(index: usize, name: &str) -> ClosedTab {
    ClosedTab {
        index,
        tab: SavedTab {
            name: Some(name.into()),
            active_pane: 0,
            pane_cwds: vec![std::path::PathBuf::from("/tmp")],
            pane_commands: vec![],
            layout: SavedNode::Leaf { slot: 0 },
        },
    }
}

fn name_of(c: Option<ClosedTab>) -> Option<String> {
    c.and_then(|c| c.tab.name)
}

// ── stack ─────────────────────────────────────────────────────────────────────

#[test]
fn a_new_stack_is_empty_and_pops_nothing() {
    let mut s = ClosedTabs::default();
    assert!(s.is_empty());
    assert_eq!(s.len(), 0);
    assert!(s.pop().is_none());
}

#[test]
fn pop_returns_the_most_recently_closed_tab_first() {
    let mut s = ClosedTabs::default();
    s.push(closed(0, "a"));
    s.push(closed(3, "b"));
    assert_eq!(s.len(), 2);
    let top = s.pop().expect("newest");
    assert_eq!(top.index, 3);
    assert_eq!(top.tab.name.as_deref(), Some("b"));
    assert_eq!(name_of(s.pop()).as_deref(), Some("a"));
    assert!(s.pop().is_none());
    assert!(s.is_empty());
}

#[test]
fn the_default_stack_keeps_the_last_ten() {
    let mut s = ClosedTabs::default();
    for i in 0..MAX_CLOSED_TABS + 3 {
        s.push(closed(i, &format!("t{i}")));
    }
    assert_eq!(s.len(), MAX_CLOSED_TABS);
    assert_eq!(MAX_CLOSED_TABS, 10);
    // Newest first, and the three oldest are gone.
    for i in (3..MAX_CLOSED_TABS + 3).rev() {
        assert_eq!(name_of(s.pop()), Some(format!("t{i}")));
    }
    assert!(s.pop().is_none());
}

#[test]
fn a_full_stack_forgets_the_oldest_one() {
    let mut s = ClosedTabs::with_capacity(2);
    s.push(closed(0, "a"));
    s.push(closed(1, "b"));
    s.push(closed(2, "c"));
    assert_eq!(s.len(), 2);
    assert_eq!(name_of(s.pop()).as_deref(), Some("c"));
    assert_eq!(name_of(s.pop()).as_deref(), Some("b"));
    assert!(s.pop().is_none());
}

#[test]
fn a_stack_with_no_room_remembers_nothing() {
    let mut s = ClosedTabs::with_capacity(0);
    s.push(closed(0, "a"));
    assert!(s.is_empty());
    assert!(s.pop().is_none());
}

#[test]
fn popping_makes_room_again() {
    let mut s = ClosedTabs::with_capacity(1);
    s.push(closed(0, "a"));
    assert_eq!(name_of(s.pop()).as_deref(), Some("a"));
    s.push(closed(0, "b"));
    assert_eq!(name_of(s.pop()).as_deref(), Some("b"));
}

// ── position ──────────────────────────────────────────────────────────────────

#[test]
fn a_tab_reopens_at_its_old_position() {
    assert_eq!(reopen_index(0, 3), 0);
    assert_eq!(reopen_index(2, 3), 2);
}

#[test]
fn the_old_last_position_reopens_at_the_end() {
    // It was the 4th of 4; 3 are left, so index 3 appends.
    assert_eq!(reopen_index(3, 3), 3);
}

#[test]
fn a_position_past_the_end_is_clamped_to_the_end() {
    assert_eq!(reopen_index(7, 2), 2);
    assert_eq!(reopen_index(7, 0), 0);
}

#[test]
fn tabs_at_or_after_the_insertion_point_shift_right() {
    assert_eq!(index_after_insert(0, 0), 1);
    assert_eq!(index_after_insert(2, 1), 3);
    assert_eq!(index_after_insert(2, 2), 3);
}

#[test]
fn tabs_before_the_insertion_point_keep_their_index() {
    assert_eq!(index_after_insert(0, 1), 0);
    assert_eq!(index_after_insert(2, 3), 2);
}

/// Closing tabs and reopening them in reverse order rebuilds the same bar.
#[test]
fn closing_then_reopening_restores_the_original_order() {
    let mut bar = vec!["a", "b", "c", "d", "e"];
    let original = bar.clone();
    let mut stack = Vec::new();
    for idx in [1usize, 3, 0] {
        stack.push((idx, bar.remove(idx)));
    }
    while let Some((idx, name)) = stack.pop() {
        bar.insert(reopen_index(idx, bar.len()), name);
    }
    assert_eq!(bar, original);
}
