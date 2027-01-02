use super::cursor_cell;
use crate::InputMode;
use crate::dpi::Physical;
use crate::renderer::text::{FontMetrics, PaneView, Renderer};
use crate::terminal::Grid;
use crate::terminal::grid::{Color, CursorShape, GridColors, ShellState};
use crate::theme::default_theme;
use crate::ui::tabs::TabMark;

const W: u32 = 400;
const H: u32 = 200;
/// Pane origin: below the tab bar, inside the pane padding.
const PANE_Y: u32 = 22;
const PAD: u32 = 4;

/// A family that is never installed, so the bundled font (which has
/// ligatures) is used on every machine.
fn make_renderer(ligatures: bool) -> Renderer {
    let mut r = Renderer::new("mmterm No Such Font Family", 16.0);
    r.ligatures = ligatures;
    r
}

fn make_grid(m: &FontMetrics, text: &str) -> Grid {
    let (cols, rows) = m.grid_size_for(W, H - 44);
    let mut grid = Grid::with_colors(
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
    );
    for c in text.chars() {
        grid.write_char(c);
    }
    grid
}

fn make_pane<'a>(grid: &'a Grid, m: &'a FontMetrics) -> PaneView<'a> {
    PaneView {
        grid,
        rect: [0, PANE_Y, W, H - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: m,
    }
}

fn draw(r: &mut Renderer, pane: PaneView<'_>, mode: &InputMode) -> Vec<u32> {
    let mut buf = vec![0u32; (W * H) as usize];
    let theme = default_theme();
    r.draw(
        &mut buf,
        W,
        H,
        &[pane],
        &[],
        mode,
        false,
        &[("t".to_string(), true, TabMark::None)],
        0,
        0,
        false,
        None,
        None,
        0.55,
        None,
        false,
        false,
        ShellState::Unknown,
        None,
        &theme,
        None,
        None,
        1.0,
    );
    buf
}

/// Draws `text` on the first row with ligatures off and on, after `setup`
/// adjusted the grid. Returns both frames and the metrics used.
fn frames(
    text: &str,
    mode: &InputMode,
    setup: impl Fn(&mut Grid),
) -> (Vec<u32>, Vec<u32>, FontMetrics) {
    let mut off = make_renderer(false);
    let mut on = make_renderer(true);
    let m = off.make_metrics(Physical(16.0));
    let mut grid = make_grid(&m, text);
    setup(&mut grid);
    let plain = draw(&mut off, make_pane(&grid, &m), mode);
    let joined = draw(&mut on, make_pane(&grid, &m), mode);
    (plain, joined, m)
}

/// Columns of the first row whose pixels differ between the two frames, and
/// whether any pixel outside the first row's cells differs.
fn changed_cols(a: &[u32], b: &[u32], m: &FontMetrics) -> (Vec<usize>, bool) {
    let mut cols = Vec::new();
    let mut outside = false;
    for (i, (pa, pb)) in a.iter().zip(b).enumerate() {
        if pa == pb {
            continue;
        }
        let (x, y) = (i as u32 % W, i as u32 / W);
        let in_row = x >= PAD && (PANE_Y + PAD..PANE_Y + PAD + m.cell_height).contains(&y);
        if !in_row {
            outside = true;
            continue;
        }
        let col = ((x - PAD) / m.cell_width) as usize;
        if !cols.contains(&col) {
            cols.push(col);
        }
    }
    cols.sort_unstable();
    (cols, outside)
}

// ── cursor_cell ──────────────────────────────────────────────────────────────

fn visual(cur_col: usize, cur_row: usize) -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col,
        cur_row,
        anchored: false,
        linewise: false,
    }
}

#[test]
fn cursor_cell_is_the_grid_cursor_at_live_view() {
    assert_eq!(
        cursor_cell(true, 0, &InputMode::Insert, (3, 2)),
        Some((3, 2))
    );
    assert_eq!(
        cursor_cell(true, 0, &InputMode::Normal, (3, 2)),
        Some((3, 2))
    );
}

#[test]
fn cursor_cell_is_none_when_scrolled_back() {
    assert_eq!(cursor_cell(true, 5, &InputMode::Insert, (3, 2)), None);
}

#[test]
fn cursor_cell_is_none_in_an_inactive_pane() {
    assert_eq!(cursor_cell(false, 0, &InputMode::Insert, (3, 2)), None);
    assert_eq!(cursor_cell(false, 0, &visual(1, 1), (3, 2)), None);
}

#[test]
fn cursor_cell_follows_the_visual_cursor_even_when_scrolled() {
    assert_eq!(cursor_cell(true, 0, &visual(7, 4), (3, 2)), Some((7, 4)));
    assert_eq!(cursor_cell(true, 9, &visual(7, 4), (3, 2)), Some((7, 4)));
}

// ── drawing ──────────────────────────────────────────────────────────────────

