use super::super::{Color, Grid, GridColors};

fn make_grid(cols: usize, rows: usize) -> Grid {
    Grid::with_colors(
        cols,
        rows,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::CURSOR,
            selection: Color::SELECTION,
            palette: [Color::BLACK; 16],
        },
        10_000,
    )
}

// ── scrollback_as_text / inject_scrollback_lines ──────────────────────────────

#[test]
fn scrollback_as_text_empty_grid_returns_empty() {
    let g = make_grid(10, 3);
    assert!(g.scrollback_as_text().is_empty());
}

#[test]
fn scrollback_as_text_captures_scrollback_lines() {
    let mut g = make_grid(5, 2);
    for ch in ['A', 'B', 'C', 'D', 'E'] {
        g.write_char(ch);
    }
    g.write_char('\n');
    for ch in ['F', 'G', 'H', 'I', 'J'] {
        g.write_char(ch);
    }
    g.write_char('\n');
    let lines = g.scrollback_as_text();
    assert!(
        lines.iter().any(|l| l.contains('A')),
        "scrollback missing first row: {lines:?}"
    );
}

#[test]
fn scrollback_as_text_strips_trailing_spaces_and_empty_lines() {
    let mut g = make_grid(10, 2);
    g.write_char('X');
    let lines = g.scrollback_as_text();
    assert_eq!(lines, vec!["X"]);
}

#[test]
fn inject_scrollback_lines_populates_scrollback() {
    let mut g = make_grid(10, 3);
    let input = vec!["hello".to_string(), "world".to_string()];
    g.inject_scrollback_lines(&input);
    assert_eq!(g.scrollback_len(), 2);
    let text: String = g.scrollback[0]
        .iter()
        .map(|c| c.c)
        .collect::<String>()
        .trim_end()
        .to_string();
    assert_eq!(text, "hello");
    let text2: String = g.scrollback[1]
        .iter()
        .map(|c| c.c)
        .collect::<String>()
        .trim_end()
        .to_string();
    assert_eq!(text2, "world");
}

#[test]
fn inject_scrollback_lines_clears_existing_scrollback() {
    let mut g = make_grid(5, 2);
    g.write_char('A');
    g.scroll_up(1);
    assert!(g.scrollback_len() > 0);
    g.inject_scrollback_lines(&["new".to_string()]);
    assert_eq!(g.scrollback_len(), 1);
}

#[test]
fn inject_scrollback_lines_respects_scrollback_max() {
    let mut g = Grid::with_colors(
        5,
        2,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::CURSOR,
            selection: Color::SELECTION,
            palette: [Color::BLACK; 16],
        },
        3,
    );
    let many: Vec<String> = (0..10).map(|i| format!("line{i}")).collect();
    g.inject_scrollback_lines(&many);
    assert_eq!(g.scrollback_len(), 3);
    let first: String = g.scrollback[0]
        .iter()
        .map(|c| c.c)
        .collect::<String>()
        .trim_end()
        .to_string();
    assert_eq!(first, "line7");
}

#[test]
fn scrollback_roundtrip_via_text() {
    let mut g = make_grid(10, 3);
    for ch in ['H', 'i', '!'] {
        g.write_char(ch);
    }
    g.write_char('\n');
    let lines = g.scrollback_as_text();
    let mut g2 = make_grid(10, 3);
    g2.inject_scrollback_lines(&lines);
    let lines2 = g2.scrollback_as_text();
    assert_eq!(lines, lines2);
}

