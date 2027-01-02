use super::super::{Color, Grid, GridColors};

fn colors(seed: u8) -> GridColors {
    let mut palette = [Color::rgb(0, 0, 0); 16];
    for (i, p) in palette.iter_mut().enumerate() {
        *p = Color::rgb(seed, i as u8, 1);
    }
    GridColors {
        fg: Color::rgb(seed, 100, 2),
        bg: Color::rgb(seed, 101, 2),
        cursor: Color::rgb(seed, 102, 2),
        selection: Color::rgb(seed, 103, 2),
        palette,
    }
}

fn make_grid(cols: usize, rows: usize) -> Grid {
    Grid::with_colors(cols, rows, colors(10), 100)
}

/// Writes `text` with the blink attribute on, then turns it off again.
fn write_blinking(g: &mut Grid, text: &str) {
    g.blink = true;
    for c in text.chars() {
        g.write_char(c);
    }
    g.blink = false;
}

fn write_plain(g: &mut Grid, text: &str) {
    for c in text.chars() {
        g.write_char(c);
    }
}

/// Number of cells on the live screen that blink.
fn blinking_cells(g: &Grid) -> usize {
    (0..g.rows)
        .flat_map(|r| (0..g.cols).map(move |c| (c, r)))
        .filter(|&(c, r)| g.cell(c, r).blink)
        .count()
}

/// The non-blank characters of scrollback and live screen, in reading order,
/// each with its blink attribute.
fn text_with_blink(g: &Grid) -> Vec<(char, bool)> {
    let live = (0..g.rows).flat_map(|r| (0..g.cols).map(move |c| g.cell(c, r)));
    g.scrollback
        .iter()
        .flatten()
        .chain(live)
        .filter(|c| c.c != ' ')
        .map(|c| (c.c, c.blink))
        .collect()
}

#[test]
fn empty_grid_has_no_visible_blink() {
    let g = make_grid(10, 4);
    assert!(!g.has_visible_blink(0));
}

#[test]
fn plain_text_is_not_visible_blink() {
    let mut g = make_grid(10, 4);
    write_plain(&mut g, "hello");
    assert!(!g.has_visible_blink(0));
}

#[test]
fn one_blinking_cell_on_the_live_screen_is_found() {
    let mut g = make_grid(10, 4);
    write_plain(&mut g, "ab");
    write_blinking(&mut g, "X");
    assert!(g.has_visible_blink(0));
}

#[test]
fn blinking_cell_in_the_last_row_and_column_is_found() {
    let mut g = make_grid(5, 3);
    g.cursor_row = 2;
    g.cursor_col = 4;
    write_blinking(&mut g, "X");
    assert!(g.has_visible_blink(0));
}

#[test]
fn blinking_blanks_do_not_count() {
    let mut g = make_grid(10, 4);
    write_blinking(&mut g, "   ");
    assert!(g.cell(0, 0).blink);
    assert!(!g.has_visible_blink(0));
}

#[test]
fn blink_scrolled_out_of_view_does_not_count_until_scrolled_back() {
    let mut g = make_grid(10, 3);
    write_blinking(&mut g, "X");
    // Push the blinking row into the scrollback.
    g.scroll_up(3);
    assert_eq!(g.scrollback.len(), 3);
    assert!(g.scrollback[0][0].blink, "attribute kept in scrollback");
    assert!(!g.has_visible_blink(0), "live screen has no blink");
    assert!(
        !g.has_visible_blink(2),
        "row 0 of scrollback not in view yet"
    );
    assert!(
        g.has_visible_blink(3),
        "viewport now starts at the blink row"
    );
    assert!(g.has_visible_blink(99), "offset past the top is clamped");
}

#[test]
fn live_blink_leaves_the_viewport_when_scrolled_back() {
    let mut g = make_grid(10, 3);
    g.scroll_up(3);
    g.cursor_row = 0;
    g.cursor_col = 0;
    write_blinking(&mut g, "X");
    assert!(g.has_visible_blink(0));
    assert!(g.has_visible_blink(2), "first live row still in view");
    assert!(!g.has_visible_blink(3), "viewport is all scrollback");
}

#[test]
fn blink_survives_resize_and_rewrap() {
    let mut g = make_grid(10, 4);
    write_plain(&mut g, "abcdef");
    write_blinking(&mut g, "XY");
    let expected: Vec<(char, bool)> = "abcdef"
        .chars()
        .map(|c| (c, false))
        .chain("XY".chars().map(|c| (c, true)))
        .collect();
    assert_eq!(text_with_blink(&g), expected);
    g.resize(4, 4);
    assert_eq!(text_with_blink(&g), expected, "narrower: re-wrapped");
    assert!(g.has_visible_blink(0));
    g.resize(12, 4);
    assert_eq!(text_with_blink(&g), expected, "wider again");
    assert!(g.has_visible_blink(0));
}

#[test]
fn blink_survives_alternate_screen_round_trip() {
    let mut g = make_grid(10, 4);
    write_blinking(&mut g, "X");
    g.enter_alternate_screen();
    assert!(!g.has_visible_blink(0), "alternate screen starts clean");
    write_blinking(&mut g, "Q");
    assert!(g.has_visible_blink(0));
    g.exit_alternate_screen();
    assert!(g.cell(0, 0).blink);
    assert_eq!(g.cell(0, 0).c, 'X');
    assert_eq!(blinking_cells(&g), 1);
}

#[test]
fn blink_survives_retheme() {
    let mut g = make_grid(10, 3);
    write_blinking(&mut g, "X");
    g.scroll_up(1);
    write_blinking(&mut g, "Y");
    g.enter_alternate_screen();
    g.retheme(&colors(20));
    g.exit_alternate_screen();
    assert!(g.scrollback[0][0].blink, "scrollback cell");
    assert!(g.has_visible_blink(0), "saved primary screen cell");
    g.retheme(&colors(30));
    assert!(g.has_visible_blink(0), "live cell");
    assert!(g.has_visible_blink(1));
}