#[test]
fn ligature_changes_only_the_cells_of_its_run() {
    let (plain, joined, m) = frames("a -> b", &InputMode::Insert, |_| {});
    let (cols, outside) = changed_cols(&plain, &joined, &m);
    assert_eq!(cols, vec![2, 3], "only the two cells of `->` are redrawn");
    assert!(!outside, "nothing outside the row changes");
}

#[test]
fn option_off_draws_plain_characters() {
    let mut a = make_renderer(false);
    let mut b = make_renderer(false);
    let m = a.make_metrics(Physical(16.0));
    let grid = make_grid(&m, "a -> b != c");
    let first = draw(&mut a, make_pane(&grid, &m), &InputMode::Insert);
    let second = draw(&mut b, make_pane(&grid, &m), &InputMode::Insert);
    assert_eq!(first, second);
}

#[test]
fn text_without_ligatures_is_drawn_the_same() {
    let (plain, joined, _) = frames("f(x); [a] {b} a-b", &InputMode::Insert, |_| {});
    assert_eq!(plain, joined);
}

#[test]
fn several_ligatures_on_a_row_are_all_drawn() {
    let (plain, joined, m) = frames("a != b => c", &InputMode::Insert, |_| {});
    let (cols, outside) = changed_cols(&plain, &joined, &m);
    assert_eq!(cols, vec![2, 3, 7, 8]);
    assert!(!outside);
}

#[test]
fn cursor_inside_the_sequence_keeps_it_plain() {
    for cursor_col in [2, 3] {
        let (plain, joined, _) = frames("a -> b", &InputMode::Insert, |g| {
            g.cursor_col = cursor_col;
            g.cursor_row = 0;
        });
        assert_eq!(plain, joined, "cursor on column {cursor_col}");
    }
}

#[test]
fn cursor_next_to_the_sequence_does_not_break_it() {
    let (plain, joined, m) = frames("a -> b", &InputMode::Insert, |g| {
        g.cursor_col = 4;
        g.cursor_row = 0;
    });
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
}

#[test]
fn cursor_splits_a_longer_sequence_into_what_is_left() {
    // The cursor sits on the third `=` of `===`: the first two still join as `==`.
    let (plain, joined, m) = frames("a === b", &InputMode::Insert, |g| {
        g.cursor_col = 4;
        g.cursor_row = 0;
    });
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
}

#[test]
fn different_foreground_colors_are_not_joined() {
    let (plain, joined, _) = frames("a -> b", &InputMode::Insert, |g| {
        g.cell_mut(3, 0).fg = Color::rgb(255, 0, 0);
    });
    assert_eq!(plain, joined);
}

#[test]
fn different_background_colors_are_not_joined() {
    let (plain, joined, _) = frames("a -> b", &InputMode::Insert, |g| {
        g.cell_mut(2, 0).bg = Color::rgb(0, 0, 90);
    });
    assert_eq!(plain, joined);
}

#[test]
fn different_attributes_are_not_joined() {
    type Set = fn(&mut crate::terminal::grid::Cell);
    let setters: [(&str, Set); 7] = [
        ("bold", |c| c.bold = true),
        ("italic", |c| c.italic = true),
        ("dim", |c| c.dim = true),
        ("underline", |c| c.underline = true),
        ("strikethrough", |c| c.strikethrough = true),
        ("overline", |c| c.overline = true),
        ("reverse", |c| c.reverse = true),
    ];
    for (name, set) in setters {
        let (plain, joined, _) = frames("a -> b", &InputMode::Insert, |g| set(g.cell_mut(3, 0)));
        assert_eq!(plain, joined, "{name} on one cell only");
    }
}

#[test]
fn equal_attributes_are_joined_and_keep_their_decoration() {
    let (plain, joined, m) = frames("a -> b", &InputMode::Insert, |g| {
        for col in [2, 3] {
            let cell = g.cell_mut(col, 0);
            cell.bold = true;
            cell.underline = true;
            cell.fg = Color::rgb(0, 200, 0);
        }
    });
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
    // The underline row is still painted across both cells.
    let y = PANE_Y + PAD + m.cell_height - 2;
    for x in PAD + 2 * m.cell_width..PAD + 4 * m.cell_width {
        let px = joined[(y * W + x) as usize];
        assert_eq!(px & 0x00ff_ffff, 0x0000_c800, "underline at x={x}");
    }
}

#[test]
fn wide_cell_is_never_part_of_a_ligature() {
    let (plain, joined, _) = frames("a -> b", &InputMode::Insert, |g| {
        g.cell_mut(2, 0).wide = true;
    });
    assert_eq!(plain, joined);
}

#[test]
fn selection_edge_inside_the_sequence_keeps_it_plain() {
    // Selection from column 0 to the `-`: `>` is outside it.
    let mode = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 2,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    let (plain, joined, _) = frames("a -> b", &mode, |_| {});
    assert_eq!(plain, joined);
}

