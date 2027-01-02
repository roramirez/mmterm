use super::*;
use crate::terminal::grid::{Color, Grid, GridColors};

fn grid(cols: usize, rows: usize) -> Grid {
    Grid::with_colors(
        cols,
        rows,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::WHITE,
            selection: Color::WHITE,
            palette: [Color::BLACK; 16],
        },
        100,
    )
}

/// A 5-row grid whose first row holds `text`.
fn line(text: &str) -> Grid {
    let mut g = grid(text.chars().count().max(10) + 4, 5);
    for c in text.chars() {
        g.write_char(c);
    }
    g
}

fn find(g: &Grid, col: usize, kind: FindKind, ch: char) -> Option<usize> {
    find_char(g, 0, col, 0, kind, ch, 1, false)
}

// ── first_non_blank ──────────────────────────────────────────────────────────

#[test]
fn first_non_blank_skips_leading_spaces() {
    let g = line("   let x = 1;");
    assert_eq!(first_non_blank(&g, 0, 9, 0), (3, 0));
}

#[test]
fn first_non_blank_on_a_line_starting_at_column_zero() {
    let g = line("let x");
    assert_eq!(first_non_blank(&g, 0, 4, 0), (0, 0));
}

#[test]
fn first_non_blank_on_an_empty_line_is_column_zero() {
    let g = line("text");
    assert_eq!(first_non_blank(&g, 0, 6, 2), (0, 2));
}

#[test]
fn first_non_blank_lands_on_a_wide_character() {
    let g = line("  日本");
    assert_eq!(first_non_blank(&g, 0, 0, 0), (2, 0));
}

#[test]
fn first_non_blank_keeps_the_row_out_of_range() {
    let g = line("text");
    assert_eq!(first_non_blank(&g, 0, 3, 99), (0, 99));
}

// ── find_char: f / F ─────────────────────────────────────────────────────────

#[test]
fn forward_finds_the_next_occurrence() {
    let g = line("a.b.c.d");
    assert_eq!(find(&g, 0, FindKind::Forward, '.'), Some(1));
    assert_eq!(find(&g, 1, FindKind::Forward, '.'), Some(3));
}

#[test]
fn forward_does_not_match_the_cursor_cell() {
    let g = line("xx");
    assert_eq!(find(&g, 0, FindKind::Forward, 'x'), Some(1));
    assert_eq!(find(&g, 1, FindKind::Forward, 'x'), None);
}

#[test]
fn backward_finds_the_previous_occurrence() {
    let g = line("a.b.c.d");
    assert_eq!(find(&g, 6, FindKind::Backward, '.'), Some(5));
    assert_eq!(find(&g, 5, FindKind::Backward, '.'), Some(3));
}

#[test]
fn a_missing_character_finds_nothing() {
    let g = line("a.b.c.d");
    assert_eq!(find(&g, 0, FindKind::Forward, 'z'), None);
    assert_eq!(find(&g, 6, FindKind::Backward, 'z'), None);
}

#[test]
fn nothing_is_found_past_the_line_ends() {
    let g = line("a.b");
    let last = g.cols - 1;
    assert_eq!(find(&g, last, FindKind::Forward, 'a'), None);
    assert_eq!(find(&g, last, FindKind::ForwardTill, 'a'), None);
    assert_eq!(find(&g, 0, FindKind::Backward, 'b'), None);
    assert_eq!(find(&g, 0, FindKind::BackwardTill, 'b'), None);
}

#[test]
fn the_search_reaches_the_last_and_first_columns() {
    let mut g = grid(6, 2);
    for c in "a....b".chars() {
        g.write_char(c);
    }
    assert_eq!(find(&g, 0, FindKind::Forward, 'b'), Some(5));
    assert_eq!(find(&g, 5, FindKind::Backward, 'a'), Some(0));
}

#[test]
fn the_search_stays_on_its_row() {
    let mut g = grid(4, 3);
    for c in "ab..c...".chars() {
        g.write_char(c);
    }
    // 'c' is on row 1 only.
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, 'c', 1, false),
        None
    );
    assert_eq!(
        find_char(&g, 0, 3, 1, FindKind::Backward, 'c', 1, false),
        Some(0)
    );
    assert_eq!(
        find_char(&g, 0, 3, 1, FindKind::Backward, 'a', 1, false),
        None
    );
}

