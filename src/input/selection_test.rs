use super::{mouse_selection_kind, selection_text};
use crate::input::VisualKind;
use crate::terminal::grid::{Color, Grid, GridColors};

fn grid(lines: &[&str]) -> Grid {
    let mut g = Grid::with_colors(
        8,
        3,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::WHITE,
            selection: Color::WHITE,
            palette: [Color::BLACK; 16],
        },
        100,
    );
    for (row, line) in lines.iter().enumerate() {
        g.cursor_row = row;
        g.cursor_col = 0;
        for c in line.chars() {
            g.write_char(c);
        }
    }
    g
}

#[test]
fn the_same_corners_copy_differently_for_each_kind() {
    let g = grid(&["abcdef", "ghijkl", "mnopqr"]);
    let (start, cur) = ((1, 0), (3, 2));
    assert_eq!(
        selection_text(&g, VisualKind::Char, start, cur, 0),
        "bcdef\nghijkl\nmnop"
    );
    assert_eq!(
        selection_text(&g, VisualKind::Line, start, cur, 0),
        "abcdef\nghijkl\nmnopqr"
    );
    assert_eq!(
        selection_text(&g, VisualKind::Block, start, cur, 0),
        "bcd\nhij\nnop"
    );
}

#[test]
fn block_with_the_cursor_left_of_and_above_the_anchor() {
    let g = grid(&["abcdef", "ghijkl", "mnopqr"]);
    assert_eq!(
        selection_text(&g, VisualKind::Block, (4, 2), (2, 1), 0),
        "ijk\nopq"
    );
}

#[test]
fn only_alt_drag_selects_a_block() {
    assert_eq!(mouse_selection_kind(true), VisualKind::Block);
    assert_eq!(mouse_selection_kind(false), VisualKind::Char);
}