fn live_row_text(g: &Grid, row: usize) -> String {
    (0..g.cols)
        .map(|c| g.cell(c, row).c)
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[test]
fn restore_screen_tail_fills_live_grid_with_cursor_below() {
    // Fewer lines than rows: all land on the live screen, none in scrollback,
    // and the cursor parks on the row right after the last restored line so the
    // incoming shell prompt continues there.
    let mut g = make_grid(10, 5);
    g.restore_screen(&["one".to_string(), "two".to_string()]);
    assert_eq!(g.scrollback_len(), 0);
    assert_eq!(live_row_text(&g, 0), "one");
    assert_eq!(live_row_text(&g, 1), "two");
    assert_eq!(live_row_text(&g, 2), "");
    assert_eq!(g.cursor_row, 2);
    assert_eq!(g.cursor_col, 0);
}

#[test]
fn restore_screen_overflow_spills_oldest_to_scrollback() {
    // More lines than fit: the bottom row is reserved for the prompt, so only
    // rows-1 lines stay live and the oldest spill into scrollback in order.
    let mut g = make_grid(10, 3);
    let lines: Vec<String> = (0..5).map(|i| format!("L{i}")).collect();
    g.restore_screen(&lines);
    // rows = 3 → avail = 2 live lines (L3, L4); L0..L2 go to scrollback.
    assert_eq!(g.scrollback_len(), 3);
    assert_eq!(live_row_text(&g, 0), "L3");
    assert_eq!(live_row_text(&g, 1), "L4");
    assert_eq!(g.cursor_row, 2);
    let sb_first: String = g.scrollback[0]
        .iter()
        .map(|c| c.c)
        .collect::<String>()
        .trim_end()
        .to_string();
    assert_eq!(sb_first, "L0");
}

#[test]
fn restore_screen_overwrites_existing_live_content() {
    // A prompt the freshly spawned shell may have printed before restore runs
    // must not survive underneath the restored tail.
    let mut g = make_grid(10, 4);
    for ch in ['$', ' ', 'x'] {
        g.write_char(ch);
    }
    g.restore_screen(&["restored".to_string()]);
    assert_eq!(live_row_text(&g, 0), "restored");
    assert_eq!(g.cursor_row, 1);
}

#[test]
fn scrollback_as_text_joins_soft_wrapped_rows() {
    // A 12-char line autowrapped in a 5-col grid is saved as one logical line,
    // across both the scrollback and the live screen.
    let mut g = make_grid(5, 2);
    for ch in "abcdefghijkl".chars() {
        g.write_char(ch);
    }
    assert!(g.scrollback_len() > 0, "expected the wrap to scroll");
    assert_eq!(g.scrollback_as_text(), vec!["abcdefghijkl"]);
}

#[test]
fn scrollback_as_text_keeps_hard_newlines_separate() {
    let mut g = make_grid(5, 3);
    g.restore_screen(&["ab".to_string(), "cd".to_string()]);
    assert_eq!(g.scrollback_as_text(), vec!["ab", "cd"]);
}

#[test]
fn restore_screen_wraps_long_line_instead_of_truncating() {
    let mut g = make_grid(5, 4);
    g.restore_screen(&["abcdefgh".to_string()]);
    assert_eq!(live_row_text(&g, 0), "abcde");
    assert_eq!(live_row_text(&g, 1), "fgh");
    assert_eq!(g.cursor_row, 2);
    assert_eq!(g.scrollback_as_text(), vec!["abcdefgh"]);
}

#[test]
fn restored_text_reflows_when_window_grows() {
    // Saved at 5 cols, restored at 5 cols (pre-maximize size), then the window
    // grows: the line must unwrap to the new width rather than stay cut at 5.
    let mut narrow = make_grid(5, 3);
    for ch in "abcdefgh".chars() {
        narrow.write_char(ch);
    }
    let saved = narrow.scrollback_as_text();

    let mut g = make_grid(5, 4);
    g.restore_screen(&saved);
    g.resize(20, 4);
    assert_eq!(live_row_text(&g, 0), "abcdefgh");
    assert_eq!(live_row_text(&g, 1), "");
}

#[test]
fn restore_screen_long_lines_spill_older_rows_to_scrollback() {
    // rows = 3 → 2 live rows. "L2-long" needs 2 rows at 5 cols, so only it
    // stays live; earlier lines go to scrollback.
    let mut g = make_grid(5, 3);
    g.restore_screen(&["L0".to_string(), "L1".to_string(), "L2-long".to_string()]);
    assert_eq!(g.scrollback_len(), 2);
    assert_eq!(live_row_text(&g, 0), "L2-lo");
    assert_eq!(live_row_text(&g, 1), "ng");
    assert_eq!(g.scrollback_as_text(), vec!["L0", "L1", "L2-long"]);
}

#[test]
fn restore_screen_line_taller_than_screen_shows_its_tail() {
    // One 12-char line at 5 cols = 3 rows, but only 1 live row is available.
    let mut g = make_grid(5, 2);
    g.restore_screen(&["abcdefghijkl".to_string()]);
    assert_eq!(g.scrollback_len(), 2);
    assert_eq!(live_row_text(&g, 0), "kl");
    assert_eq!(g.cursor_row, 1);
}

#[test]
fn inject_scrollback_lines_wraps_wide_chars_without_splitting() {
    let mut g = make_grid(3, 2);
    g.inject_scrollback_lines(&["a日本".to_string()]);
    assert_eq!(g.scrollback_len(), 2);
    assert!(g.scrollback[0][1].wide && g.scrollback[0][2].wide_cont);
    assert!(g.scrollback[1][0].wide && g.scrollback[1][1].wide_cont);
    assert!(g.scrollback_wrapped[0]);
    assert!(!g.scrollback_wrapped[1]);
}

// ── Combining marks ───────────────────────────────────────────────────────────

fn write_str(g: &mut Grid, s: &str) {
    for c in s.chars() {
        g.write_char(c);
    }
}

#[test]
fn scrollback_as_text_keeps_marks_after_their_base() {
    let mut g = make_grid(20, 2);
    write_str(&mut g, "cancio\u{0301}n.txt");
    assert_eq!(g.scrollback_as_text(), vec!["cancio\u{0301}n.txt"]);
}

#[test]
fn restore_screen_attaches_marks_to_their_base() {
    let mut g = make_grid(20, 4);
    g.restore_screen(&["cancio\u{0301}n.txt".to_string()]);
    let bases: String = (0..11).map(|c| g.cell(c, 0).c).collect();
    assert_eq!(bases, "cancion.txt");
    assert!(g.cell(5, 0).marks.is_some());
    assert_eq!(g.cell(5, 0).display_char(), 'ó');
    assert_eq!(g.cell(11, 0).c, ' ', "the mark took no column");
}

#[test]
fn marks_round_trip_through_save_and_restore() {
    let mut g = make_grid(12, 2);
    write_str(&mut g, "a\u{0323}\u{0308} 中\u{0301} cancio\u{0301}n");
    g.scroll_up(1);
    write_str(&mut g, "x\u{0301}");
    let saved = g.scrollback_as_text();

    let mut restored = make_grid(12, 4);
    restored.restore_screen(&saved);
    assert_eq!(restored.scrollback_as_text(), saved);

    let mut injected = make_grid(12, 4);
    injected.inject_scrollback_lines(&saved);
    let mut first = String::new();
    for cell in injected.scrollback[0].iter().filter(|c| !c.wide_cont) {
        cell.push_text(&mut first);
    }
    assert_eq!(
        first.trim_end(),
        "a\u{0323}\u{0308} 中\u{0301} cancio\u{0301}n"
    );
}

#[test]
fn restored_mark_after_wide_char_goes_on_its_left_half() {
    let mut g = make_grid(10, 3);
    g.restore_screen(&["中\u{0301}".to_string()]);
    assert!(g.cell(0, 0).wide);
    assert!(g.cell(0, 0).marks.is_some());
    assert!(g.cell(1, 0).wide_cont);
    assert!(g.cell(1, 0).marks.is_none());
}

#[test]
fn restored_line_starting_with_a_mark_drops_it() {
    let mut g = make_grid(10, 3);
    g.restore_screen(&["\u{0301}ab".to_string()]);
    assert_eq!(g.cell(0, 0).c, 'a');
    assert!(g.cell(0, 0).marks.is_none());
    assert_eq!(g.cell(1, 0).c, 'b');
}

#[test]
fn restored_marks_wrap_with_their_base() {
    let mut g = make_grid(3, 4);
    g.restore_screen(&["abce\u{0301}".to_string()]);
    assert_eq!(g.cell(0, 1).c, 'e');
    assert!(g.cell(0, 1).marks.is_some());
}
