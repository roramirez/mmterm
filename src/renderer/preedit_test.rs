use super::{preedit_area, visible_tail};
use crate::dpi::Physical;
use crate::input::ime::Preedit;
use crate::renderer::{FontMetrics, PaneView, Renderer};
use crate::terminal::Grid;
use crate::terminal::grid::{Color, CursorShape, GridColors};
use crate::theme::default_theme;

const W: u32 = 400;
const H: u32 = 200;

fn make_renderer() -> Renderer {
    Renderer::new("JetBrainsMono", 16.0)
}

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
        100,
    )
}

fn view<'a>(
    grid: &'a Grid,
    m: &'a FontMetrics,
    rect: [u32; 4],
    is_active: bool,
    scroll_offset: usize,
) -> PaneView<'a> {
    PaneView {
        grid,
        rect,
        scroll_offset,
        is_active,
        show_cursor: true,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: m,
    }
}

fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Preedit {
    Preedit {
        text: text.to_string(),
        cursor,
    }
}

fn rgb(c: Color) -> u32 {
    (0xFF << 24) | ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32)
}

fn px(buf: &[u32], x: u32, y: u32) -> u32 {
    buf[(y * W + x) as usize]
}

// ── preedit_area ─────────────────────────────────────────────────────────────

#[test]
fn area_follows_the_cursor_of_the_active_pane() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let idle = make_grid(20, 5);
    let mut active = make_grid(20, 5);
    active.cursor_col = 3;
    active.cursor_row = 2;
    let panes = [
        view(&idle, &m, [0, 22, 200, 150], false, 0),
        view(&active, &m, [200, 22, 200, 150], true, 0),
    ];
    let (rect, metrics) = preedit_area(&panes, true, 4, 2).expect("area");
    assert_eq!(
        rect,
        [
            200 + 4 + 3 * m.cell_width,
            22 + 4 + 2 * m.cell_height,
            2 * m.cell_width,
            m.cell_height
        ]
    );
    assert_eq!(metrics.cell_width, m.cell_width);
}

#[test]
fn area_moves_to_the_bottom_row_outside_insert_mode_or_when_scrolled() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let mut grid = make_grid(20, 5);
    grid.cursor_col = 3;
    grid.cursor_row = 1;
    let bottom = [4, 22 + 4 + 4 * m.cell_height, m.cell_width, m.cell_height];

    let panes = [view(&grid, &m, [0, 22, 300, 170], true, 0)];
    assert_eq!(preedit_area(&panes, false, 4, 1).map(|a| a.0), Some(bottom));

    let scrolled = [view(&grid, &m, [0, 22, 300, 170], true, 7)];
    assert_eq!(
        preedit_area(&scrolled, true, 4, 1).map(|a| a.0),
        Some(bottom)
    );
}

#[test]
fn area_is_none_without_an_active_pane() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let grid = make_grid(20, 5);
    let panes = [view(&grid, &m, [0, 22, 300, 170], false, 0)];
    assert!(preedit_area(&panes, true, 4, 1).is_none());
    assert!(preedit_area(&[], true, 4, 1).is_none());
}

// ── visible_tail ─────────────────────────────────────────────────────────────

#[test]
fn visible_tail_keeps_everything_that_fits() {
    assert_eq!(visible_tail("abc", 5), ("abc", 0));
    assert_eq!(visible_tail("", 5), ("", 0));
}

#[test]
fn visible_tail_drops_the_front_and_counts_wide_cells() {
    assert_eq!(visible_tail("abcdef", 2), ("ef", 4));
    // 3 cells fit one wide character (2) but not two (4).
    assert_eq!(visible_tail("日本語", 3), ("語", 4));
    assert_eq!(visible_tail("abc", 0), ("", 3));
}

// ── draw_preedit ─────────────────────────────────────────────────────────────