#[test]
fn fully_selected_sequence_is_joined() {
    // Selection from column 0 to the `b`; the visual cursor sits on column 5.
    let mode = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 5,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    let (plain, joined, m) = frames("a -> b", &mode, |_| {});
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
}

#[test]
fn search_match_edge_inside_the_sequence_keeps_it_plain() {
    let mut off = make_renderer(false);
    let mut on = make_renderer(true);
    let m = off.make_metrics(Physical(16.0));
    let grid = make_grid(&m, "a -> b");
    // A match covering `a -` only: abs_row 0 (no scrollback), columns 0..3.
    let matches = [(0usize, 0usize, 3usize)];
    let pane = |grid| PaneView {
        search_matches: &matches,
        search_current: Some(0),
        ..make_pane(grid, &m)
    };
    let plain = draw(&mut off, pane(&grid), &InputMode::Insert);
    let joined = draw(&mut on, pane(&grid), &InputMode::Insert);
    assert_eq!(plain, joined);
}

#[test]
fn blink_off_phase_draws_no_ligature() {
    // Blinking text is hidden in the off phase, ligatures included.
    let mut off = make_renderer(false);
    let mut on = make_renderer(true);
    let m = off.make_metrics(Physical(16.0));
    let mut grid = make_grid(&m, "a -> b");
    grid.cell_mut(2, 0).blink = true;
    grid.cell_mut(3, 0).blink = true;
    let pane = |grid| PaneView {
        blink_visible: false,
        ..make_pane(grid, &m)
    };
    let plain = draw(&mut off, pane(&grid), &InputMode::Insert);
    let joined = draw(&mut on, pane(&grid), &InputMode::Insert);
    assert_eq!(plain, joined);
}

#[test]
fn inactive_pane_draws_ligatures_dimmed() {
    let mut off = make_renderer(false);
    let mut on = make_renderer(true);
    let m = off.make_metrics(Physical(16.0));
    let grid = make_grid(&m, "a -> b");
    let pane = |grid| PaneView {
        is_active: false,
        ..make_pane(grid, &m)
    };
    let plain = draw(&mut off, pane(&grid), &InputMode::Insert);
    let joined = draw(&mut on, pane(&grid), &InputMode::Insert);
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
    // No pixel of the dimmed ligature is brighter than the dimmed text color.
    let limit = (255.0 * 0.55f32).ceil() as u32 + 1;
    let y0 = PANE_Y + PAD;
    for y in y0..y0 + m.cell_height {
        for x in PAD + 2 * m.cell_width..PAD + 4 * m.cell_width {
            let px = joined[(y * W + x) as usize];
            assert!((px >> 16) & 0xff <= limit, "pixel {px:#x} at {x},{y}");
        }
    }
}

#[test]
fn ligature_in_scrollback_is_drawn() {
    let mut off = make_renderer(false);
    let mut on = make_renderer(true);
    let m = off.make_metrics(Physical(16.0));
    let mut grid = make_grid(&m, "a -> b");
    let rows = grid.rows;
    grid.scroll_up(rows);
    assert!(grid.scrollback_len() >= rows);
    let pane = |grid| PaneView {
        scroll_offset: rows,
        ..make_pane(grid, &m)
    };
    let plain = draw(&mut off, pane(&grid), &InputMode::Insert);
    let joined = draw(&mut on, pane(&grid), &InputMode::Insert);
    assert_eq!(changed_cols(&plain, &joined, &m).0, vec![2, 3]);
}

#[test]
fn sequence_at_the_right_edge_does_not_write_outside_the_buffer() {
    let mut on = make_renderer(true);
    let m = on.make_metrics(Physical(16.0));
    let (cols, _) = m.grid_size_for(W, H - 44);
    let text = format!("{}->", " ".repeat(cols - 2));
    let grid = make_grid(&m, &text);
    let frame = draw(&mut on, make_pane(&grid, &m), &InputMode::Insert);
    assert_eq!(frame.len(), (W * H) as usize);
}

#[test]
fn glyph_cache_reuses_shaped_runs_and_indexed_glyphs() {
    let mut r = make_renderer(true);
    let first = r.glyphs.ligature("->", false, false).expect("joined");
    let second = r.glyphs.ligature("->", false, false).expect("joined");
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert!(r.glyphs.ligature("()", false, false).is_none());

    let crate::renderer::ligature::CellGlyph::Glyph(id) = first[1] else {
        panic!("second cell of -> carries the ligature glyph");
    };
    let glyph = r.glyphs.get_indexed(id, 16.0, false, false);
    assert!(glyph.info.width > 0 && glyph.info.height > 0);
    assert!(!glyph.info.color);
    // The arrow is anchored at the `>` cell and reaches back over the `-` cell.
    assert!(glyph.xmin < 0, "xmin {}", glyph.xmin);
}
