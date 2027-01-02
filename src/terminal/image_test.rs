use super::*;
use crate::terminal::grid::{Color, GridColors};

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

fn image(width: u32, height: u32) -> GridImage {
    GridImage {
        col: 0,
        row: 0,
        width,
        height,
        pixels: vec![0; (width * height * 4) as usize],
    }
}

#[test]
fn cell_px_falls_back_until_set() {
    let px = CellPx::default();
    assert_eq!(px.get(), (8, 16));
    px.set(9, 0);
    assert_eq!(px.get(), (8, 16), "a zero axis is not a cell size");
    px.set(11, 23);
    assert_eq!(px.get(), (11, 23));
}

#[test]
fn rows_and_cols_covered_round_up() {
    assert_eq!(rows_covered(1, 16), 1);
    assert_eq!(rows_covered(16, 16), 1);
    assert_eq!(rows_covered(17, 16), 2);
    assert_eq!(rows_covered(0, 16), 1);
    assert_eq!(rows_covered(10, 0), 10, "zero cell height must not divide");
    assert_eq!(cols_covered(8, 8), 1);
    assert_eq!(cols_covered(9, 8), 2);
}

#[test]
fn place_image_drops_the_oldest_beyond_the_limit() {
    let mut g = make_grid(10, 5);
    for i in 0..MAX_IMAGES + 3 {
        let mut img = image(1, 1);
        img.col = i;
        g.place_image(img);
    }
    assert_eq!(g.images.len(), MAX_IMAGES);
    assert_eq!(g.images[0].col, 3, "the three oldest are gone");
}

#[test]
fn images_to_drop_by_count_and_bytes() {
    let drop = |sizes: &[usize], n, b| images_to_drop(sizes.iter().copied(), n, b);
    assert_eq!(drop(&[], 4, 100), 0);
    assert_eq!(drop(&[10, 10, 10], 4, 100), 0);
    assert_eq!(drop(&[10, 10, 10], 2, 100), 1, "count");
    assert_eq!(drop(&[60, 30, 30], 4, 100), 1, "bytes: oldest goes");
    assert_eq!(
        drop(&[10, 90, 30], 4, 100),
        2,
        "no gaps: all before the cut"
    );
    assert_eq!(
        drop(&[10, 500], 4, 100),
        1,
        "the newest stays even when too big"
    );
    assert_eq!(drop(&[500], 0, 0), 0);
    assert_eq!(drop(&[usize::MAX, usize::MAX], 4, 100), 1, "no overflow");
}

#[test]
fn place_at_cursor_anchors_and_moves_the_cursor_past_the_image() {
    let mut g = make_grid(20, 10);
    g.cell_px.set(10, 20);
    g.cursor_col = 2;
    g.cursor_row = 1;
    // 25×50 px = 3 columns × 3 rows
    g.place_image_at_cursor(image(25, 50));
    assert_eq!((g.images[0].col, g.images[0].row), (2, 1));
    assert_eq!(g.cursor_row, 3, "on the image's last row");
    assert_eq!(g.cursor_col, 5, "right of the image");
}

#[test]
fn place_at_cursor_clamps_the_cursor_to_the_last_column() {
    let mut g = make_grid(4, 10);
    g.cell_px.set(10, 20);
    g.place_image_at_cursor(image(400, 20));
    assert_eq!(g.cursor_col, 3);
    assert_eq!(g.cursor_row, 0);
}

#[test]
fn place_at_the_bottom_scrolls_the_image_up_with_the_text() {
    let mut g = make_grid(20, 5);
    g.cell_px.set(10, 20);
    g.cursor_row = 4;
    // 3 rows tall on the last row: two line feeds scroll twice.
    g.place_image_at_cursor(image(10, 60));
    assert_eq!(g.images[0].row, 2);
    assert_eq!(g.cursor_row, 4);
    assert_eq!(g.scrollback_len(), 2);
}

#[test]
fn image_taller_than_the_screen_keeps_its_visible_part() {
    let mut g = make_grid(20, 3);
    g.cell_px.set(10, 20);
    // 5 rows on a 3-row screen.
    g.place_image_at_cursor(image(10, 100));
    assert_eq!(g.images.len(), 1);
    assert_eq!(g.images[0].row, -2);
    assert_eq!(g.cursor_row, 2);
}

#[test]
fn scroll_up_moves_images_and_drops_them_once_fully_off() {
    let mut g = make_grid(20, 5);
    g.cell_px.set(10, 20);
    let mut img = image(10, 40); // 2 rows
    img.row = 1;
    g.place_image(img);
    g.scroll_up(1);
    assert_eq!(g.images[0].row, 0);
    g.scroll_up(1);
    assert_eq!(g.images[0].row, -1, "half of it is still on screen");
    g.scroll_up(1);
    assert!(g.images.is_empty(), "nothing of it is left on screen");
}

#[test]
fn scroll_down_moves_images_and_drops_them_below_the_last_row() {
    let mut g = make_grid(20, 5);
    g.cell_px.set(10, 20);
    let mut img = image(10, 20);
    img.row = 3;
    g.place_image(img);
    g.scroll_down(1);
    assert_eq!(g.images[0].row, 4);
    g.scroll_down(1);
    assert!(g.images.is_empty());
}

#[test]
fn huge_scroll_counts_do_not_overflow() {
    let mut g = make_grid(20, 5);
    g.place_image(image(10, 20));
    g.scroll_images(isize::MIN);
    assert!(g.images.is_empty());
    g.place_image(image(10, 20));
    g.scroll_images(isize::MAX);
    assert!(g.images.is_empty());
}

#[test]
fn scrolling_a_region_leaves_images_in_place() {
    let mut g = make_grid(20, 5);
    g.cell_px.set(10, 20);
    let mut img = image(10, 20);
    img.row = 2;
    g.place_image(img);
    g.scroll_top = 1;
    g.scroll_up(1);
    assert_eq!(g.images[0].row, 2);
    g.scroll_top = 0;
    g.scroll_bottom = 3;
    g.scroll_up(1);
    g.scroll_down(1);
    assert_eq!(g.images[0].row, 2);
}