#[test]
fn draw_preedit_draws_text_underline_and_background() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let theme = default_theme();
    let sentinel = 0xFF12_3456u32;
    let mut buf = vec![sentinel; (W * H) as usize];
    let rect = [40, 60, 6 * m.cell_width, m.cell_height];
    r.draw_preedit(&mut buf, W, H, rect, &preedit("nihon", None), &m, &theme);

    let (fg, bg) = (rgb(theme.foreground), rgb(theme.background));
    let [x, y, w, h] = rect;
    // Underline: the bottom pixel row is the foreground colour across the rect.
    for dx in 0..w {
        assert_eq!(px(&buf, x + dx, y + h - 1), fg, "underline at dx={dx}");
    }
    // Inside the rect nothing of what was there before is left.
    let inside: Vec<u32> = (0..h)
        .flat_map(|dy| (0..w).map(move |dx| (dx, dy)))
        .map(|(dx, dy)| px(&buf, x + dx, y + dy))
        .collect();
    assert!(inside.iter().all(|&p| p != sentinel));
    assert!(inside.contains(&bg), "background filled");
    // Glyph pixels: above the underline there are pixels that are not background.
    let line = (h / 12).max(1);
    let glyph_pixels = (0..h - line)
        .flat_map(|dy| (0..w).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| px(&buf, x + dx, y + dy) != bg)
        .count();
    assert!(glyph_pixels > 0, "preedit text is drawn");
    // Outside the rect the buffer is untouched.
    assert_eq!(px(&buf, x - 1, y), sentinel);
    assert_eq!(px(&buf, x + w, y), sentinel);
    assert_eq!(px(&buf, x, y - 1), sentinel);
    assert_eq!(px(&buf, x, y + h), sentinel);
}

#[test]
fn draw_preedit_text_differs_from_an_empty_composition() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let theme = default_theme();
    let rect = [0, 0, 4 * m.cell_width, m.cell_height];
    let mut with_text = vec![0u32; (W * H) as usize];
    let mut blank = vec![0u32; (W * H) as usize];
    r.draw_preedit(&mut with_text, W, H, rect, &preedit("ab", None), &m, &theme);
    r.draw_preedit(&mut blank, W, H, rect, &preedit("", None), &m, &theme);
    assert_ne!(with_text, blank);
}

#[test]
fn draw_preedit_draws_a_caret_at_the_input_method_cursor() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let theme = default_theme();
    let rect = [10, 10, 4 * m.cell_width, m.cell_height];
    let mut buf = vec![0u32; (W * H) as usize];
    // Cursor after the second character.
    r.draw_preedit(
        &mut buf,
        W,
        H,
        rect,
        &preedit("abc", Some((2, 2))),
        &m,
        &theme,
    );
    let caret_x = 10 + 2 * m.cell_width;
    assert_eq!(px(&buf, caret_x, 10), rgb(theme.cursor));
    assert_eq!(px(&buf, caret_x, 10 + m.cell_height - 1), rgb(theme.cursor));
}

#[test]
fn draw_preedit_is_clipped_to_the_buffer() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let theme = default_theme();
    let mut buf = vec![0u32; (W * H) as usize];
    // Starts near the right edge and runs past it: the next row's start stays clean.
    let rect = [W - 5, 20, 10 * m.cell_width, m.cell_height];
    r.draw_preedit(&mut buf, W, H, rect, &preedit("日本語", None), &m, &theme);
    for dy in 0..m.cell_height + 2 {
        assert_eq!(px(&buf, 0, 20 + dy), 0, "row {dy} wrapped");
    }
    // Entirely outside: nothing is written and nothing panics.
    let mut clean = vec![0u32; (W * H) as usize];
    r.draw_preedit(
        &mut clean,
        W,
        H,
        [W, 0, 50, 20],
        &preedit("a", None),
        &m,
        &theme,
    );
    r.draw_preedit(
        &mut clean,
        W,
        H,
        [0, H, 50, 20],
        &preedit("a", None),
        &m,
        &theme,
    );
    r.draw_preedit(
        &mut clean,
        W,
        H,
        [0, 0, 0, 0],
        &preedit("a", None),
        &m,
        &theme,
    );
    assert!(clean.iter().all(|&p| p == 0));
}