#[test]
fn an_empty_line_finds_only_spaces() {
    let g = line("text");
    assert_eq!(
        find_char(&g, 0, 2, 3, FindKind::Forward, 'x', 1, false),
        None
    );
    assert_eq!(
        find_char(&g, 0, 2, 3, FindKind::Forward, ' ', 1, false),
        Some(3)
    );
}

#[test]
fn a_cursor_outside_the_grid_finds_nothing_and_does_not_panic() {
    let g = line("a.b");
    let far = g.cols + 20;
    assert_eq!(find(&g, far, FindKind::Forward, 'a'), None);
    assert_eq!(find(&g, usize::MAX, FindKind::Forward, 'a'), None);
    assert_eq!(find(&g, far, FindKind::Backward, 'b'), Some(2));
    assert_eq!(
        find_char(&g, 0, 0, 99, FindKind::Forward, 'a', 1, false),
        None
    );
}

// ── find_char: t / T ─────────────────────────────────────────────────────────

#[test]
fn forward_till_stops_before_the_occurrence() {
    let g = line("abc.def");
    assert_eq!(find(&g, 0, FindKind::ForwardTill, '.'), Some(2));
}

#[test]
fn backward_till_stops_after_the_occurrence() {
    let g = line("abc.def");
    assert_eq!(find(&g, 6, FindKind::BackwardTill, '.'), Some(4));
}

#[test]
fn till_next_to_the_occurrence_stays_put() {
    let g = line("abc.def");
    assert_eq!(find(&g, 2, FindKind::ForwardTill, '.'), Some(2));
    assert_eq!(find(&g, 4, FindKind::BackwardTill, '.'), Some(4));
}

#[test]
fn repeating_till_skips_the_occurrence_it_rests_against() {
    let g = line("a.b.c.d");
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::ForwardTill, '.', 1, true),
        Some(2)
    );
    assert_eq!(
        find_char(&g, 0, 2, 0, FindKind::ForwardTill, '.', 1, true),
        Some(4)
    );
    assert_eq!(
        find_char(&g, 0, 4, 0, FindKind::BackwardTill, '.', 1, true),
        Some(2)
    );
    // No further occurrence: nothing to move to.
    assert_eq!(
        find_char(&g, 0, 4, 0, FindKind::ForwardTill, '.', 1, true),
        None
    );
}

#[test]
fn repeating_a_plain_find_is_the_same_as_finding() {
    let g = line("a.b.c.d");
    assert_eq!(
        find_char(&g, 0, 1, 0, FindKind::Forward, '.', 1, true),
        Some(3)
    );
}

// ── counts ───────────────────────────────────────────────────────────────────

#[test]
fn a_count_picks_the_nth_occurrence() {
    let g = line("a.b.c.d");
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, '.', 3, false),
        Some(5)
    );
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::ForwardTill, '.', 2, false),
        Some(2)
    );
    assert_eq!(
        find_char(&g, 0, 6, 0, FindKind::Backward, '.', 2, false),
        Some(3)
    );
    assert_eq!(
        find_char(&g, 0, 6, 0, FindKind::BackwardTill, '.', 3, false),
        Some(2)
    );
}

#[test]
fn a_count_larger_than_the_occurrences_finds_nothing() {
    let g = line("a.b.c.d");
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, '.', 4, false),
        None
    );
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, '.', usize::MAX, false),
        None
    );
}

#[test]
fn a_count_of_zero_is_one() {
    let g = line("a.b.c.d");
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, '.', 0, false),
        Some(1)
    );
}

// ── wide characters ──────────────────────────────────────────────────────────

#[test]
fn a_wide_character_is_found_on_its_left_half() {
    // columns: a=0, 日=1-2, b=3, 本=4-5, c=6
    let g = line("a日b本c");
    assert_eq!(find(&g, 0, FindKind::Forward, '本'), Some(4));
    assert_eq!(find(&g, 6, FindKind::Backward, '日'), Some(1));
}

