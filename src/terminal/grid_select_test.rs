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

/// Write `lines` starting at the top-left corner, one per row.
fn fill(g: &mut Grid, lines: &[&str]) {
    for (row, line) in lines.iter().enumerate() {
        g.cursor_row = row;
        g.cursor_col = 0;
        for c in line.chars() {
            g.write_char(c);
        }
    }
}

#[test]
fn block_text_takes_the_same_columns_of_every_row() {
    let mut g = make_grid(10, 4);
    fill(&mut g, &["abcdefgh", "ijklmnop", "qrstuvwx"]);
    assert_eq!(g.block_text(2, 0, 4, 2, 0), "cde\nklm\nstu");
}

#[test]
fn block_text_is_the_same_from_any_corner() {
    let mut g = make_grid(10, 4);
    fill(&mut g, &["abcdefgh", "ijklmnop", "qrstuvwx"]);
    let expected = "cde\nklm\nstu";
    assert_eq!(g.block_text(4, 2, 2, 0, 0), expected);
    assert_eq!(g.block_text(4, 0, 2, 2, 0), expected);
    assert_eq!(g.block_text(2, 2, 4, 0, 0), expected);
}

#[test]
fn block_text_single_cell() {
    let mut g = make_grid(10, 2);
    fill(&mut g, &["abc"]);
    assert_eq!(g.block_text(1, 0, 1, 0, 0), "b");
}

#[test]
fn block_text_trims_trailing_spaces_and_keeps_blank_rows() {
    let mut g = make_grid(10, 4);
    fill(&mut g, &["abcdef", "ab", "abcd"]);
    // Row 1 has nothing in columns 3..=5: it stays as an empty line so the
    // rows keep their vertical position.
    assert_eq!(g.block_text(3, 0, 5, 2, 0), "def\n\nd");
}

#[test]
fn block_text_keeps_leading_spaces_inside_the_rectangle() {
    let mut g = make_grid(10, 2);
    fill(&mut g, &["a  b", "cdef"]);
    assert_eq!(g.block_text(1, 0, 3, 1, 0), "  b\ndef");
}

#[test]
fn block_text_clamps_columns_past_the_right_edge() {
    let mut g = make_grid(5, 2);
    fill(&mut g, &["abcde", "fghij"]);
    assert_eq!(g.block_text(3, 0, 99, 1, 0), "de\nij");
}

#[test]
fn block_text_takes_a_wide_char_cut_by_the_right_edge() {
    let mut g = make_grid(10, 2);
    // Columns: a=0, 中=1..=2, b=3.
    fill(&mut g, &["a中b", "wxyz"]);
    assert!(g.cell(1, 0).wide);
    assert!(g.cell(2, 0).wide_cont);
    // The rectangle ends on the left half of the wide character.
    assert_eq!(g.block_text(0, 0, 1, 1, 0), "a中\nwx");
}

#[test]
fn block_text_takes_a_wide_char_cut_by_the_left_edge() {
    let mut g = make_grid(10, 2);
    fill(&mut g, &["a中b", "wxyz"]);
    // The rectangle starts on the right (placeholder) half.
    assert_eq!(g.block_text(2, 0, 3, 1, 0), "中b\nyz");
}

#[test]
fn block_text_wide_chars_add_no_placeholder_spaces() {
    let mut g = make_grid(10, 1);
    fill(&mut g, &["中文ab"]);
    assert_eq!(g.block_text(0, 0, 5, 0, 0), "中文ab");
    // A one-column rectangle on a placeholder half still yields the character.
    assert_eq!(g.block_text(3, 0, 3, 0, 0), "文");
}

#[test]
fn block_text_reads_scrollback_when_scrolled() {
    let mut g = make_grid(6, 2);
    fill(&mut g, &["abcdef", "ghijkl"]);
    g.scroll_up(2);
    fill(&mut g, &["mnopqr", "stuvwx"]);
    assert_eq!(g.scrollback_len(), 2);
    // Scrolled back by two lines the viewport shows the two scrollback rows.
    assert_eq!(g.block_text(1, 0, 2, 1, 2), "bc\nhi");
    // Scrolled back by one line: the last scrollback row, then the first live row.
    assert_eq!(g.block_text(1, 0, 2, 1, 1), "hi\nno");
    assert_eq!(g.block_text(1, 0, 2, 1, 0), "no\ntu");
}

#[test]
fn block_text_short_scrollback_line_is_blank_past_its_end() {
    let mut g = make_grid(6, 2);
    fill(&mut g, &["abcdef", "ghijkl"]);
    g.scroll_up(1);
    g.scrollback[0].truncate(2);
    assert_eq!(g.block_text(3, 0, 5, 1, 1), "\njkl");
}

#[test]
fn block_text_leaves_out_rows_below_the_screen() {
    let mut g = make_grid(6, 2);
    fill(&mut g, &["abcdef", "ghijkl"]);
    // An anchor that scrolled out of the viewport sits past the last row.
    assert_eq!(g.block_text(0, 0, 1, 9, 0), "ab\ngh");
    assert_eq!(g.block_text(0, 5, 1, 9, 0), "");
}
