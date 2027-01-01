use super::*;

fn marks(rows: &[usize]) -> PromptMarks {
    let mut m = PromptMarks::default();
    for &row in rows {
        m.record(row);
    }
    m
}

fn rows(m: &PromptMarks) -> Vec<usize> {
    m.iter().collect()
}

// ── record ───────────────────────────────────────────────────────────────────

#[test]
fn record_keeps_rows_ascending() {
    assert_eq!(rows(&marks(&[2, 5, 9])), vec![2, 5, 9]);
}

#[test]
fn record_same_row_twice_keeps_one_mark() {
    let m = marks(&[4, 4]);
    assert_eq!(rows(&m), vec![4]);
    assert_eq!(m.len(), 1);
}

#[test]
fn record_above_older_marks_drops_the_stale_ones() {
    // A prompt drawn at row 3 after marks at 5 and 9: those are gone.
    assert_eq!(rows(&marks(&[1, 5, 9, 3])), vec![1, 3]);
}

#[test]
fn new_marks_is_empty() {
    let m = PromptMarks::default();
    assert!(m.is_empty());
    assert_eq!(m.len(), 0);
    assert_eq!(rows(&m), Vec::<usize>::new());
}

// ── evict ────────────────────────────────────────────────────────────────────

#[test]
fn evict_shifts_marks_up() {
    let mut m = marks(&[2, 5, 9]);
    m.evict(1);
    assert_eq!(rows(&m), vec![1, 4, 8]);
}

#[test]
fn evict_drops_marks_that_fall_off() {
    let mut m = marks(&[0, 2, 5]);
    m.evict(1);
    assert_eq!(rows(&m), vec![1, 4]);
    m.evict(2);
    assert_eq!(rows(&m), vec![2]);
    m.evict(10);
    assert!(m.is_empty());
}

#[test]
fn evict_zero_changes_nothing() {
    let mut m = marks(&[0, 3]);
    m.evict(0);
    assert_eq!(rows(&m), vec![0, 3]);
}

#[test]
fn record_after_evict_uses_current_rows() {
    let mut m = marks(&[5]);
    m.evict(3);
    m.record(7);
    assert_eq!(rows(&m), vec![2, 7]);
    m.evict(2);
    assert_eq!(rows(&m), vec![0, 5]);
}

#[test]
fn evict_on_empty_then_record() {
    let mut m = PromptMarks::default();
    m.evict(100);
    m.record(0);
    assert_eq!(rows(&m), vec![0]);
}

// ── truncate_from / clear ────────────────────────────────────────────────────

#[test]
fn truncate_from_drops_marks_at_and_below() {
    let mut m = marks(&[1, 4, 6, 9]);
    assert!(m.truncate_from(4));
    assert_eq!(rows(&m), vec![1]);
}

#[test]
fn truncate_from_reports_when_nothing_dropped() {
    let mut m = marks(&[1, 4]);
    assert!(!m.truncate_from(5));
    assert_eq!(rows(&m), vec![1, 4]);
}

#[test]
fn truncate_from_after_evict() {
    let mut m = marks(&[10, 20, 30]);
    m.evict(5); // 5, 15, 25
    assert!(m.truncate_from(15));
    assert_eq!(rows(&m), vec![5]);
}

#[test]
fn clear_removes_everything() {
    let mut m = marks(&[1, 2, 3]);
    m.clear();
    assert!(m.is_empty());
}

// ── prev_before / next_after ─────────────────────────────────────────────────

#[test]
fn prev_before_is_strict() {
    let m = marks(&[2, 5, 9]);
    assert_eq!(m.prev_before(9), Some(5));
    assert_eq!(m.prev_before(6), Some(5));
    assert_eq!(m.prev_before(5), Some(2));
    assert_eq!(m.prev_before(100), Some(9));
}

#[test]
fn prev_before_first_mark_is_none() {
    let m = marks(&[2, 5]);
    assert_eq!(m.prev_before(2), None);
    assert_eq!(m.prev_before(0), None);
}

#[test]
fn next_after_is_strict() {
    let m = marks(&[2, 5, 9]);
    assert_eq!(m.next_after(0), Some(2));
    assert_eq!(m.next_after(2), Some(5));
    assert_eq!(m.next_after(4), Some(5));
    assert_eq!(m.next_after(5), Some(9));
}

#[test]
fn next_after_last_mark_is_none() {
    let m = marks(&[2, 5]);
    assert_eq!(m.next_after(5), None);
    assert_eq!(m.next_after(50), None);
}