#[test]
fn till_before_a_character_lands_on_the_wide_character_not_its_right_half() {
    let g = line("a日b本c");
    assert_eq!(find(&g, 0, FindKind::ForwardTill, 'b'), Some(1));
}

#[test]
fn backward_till_steps_over_both_halves_of_a_wide_character() {
    let g = line("a日b本c");
    assert_eq!(find(&g, 6, FindKind::BackwardTill, '日'), Some(3));
    assert_eq!(find(&g, 6, FindKind::BackwardTill, '本'), Some(6));
}

#[test]
fn searching_for_a_space_skips_the_right_half_of_a_wide_character() {
    // columns: 日=0-1, x=2, space=3, y=4
    let g = line("日x y");
    assert_eq!(find(&g, 0, FindKind::Forward, ' '), Some(3));
    assert_eq!(find(&g, 2, FindKind::Backward, ' '), None);
}

#[test]
fn repeating_till_from_a_wide_character_advances() {
    // columns: 日=0-1, .=2, 本=3-4, .=5
    let g = line("日.本.");
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::ForwardTill, '.', 1, true),
        Some(3)
    );
}

// ── scrollback ───────────────────────────────────────────────────────────────

/// 10 columns, 3 rows, five full lines written: two of them are in the
/// scrollback and the cursor's wrap is still pending on the last one.
fn scrolled() -> Grid {
    let mut g = grid(10, 3);
    for l in [
        "  a.b.c   ",
        "1111111111",
        "   x-y-z  ",
        "3333333333",
        " q;r      ",
    ] {
        for c in l.chars() {
            g.write_char(c);
        }
    }
    assert_eq!(g.scrollback_len(), 2);
    g
}

#[test]
fn motions_read_the_scrollback_rows_in_view() {
    let g = scrolled();
    // Scrolled to the top: viewport row 0 is the oldest scrollback line.
    assert_eq!(first_non_blank(&g, 2, 9, 0), (2, 0));
    assert_eq!(
        find_char(&g, 2, 0, 0, FindKind::Forward, '.', 2, false),
        Some(5)
    );
    assert_eq!(
        find_char(&g, 2, 9, 0, FindKind::BackwardTill, 'a', 1, false),
        Some(3)
    );
}

#[test]
fn motions_cross_from_scrollback_into_the_live_screen() {
    let g = scrolled();
    // Scrolled up by one: row 0 is scrollback, rows 1 and 2 are live rows.
    assert_eq!(first_non_blank(&g, 1, 0, 0), (0, 0));
    assert_eq!(first_non_blank(&g, 1, 0, 1), (3, 1));
    assert_eq!(
        find_char(&g, 1, 0, 1, FindKind::Forward, '-', 1, false),
        Some(4)
    );
    assert_eq!(
        find_char(&g, 1, 0, 0, FindKind::Forward, '-', 1, false),
        None
    );
}

#[test]
fn at_the_live_screen_the_scrollback_is_not_read() {
    let g = scrolled();
    assert_eq!(first_non_blank(&g, 0, 0, 0), (3, 0));
    assert_eq!(first_non_blank(&g, 0, 0, 2), (1, 2));
    assert_eq!(
        find_char(&g, 0, 0, 0, FindKind::Forward, '.', 1, false),
        None
    );
}

#[test]
fn a_row_below_the_viewport_is_treated_as_empty() {
    let g = scrolled();
    assert_eq!(first_non_blank(&g, 2, 4, 50), (0, 50));
    assert_eq!(
        find_char(&g, 2, 0, 50, FindKind::Forward, 'a', 1, false),
        None
    );
}

// ── FindKind ─────────────────────────────────────────────────────────────────

#[test]
fn reversing_flips_the_direction_and_keeps_the_landing_style() {
    assert_eq!(FindKind::Forward.reversed(), FindKind::Backward);
    assert_eq!(FindKind::Backward.reversed(), FindKind::Forward);
    assert_eq!(FindKind::ForwardTill.reversed(), FindKind::BackwardTill);
    assert_eq!(FindKind::BackwardTill.reversed(), FindKind::ForwardTill);
}
