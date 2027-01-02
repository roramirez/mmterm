use super::super::{Color, Grid, GridColors};

/// A theme whose every color is distinct and derived from `seed`.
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

fn make_grid(cols: usize, rows: usize, seed: u8) -> Grid {
    Grid::with_colors(cols, rows, colors(seed), 100)
}

#[test]
fn retheme_replaces_the_theme_colors_of_the_grid() {
    let mut g = make_grid(4, 2, 10);
    let new = colors(20);
    g.retheme(&new);
    assert_eq!(g.default_fg, new.fg);
    assert_eq!(g.default_bg, new.bg);
    assert_eq!(g.cursor_color, new.cursor);
    assert_eq!(g.selection_color, new.selection);
    assert_eq!(g.palette, new.palette);
}

#[test]
fn retheme_recolors_blank_and_default_colored_cells() {
    let mut g = make_grid(4, 2, 10);
    g.write_char('a');
    let new = colors(20);
    g.retheme(&new);
    for row in 0..2 {
        for col in 0..4 {
            assert_eq!(g.cell(col, row).fg, new.fg);
            assert_eq!(g.cell(col, row).bg, new.bg);
        }
    }
    assert_eq!(g.cell(0, 0).c, 'a');
}

#[test]
fn retheme_recolors_palette_colored_cells_by_index() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[1];
    g.bg = g.palette[12];
    g.write_char('x');
    let new = colors(20);
    g.retheme(&new);
    assert_eq!(g.cell(0, 0).fg, new.palette[1]);
    assert_eq!(g.cell(0, 0).bg, new.palette[12]);
}

#[test]
fn retheme_leaves_colors_the_old_theme_did_not_define() {
    let mut g = make_grid(4, 2, 10);
    let truecolor_fg = Color::rgb(250, 1, 2);
    let truecolor_bg = Color::rgb(250, 3, 4);
    g.fg = truecolor_fg;
    g.bg = truecolor_bg;
    g.write_char('x');
    g.retheme(&colors(20));
    assert_eq!(g.cell(0, 0).fg, truecolor_fg);
    assert_eq!(g.cell(0, 0).bg, truecolor_bg);
}

#[test]
fn retheme_recolors_the_pen_so_new_text_uses_the_new_theme() {
    let mut g = make_grid(4, 2, 10);
    let new = colors(20);
    g.retheme(&new);
    g.write_char('n');
    assert_eq!(g.cell(0, 0).fg, new.fg);
    assert_eq!(g.cell(0, 0).bg, new.bg);
}

#[test]
fn retheme_recolors_scrollback() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[3];
    g.write_char('s');
    g.scroll_up(1);
    assert_eq!(g.scrollback_len(), 1);
    let new = colors(20);
    g.retheme(&new);
    assert_eq!(g.scrollback[0][0].fg, new.palette[3]);
    assert_eq!(g.scrollback[0][0].bg, new.bg);
}

#[test]
fn retheme_recolors_the_primary_screen_saved_behind_the_alternate_one() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[5];
    g.write_char('p');
    g.enter_alternate_screen();
    let new = colors(20);
    g.retheme(&new);
    g.exit_alternate_screen();
    assert_eq!(g.cell(0, 0).c, 'p');
    assert_eq!(g.cell(0, 0).fg, new.palette[5]);
    assert_eq!(g.cell(0, 0).bg, new.bg);
    assert_eq!(g.cell(1, 0).bg, new.bg);
}

#[test]
fn retheme_recolors_the_cursor_saved_with_decsc() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[2];
    g.save_cursor();
    let new = colors(20);
    g.retheme(&new);
    g.fg = Color::rgb(9, 9, 9);
    g.restore_cursor();
    assert_eq!(g.fg, new.palette[2]);
    assert_eq!(g.bg, new.bg);
}

#[test]
fn retheme_prefers_the_default_color_over_an_equal_palette_entry() {
    // Many themes reuse the background as color0 and the foreground as color7.
    let mut old = colors(10);
    old.palette[0] = old.bg;
    old.palette[7] = old.fg;
    let mut g = Grid::with_colors(4, 2, old, 100);
    g.write_char('a');
    let new = colors(20);
    g.retheme(&new);
    assert_eq!(g.cell(0, 0).fg, new.fg);
    assert_eq!(g.cell(0, 0).bg, new.bg);
}

#[test]
fn retheme_maps_swapped_default_colors() {
    // Text drawn with the default background as its foreground (and the
    // reverse) still follows the theme.
    let mut g = make_grid(4, 2, 10);
    g.fg = g.default_bg;
    g.bg = g.default_fg;
    g.write_char('r');
    let new = colors(20);
    g.retheme(&new);
    assert_eq!(g.cell(0, 0).fg, new.bg);
    assert_eq!(g.cell(0, 0).bg, new.fg);
}

#[test]
fn retheme_twice_ends_on_the_last_theme() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[4];
    g.write_char('x');
    g.retheme(&colors(20));
    let last = colors(30);
    g.retheme(&last);
    assert_eq!(g.cell(0, 0).fg, last.palette[4]);
    assert_eq!(g.cell(1, 0).bg, last.bg);
}

#[test]
fn retheme_to_the_same_colors_changes_nothing() {
    let mut g = make_grid(4, 2, 10);
    g.fg = g.palette[4];
    g.write_char('x');
    g.retheme(&colors(10));
    assert_eq!(g.cell(0, 0).fg, colors(10).palette[4]);
    assert_eq!(g.cell(0, 0).bg, colors(10).bg);
}