#[test]
fn prev_and_next_on_empty_marks() {
    let m = PromptMarks::default();
    assert_eq!(m.prev_before(10), None);
    assert_eq!(m.next_after(0), None);
}

#[test]
fn prev_and_next_after_evict() {
    let mut m = marks(&[10, 20, 30]);
    m.evict(10); // 0, 10, 20
    assert_eq!(m.prev_before(10), Some(0));
    assert_eq!(m.next_after(10), Some(20));
    assert_eq!(m.prev_before(0), None);
}

// ── jump_scroll_offset ───────────────────────────────────────────────────────

#[test]
fn jump_prev_from_live_view_goes_to_last_prompt_in_scrollback() {
    // 100 scrollback lines; prompts at 10, 40, 90 and 105 (live grid).
    let m = marks(&[10, 40, 90, 105]);
    assert_eq!(jump_scroll_offset(&m, 100, 0, PromptDir::Prev), Some(10));
}

#[test]
fn jump_prev_walks_prompts_one_by_one() {
    let m = marks(&[10, 40, 90, 105]);
    let mut offset = 0;
    let mut seen = Vec::new();
    while let Some(next) = jump_scroll_offset(&m, 100, offset, PromptDir::Prev) {
        offset = next;
        seen.push(100 - offset); // row on top of the viewport
    }
    assert_eq!(seen, vec![90, 40, 10]);
}

#[test]
fn jump_next_walks_back_down_and_ends_at_live_view() {
    let m = marks(&[10, 40, 90, 105]);
    let mut offset = 90; // prompt 10 on top
    let mut seen = Vec::new();
    while let Some(next) = jump_scroll_offset(&m, 100, offset, PromptDir::Next) {
        offset = next;
        seen.push(offset);
    }
    // 40 → offset 60, 90 → offset 10, 105 (live) → offset 0.
    assert_eq!(seen, vec![60, 10, 0]);
}

#[test]
fn jump_prev_at_first_prompt_does_nothing() {
    let m = marks(&[10, 40]);
    assert_eq!(jump_scroll_offset(&m, 100, 90, PromptDir::Prev), None);
}

#[test]
fn jump_next_at_live_view_does_nothing() {
    let m = marks(&[10, 40, 105]);
    assert_eq!(jump_scroll_offset(&m, 100, 0, PromptDir::Next), None);
}

#[test]
fn jump_next_without_later_prompt_does_nothing() {
    let m = marks(&[10, 40]);
    assert_eq!(jump_scroll_offset(&m, 100, 60, PromptDir::Next), None);
}

#[test]
fn jump_without_marks_does_nothing() {
    let m = PromptMarks::default();
    assert_eq!(jump_scroll_offset(&m, 100, 0, PromptDir::Prev), None);
    assert_eq!(jump_scroll_offset(&m, 100, 50, PromptDir::Next), None);
}

#[test]
fn jump_with_empty_scrollback_does_nothing() {
    let m = marks(&[0, 3, 7]);
    assert_eq!(jump_scroll_offset(&m, 0, 0, PromptDir::Prev), None);
    assert_eq!(jump_scroll_offset(&m, 0, 0, PromptDir::Next), None);
}

#[test]
fn jump_prev_from_between_prompts_goes_to_the_one_above() {
    let m = marks(&[10, 40, 90]);
    // Top of the viewport is row 50.
    assert_eq!(jump_scroll_offset(&m, 100, 50, PromptDir::Prev), Some(60));
    assert_eq!(jump_scroll_offset(&m, 100, 50, PromptDir::Next), Some(10));
}

#[test]
fn jump_prev_to_row_zero_scrolls_to_the_very_top() {
    let m = marks(&[0, 40]);
    assert_eq!(jump_scroll_offset(&m, 100, 60, PromptDir::Prev), Some(100));
}

#[test]
fn jump_tolerates_scroll_offset_larger_than_scrollback() {
    let m = marks(&[0, 40]);
    assert_eq!(jump_scroll_offset(&m, 100, 500, PromptDir::Prev), None);
    assert_eq!(jump_scroll_offset(&m, 100, 500, PromptDir::Next), Some(60));
}

// ── logical_line_starts ──────────────────────────────────────────────────────

#[test]
fn logical_line_starts_without_wrapping() {
    assert_eq!(
        logical_line_starts([false, false, false].into_iter()),
        vec![0, 1, 2]
    );
}

