use super::InputMode;

fn visual(start_row: usize, cur_row: usize, anchored: bool, linewise: bool) -> InputMode {
    InputMode::Visual {
        start_col: 3,
        start_row,
        cur_col: 7,
        cur_row,
        anchored,
        linewise,
    }
}

#[test]
fn scrolling_up_keeps_the_cursor_row_and_moves_the_anchor_with_the_text() {
    let moved = visual(4, 10, true, false).visual_moved_lines(true, 12, 12, 24);
    assert_eq!(moved, visual(16, 10, true, false));
}

#[test]
fn scrolling_down_keeps_the_cursor_row_and_moves_the_anchor_with_the_text() {
    let moved = visual(20, 10, true, false).visual_moved_lines(false, 12, 12, 24);
    assert_eq!(moved, visual(8, 10, true, false));
}

#[test]
fn up_at_the_top_of_the_scrollback_walks_the_cursor_instead() {
    // Only 5 of the 12 lines could scroll: the cursor climbs the other 7.
    let moved = visual(4, 10, true, false).visual_moved_lines(true, 12, 5, 24);
    assert_eq!(moved, visual(9, 3, true, false));
}

#[test]
fn up_with_nothing_to_scroll_stops_at_the_first_row() {
    let moved = visual(4, 3, false, false).visual_moved_lines(true, 12, 0, 24);
    assert_eq!(moved, visual(4, 0, false, false));
}

#[test]
fn down_at_the_live_screen_walks_the_cursor_and_stops_at_the_last_row() {
    let moved = visual(4, 10, true, false).visual_moved_lines(false, 12, 2, 24);
    assert_eq!(moved, visual(2, 20, true, false));
    let moved = visual(4, 20, true, false).visual_moved_lines(false, 12, 0, 24);
    assert_eq!(moved, visual(4, 23, true, false));
}

#[test]
fn an_anchor_above_the_viewport_stops_at_row_zero_when_scrolling_down() {
    let moved = visual(2, 10, true, false).visual_moved_lines(false, 12, 12, 24);
    assert_eq!(moved, visual(0, 10, true, false));
}

#[test]
fn linewise_and_anchored_are_carried_through() {
    for (anchored, linewise) in [(false, false), (true, false), (true, true)] {
        for up in [true, false] {
            let moved = visual(5, 5, anchored, linewise).visual_moved_lines(up, 3, 3, 24);
            assert!(matches!(
                moved,
                InputMode::Visual { start_col: 3, cur_col: 7, anchored: a, linewise: l, .. }
                    if a == anchored && l == linewise
            ));
        }
    }
}

#[test]
fn a_huge_distance_does_not_overflow() {
    let moved = visual(5, 5, true, false).visual_moved_lines(true, usize::MAX, 40, 24);
    assert_eq!(moved, visual(45, 0, true, false));
    let moved = visual(5, 5, true, false).visual_moved_lines(false, usize::MAX, 2, 24);
    assert_eq!(moved, visual(3, 23, true, false));
}

#[test]
fn a_zero_row_viewport_keeps_the_cursor_at_row_zero() {
    let moved = visual(0, 0, false, false).visual_moved_lines(false, 4, 0, 0);
    assert_eq!(moved, visual(0, 0, false, false));
}

#[test]
fn other_modes_are_returned_unchanged() {
    assert_eq!(
        InputMode::Normal.visual_moved_lines(true, 5, 5, 24),
        InputMode::Normal
    );
    assert_eq!(
        InputMode::Insert.visual_moved_lines(false, 5, 0, 24),
        InputMode::Insert
    );
}