#[test]
fn logical_line_starts_with_wrapped_rows() {
    // Rows 1 and 2 continue on the next row: one line covers rows 1..=3.
    assert_eq!(
        logical_line_starts([false, true, true, false, false].into_iter()),
        vec![0, 1, 4]
    );
}

#[test]
fn logical_line_starts_trailing_wrap_and_empty() {
    assert_eq!(logical_line_starts([true, true].into_iter()), vec![0]);
    assert_eq!(logical_line_starts(std::iter::empty()), Vec::<usize>::new());
}

// ── ReflowMap ────────────────────────────────────────────────────────────────

#[test]
fn reflow_map_narrower_pushes_later_lines_down() {
    // 3 lines at 80 cols; re-wrapped to 40 the first takes 2 rows.
    let mut map = ReflowMap::new(80, 40);
    map.push_line(0, 2);
    map.push_line(1, 1);
    map.push_line(2, 1);
    map.set_old_end(3);
    assert_eq!(map.map(0), Some(0));
    assert_eq!(map.map(1), Some(2));
    assert_eq!(map.map(2), Some(3));
    assert_eq!(map.map(3), None);
}

#[test]
fn reflow_map_wider_joins_wrapped_rows() {
    // One line wrapped over rows 0..=1 at 40 cols, then a line at row 2.
    let mut map = ReflowMap::new(40, 80);
    map.push_line(0, 1);
    map.push_line(2, 1);
    map.set_old_end(3);
    assert_eq!(map.map(0), Some(0));
    assert_eq!(map.map(1), Some(0)); // clamped to the line's only row
    assert_eq!(map.map(2), Some(1));
}

#[test]
fn reflow_map_row_inside_wrapped_line_follows_its_text() {
    // A line of 4 rows at 20 cols becomes 2 rows at 40 cols.
    let mut map = ReflowMap::new(20, 40);
    map.push_line(0, 2);
    map.set_old_end(4);
    assert_eq!(map.map(0), Some(0));
    assert_eq!(map.map(1), Some(0));
    assert_eq!(map.map(2), Some(1));
    assert_eq!(map.map(3), Some(1));
}

#[test]
fn reflow_map_keep_prefix_is_identity_and_offsets_the_rest() {
    let mut map = ReflowMap::new(80, 80);
    map.keep_prefix(10);
    map.push_line(10, 1);
    map.push_line(11, 1);
    map.set_old_end(12);
    assert_eq!(map.map(3), Some(3));
    assert_eq!(map.map(10), Some(10));
    assert_eq!(map.map(11), Some(11));
    assert_eq!(map.map(12), None);
}

#[test]
fn reflow_map_empty_maps_nothing() {
    let map = ReflowMap::new(80, 40);
    assert_eq!(map.map(0), None);
}

#[test]
fn reflow_map_zero_new_cols_does_not_divide_by_zero() {
    let mut map = ReflowMap::new(80, 0);
    map.push_line(0, 1);
    map.set_old_end(2);
    assert_eq!(map.map(1), Some(0));
}

// ── begin_reflow / finish_reflow ─────────────────────────────────────────────

#[test]
fn reflow_round_trip_without_changes() {
    let mut m = marks(&[2, 5, 9]);
    let (old, evicted) = m.begin_reflow();
    assert_eq!(old, vec![2, 5, 9]);
    assert!(m.is_empty());
    m.finish_reflow(old.into_iter(), evicted);
    assert_eq!(rows(&m), vec![2, 5, 9]);
}

#[test]
fn reflow_accounts_for_lines_evicted_meanwhile() {
    let mut m = marks(&[2, 5, 9]);
    let (_, evicted) = m.begin_reflow();
    // The reflow produced more rows than the scrollback holds: 4 were evicted.
    m.evict(4);
    m.finish_reflow([3, 6, 12].into_iter(), evicted);
    assert_eq!(rows(&m), vec![2, 8]);
}

#[test]
fn reflow_after_earlier_evictions() {
    let mut m = marks(&[20, 30]);
    m.evict(10); // 10, 20
    let (old, evicted) = m.begin_reflow();
    assert_eq!(old, vec![10, 20]);
    m.finish_reflow([15, 31].into_iter(), evicted);
    assert_eq!(rows(&m), vec![15, 31]);
    assert_eq!(m.prev_before(31), Some(15));
}

#[test]
fn reflow_merges_marks_that_land_on_the_same_row() {
    let mut m = marks(&[2, 3]);
    let (_, evicted) = m.begin_reflow();
    m.finish_reflow([1, 1].into_iter(), evicted);
    assert_eq!(rows(&m), vec![1]);
}
