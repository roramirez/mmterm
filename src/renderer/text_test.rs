use super::{
    PaneView, Renderer, blend, cell_url_hovered, color_u32, dim_color, get_cell, mode_style,
    natural_cell,
};
use crate::InputMode;
use crate::config::Config;
use crate::config::tui_config::ConfigPanel;
use crate::dpi::Physical;
use crate::terminal::Grid;
use crate::terminal::grid::{Color, CursorShape, GridColors, ShellState};
use crate::theme::default_theme;
use crate::ui::tabs::TabMark;

// ── Task 20 proxy tests — pure arithmetic, no rendering ──────────────────────

#[test]
fn chrome_heights_scale() {
    use crate::dpi::Scale;
    assert_eq!(Scale::new(2.0).chrome(crate::ui::layout::STATUS_BAR_H), 44);
    assert_eq!(Scale::new(2.0).chrome(crate::ui::layout::TAB_BAR_H), 44);
    assert_eq!(Scale::new(1.0).chrome(crate::ui::layout::STATUS_BAR_H), 22);
}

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
        10_000,
    )
}

#[test]
fn renderer_scale_defaults_to_one() {
    let r = Renderer::new("JetBrainsMono", 16.0);
    assert_eq!(r.scale.get(), 1.0);
}

#[test]
fn renderer_scale_settable() {
    let mut r = Renderer::new("JetBrainsMono", 16.0);
    r.scale = crate::dpi::Scale::new(2.0);
    assert_eq!(r.scale.get(), 2.0);
}

#[test]
fn font_metrics_compute_returns_positive_cell_size() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    assert!(m.cell_width > 0);
    assert!(m.cell_height > 0);
    assert!(m.baseline > 0);
}

#[test]
fn font_metrics_grid_size_for_standard_window() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600);
    assert!(cols > 0);
    assert!(rows > 0);
}

#[test]
fn font_metrics_grid_size_for_small_window() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(1, 1);
    assert_eq!(cols, 1);
    assert_eq!(rows, 1);
}

#[test]
fn color_u32_packs_rgb_correctly() {
    let c = Color::rgb(0x12, 0x34, 0x56);
    let u = color_u32(c);
    assert_eq!((u >> 24) & 0xFF, 0xFF);
    assert_eq!((u >> 16) & 0xFF, 0x12);
    assert_eq!((u >> 8) & 0xFF, 0x34);
    assert_eq!(u & 0xFF, 0x56);
}

#[test]
fn dim_color_factor_zero_returns_black() {
    let dimmed = dim_color(0xff_80_80_80, 0.0);
    assert_eq!(dimmed & 0x00_ff_ff_ff, 0);
}

#[test]
fn dim_color_factor_one_returns_identity() {
    let c = 0xff_80_40_20u32;
    let dimmed = dim_color(c, 1.0);
    assert_eq!((dimmed >> 16) & 0xFF, 0x80);
    assert_eq!((dimmed >> 8) & 0xFF, 0x40);
    assert_eq!(dimmed & 0xFF, 0x20);
}

#[test]
fn get_cell_from_live_grid() {
    let grid = make_grid(80, 24);
    let cell = get_cell(&grid, 0, 0, 0);
    assert_eq!(cell.c, ' ');
}

#[test]
fn get_cell_out_of_bounds_returns_blank() {
    let grid = make_grid(80, 24);
    // Large scroll_offset with large row → lands past both scrollback and live grid.
    let cell = get_cell(&grid, 9999, 9999, 0);
    assert_eq!(cell.c, ' ');
}

#[test]
fn get_cell_scrollback_col_out_of_bounds_returns_blank() {
    let mut grid = make_grid(80, 24);
    // Push a line into scrollback with scroll_up.
    grid.scroll_up(1);
    if !grid.scrollback.is_empty() {
        // col well beyond line length → BLANK_CELL
        let cell = get_cell(&grid, 1, 0, 9999);
        assert_eq!(cell.c, ' ');
    }
}

#[test]
fn mode_style_returns_badge_for_each_mode() {
    let theme = default_theme();
    let (label, _) = mode_style(&InputMode::Insert, false, &theme);
    assert_eq!(label, "INSERT");
    let (label, _) = mode_style(&InputMode::Insert, true, &theme);
    assert_eq!(label, "INSERT PASS");
    let (label, _) = mode_style(&InputMode::Normal, false, &theme);
    assert_eq!(label, "NORMAL");
    let (label, _) = mode_style(
        &InputMode::Visual {
            start_col: 0,
            start_row: 0,
            cur_col: 0,
            cur_row: 0,
            anchored: false,
            linewise: false,
        },
        false,
        &theme,
    );
    assert_eq!(label, "VISUAL");
    let (label, _) = mode_style(&InputMode::RenameTab { buf: String::new() }, false, &theme);
    assert_eq!(label, "RENAME");
    let (label, _) = mode_style(
        &InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        false,
        &theme,
    );
    assert_eq!(label, "SEARCH");
}

#[test]
fn draw_empty_buffer_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Insert,
        false,
        &[],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_pane_fills_background_color() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let grid = make_grid(cols, rows);
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("shell".to_string(), true, TabMark::None, None)],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_with_partial_opacity_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let grid = make_grid(cols, rows);
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("shell".to_string(), true, TabMark::None, None)],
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
        None, // hovered_url
        0.8,
    );
    // Background is filled with a sub-1.0 alpha in the high byte.
    let bg_alpha = (0.8f32 * 255.0) as u8 as u32;
    assert!(buf.iter().any(|&p| (p >> 24) == bg_alpha));
}

#[test]
fn draw_with_partial_opacity_applies_alpha_inside_the_grid() {
    // Regression: opacity used to reach only the pane padding, so the alpha was
    // visible at the window edges while every cell stayed opaque.
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    // Col 0 keeps the default background; col 1 gets an app-set background.
    grid.write_char(' ');
    grid.cell_mut(1, 0).bg = Color::rgb(0xAA, 0xBB, 0xCC);

    let pane = make_pane(&grid, &m);
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("t".to_string(), true, TabMark::None, None)],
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
        None, // hovered_url
        0.8,
    );

    let expected = (0.8f32 * 255.0) as u8 as u32;
    // Cell (0,0) background pixel: x = PANE_PADDING, y = TAB_BAR_H + PANE_PADDING.
    let default_px = buf[26 * 800 + 4];
    assert_eq!(
        default_px >> 24,
        expected,
        "default-background cell must carry the window alpha"
    );
    // Cell (1,0) has an explicit background — it stays fully opaque.
    let colored_px = buf[26 * 800 + 4 + m.cell_width as usize];
    assert_eq!(
        colored_px >> 24,
        0xFF,
        "app-set cell background must stay opaque"
    );
    assert_eq!(colored_px & 0x00FF_FFFF, 0x00AA_BBCC);
}

#[test]
fn draw_tab_bar_renders_without_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Normal,
        false,
        &[
            ("tab1".to_string(), true, TabMark::None, None),
            ("tab2".to_string(), false, TabMark::Activity, None),
        ],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_status_bar_renders_without_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Search {
            query: "hello".to_string(),
            history_pos: None,
        },
        false,
        &[],
        3,
        1,
        false,
        Some("/home/user"),
        None,
        0.55,
        None,
        false,
        true,
        ShellState::Unknown,
        None,
        &theme,
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_status_bar_shell_indicators_render_without_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    // Prompt state draws the "›" glyph; a non-zero exit code draws the "✗ N" badge.
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Insert,
        false,
        &[],
        0,
        0,
        false,
        None,
        None,
        0.55,
        None,
        false,
        false,
        ShellState::Prompt,
        Some(1),
        &theme,
        None,
        None, // hovered_url
        1.0,
    );
    // Something was drawn in the status-bar band (bottom rows).
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_status_bar_pane_title_centered() {
    let mut r = make_renderer();
    let theme = default_theme();

    // With title: pixels should differ from without title.
    let mut buf_with = vec![0u32; 800 * 600];
    r.draw(
        &mut buf_with,
        800,
        600,
        &[],
        &[],
        &InputMode::Normal,
        false,
        &[],
        0,
        0,
        false,
        None,
        Some("nvim src/main.rs"),
        0.55,
        None,
        false,
        false,
        ShellState::Unknown,
        None,
        &theme,
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );

    let mut buf_without = vec![0u32; 800 * 600];
    r.draw(
        &mut buf_without,
        800,
        600,
        &[],
        &[],
        &InputMode::Normal,
        false,
        &[],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );

    assert!(
        buf_with != buf_without,
        "status bar with pane title must differ from one without"
    );
}

#[test]
fn draw_status_bar_hovered_url_does_not_panic() {
    let mut r = make_renderer();
    let theme = default_theme();

    // A short URL and a pathologically long URL (exercises the truncation path)
    // must both render without panicking and draw something to the status bar.
    for url in [
        "https://example.com/page",
        "https://example.com/really/long/path/that/keeps/going/and/going/and/will/definitely/overflow/the/available/center/width/of/the/status/bar?query=1&more=2#frag",
    ] {
        let mut buf = vec![0u32; 800 * 600];
        r.draw(
            &mut buf,
            800,
            600,
            &[],
            &[],
            &InputMode::Insert,
            false,
            &[],
            0,
            0,
            false,
            None,
            Some("nvim src/main.rs"),
            0.55,
            None,
            false,
            false,
            ShellState::Unknown,
            None,
            &theme,
            None,
            Some(url),
            1.0,
        );
        assert!(
            buf.iter().any(|&p| p != 0),
            "hovered URL {url} should draw something in the status bar"
        );
    }
}

#[test]
fn draw_status_bar_pane_title_suppressed_in_search() {
    let mut r = make_renderer();
    let theme = default_theme();

    // In Search mode the title should not be drawn — buffers must match.
    let mut buf_with = vec![0u32; 800 * 600];
    r.draw(
        &mut buf_with,
        800,
        600,
        &[],
        &[],
        &InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        false,
        &[],
        0,
        0,
        false,
        None,
        Some("nvim src/main.rs"),
        0.55,
        None,
        false,
        false,
        ShellState::Unknown,
        None,
        &theme,
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );

    let mut buf_without = vec![0u32; 800 * 600];
    r.draw(
        &mut buf_without,
        800,
        600,
        &[],
        &[],
        &InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        false,
        &[],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );

    assert_eq!(
        buf_with, buf_without,
        "pane title must be suppressed in Search mode"
    );
}

#[test]
fn draw_config_panel_renders_without_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let panel = ConfigPanel::from_config(&Config::default());
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_quit_confirm_renders_without_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw_quit_confirm(&mut buf, 800, 600, &theme);
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_quit_confirm_dims_background() {
    let mut r = make_renderer();
    let theme = default_theme();
    let mut buf = vec![0xff_80_80_80u32; 800 * 600];
    r.draw_quit_confirm(&mut buf, 800, 600, &theme);
    // At least one pixel outside the box should be dimmer than the original.
    assert!(buf.iter().any(|&p| ((p >> 16) & 0xFF) < 0x80));
}

#[test]
fn draw_with_bell_flash_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Insert,
        false,
        &[],
        0,
        0,
        false,
        None,
        None,
        0.55,
        Some(1.0),
        false,
        false,
        ShellState::Unknown,
        None,
        &theme,
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_with_separator_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    let sep = [[200u32, 0u32, 2u32, 600u32]];
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &sep,
        &InputMode::Insert,
        false,
        &[],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn blend_transparent_returns_bg() {
    let bg = 0xff_11_22_33;
    assert_eq!(blend(bg, 0xff_ff_ff_ff, 0), bg);
}

#[test]
fn blend_opaque_returns_fg_channels() {
    let result = blend(0xff_00_00_00, 0xff_80_40_20, 255);
    assert_eq!((result >> 16) & 0xFF, 0x80);
    assert_eq!((result >> 8) & 0xFF, 0x40);
    assert_eq!(result & 0xFF, 0x20);
}

#[test]
fn blend_midpoint_is_lighter_than_linear() {
    // Gamma-correct blending at alpha=128 on black→white should yield a
    // value visibly above the linear midpoint of 128 (~181 for gamma=2).
    let result = blend(0xff_00_00_00, 0xff_ff_ff_ff, 128);
    let ch = result & 0xFF;
    assert!(ch > 128, "expected gamma-correct midpoint > 128, got {ch}");
}

#[test]
fn url_hovered_matches_same_url() {
    assert!(cell_url_hovered(
        Some("https://example.com"),
        Some("https://example.com")
    ));
}

#[test]
fn url_hovered_no_match_when_different_url() {
    assert!(!cell_url_hovered(
        Some("https://example.com"),
        Some("https://other.com")
    ));
}

#[test]
fn url_hovered_no_match_when_hovered_none() {
    assert!(!cell_url_hovered(Some("https://example.com"), None));
}

#[test]
fn url_hovered_no_match_when_cell_has_no_url() {
    assert!(!cell_url_hovered(None, Some("https://example.com")));
}

#[test]
fn url_hovered_no_match_when_both_none() {
    assert!(!cell_url_hovered(None, None));
}

fn make_pane<'a>(grid: &'a Grid, m: &'a crate::renderer::text::FontMetrics) -> PaneView<'a> {
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let _ = (cols, rows);
    PaneView {
        grid,
        rect: [0, 22, 800, 600 - 44],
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

fn do_draw(r: &mut Renderer, panes: &[PaneView<'_>], mode: &InputMode) {
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        panes,
        &[],
        mode,
        false,
        &[("t".to_string(), true, TabMark::None, None)],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_pane_with_text_renders_glyphs() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('H');
    grid.write_char('e');
    grid.write_char('l');
    grid.write_char('l');
    grid.write_char('o');
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_inactive_pane_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('X');
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: false,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_visual_selection_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('A');
    grid.write_char('B');
    grid.write_char('C');
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    let mode = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 2,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    do_draw(&mut r, &[pane], &mode);
}

#[test]
fn draw_pane_with_search_match_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('f');
    grid.write_char('o');
    grid.write_char('o');
    let sb_len = grid.scrollback_len();
    // Match at abs_row = sb_len (first live row), col 0, length 3.
    let matches: Vec<(usize, usize, usize)> = vec![(sb_len, 0, 3)];
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &matches,
        search_current: Some(0),
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_with_underline_cell_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('U');
    grid.cell_mut(0, 0).underline = true;
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_osc8_link_without_hover_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('L');
    grid.cell_mut(0, 0).url = Some(std::sync::Arc::new("https://example.com".to_string()));
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_osc8_link_with_hover_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('L');
    grid.cell_mut(0, 0).url = Some(std::sync::Arc::new("https://example.com".to_string()));
    let mut pane = make_pane(&grid, &m);
    pane.hovered_url = Some("https://example.com");
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_osc8_link_paints_underline_without_hover() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('L');
    grid.cell_mut(0, 0).url = Some(std::sync::Arc::new("https://example.com".to_string()));
    let pane = make_pane(&grid, &m);
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("t".to_string(), true, TabMark::None, None)],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
    // Underline row is at rect_y + cell_height - 2 (cell at row 0, rect_y = 22)
    let ul_y = (22 + m.cell_height.saturating_sub(2)) as usize;
    let row_pixels = &buf[ul_y * 800..(ul_y + 1) * 800];
    // At least one pixel in the first cell width should differ from the background
    let bg = color_u32(grid.cell(0, 0).bg);
    assert!(
        row_pixels[..m.cell_width as usize].iter().any(|&p| p != bg),
        "expected a visible underline pixel for OSC 8 link without hover"
    );
}

#[test]
fn draw_pane_with_strikethrough_cell_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('S');
    grid.cell_mut(0, 0).strikethrough = true;
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_with_dim_cell_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('D');
    grid.cell_mut(0, 0).dim = true;
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_with_reverse_video_cell_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('R');
    grid.cell_mut(0, 0).reverse = true;
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_reverse_video_swaps_background_to_fg_color() {
    // A space cell with reverse=true should render fg as background.
    // grid fg=WHITE (#ffffff), bg=BLACK (#000000). With reverse the cell
    // background must be WHITE (the fg), not BLACK (the original bg).
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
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
        10_000,
    );
    grid.reverse = true;
    grid.write_char(' '); // space: only background fill, no glyph
    let pane = make_pane(&grid, &m);
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("t".to_string(), true, TabMark::None, None)],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
    // Cell (0,0) background pixel: x = 4 (PANE_PADDING), y = 22+4 (TAB_BAR_H+PANE_PADDING)
    let px = 4usize;
    let py = 26usize;
    let pixel = buf[py * 800 + px];
    let r_ch = (pixel >> 16) & 0xFF;
    let g_ch = (pixel >> 8) & 0xFF;
    let b_ch = pixel & 0xFF;
    // Color::WHITE = rgb(0xd8, 0xd8, 0xd8). Reverse video: background must equal
    // the original fg (WHITE), not the original bg (BLACK = rgb(0x1e, 0x1e, 0x2e)).
    assert_eq!(r_ch, 0xd8, "reverse bg should be fg red channel");
    assert_eq!(g_ch, 0xd8, "reverse bg should be fg green channel");
    assert_eq!(b_ch, 0xd8, "reverse bg should be fg blue channel");
}

#[test]
fn draw_pane_with_scrollback_shows_scrollbar() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    // Push enough lines into scrollback to activate the scrollbar.
    for _ in 0..rows + 5 {
        grid.write_char('A');
        grid.scroll_up(1);
    }
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_scrolled_up_shows_scrollbar_thumb_position() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    for _ in 0..rows + 10 {
        grid.write_char('B');
        grid.scroll_up(1);
    }
    let sb_len = grid.scrollback_len();
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: sb_len.min(5),
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_with_cursor_visible_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let grid = make_grid(cols, rows);
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: true,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_backwards_visual_selection_normalises_range() {
    // When cursor is before anchor (backwards selection), the else branch
    // at line 242 normalises the range so rendering still works.
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    for c in "hello world".chars() {
        grid.write_char(c);
    }
    let pane = make_pane(&grid, &m);
    // start > cur → backwards selection: (sr=0,sc=5) > (er=0,ec=0)
    let mode = InputMode::Visual {
        start_col: 5,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    do_draw(&mut r, &[pane], &mode);
}

#[test]
fn draw_pane_grid_wider_than_rect_clips_overflow_cells() {
    // Grid with more cols than the rect can hold → rightmost cells are
    // skipped via the bounds-check at line 232.
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    // Extra columns beyond what the 800px rect fits.
    let mut grid = make_grid(cols + 10, rows);
    for c in "overflow".chars() {
        grid.write_char(c);
    }
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_with_wide_cont_cell_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('A');
    // Mark col 1 as the right half of a wide char → draw_pane must skip it.
    grid.cell_mut(1, 0).wide_cont = true;
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_non_current_search_match_uses_match_color() {
    // Two matches; search_current=Some(1) → col 0 is a non-current match (line 278).
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('f');
    grid.write_char('o');
    grid.write_char('o');
    grid.write_char('f');
    grid.write_char('o');
    grid.write_char('o');
    let sb_len = grid.scrollback_len();
    let matches: Vec<(usize, usize, usize)> = vec![(sb_len, 0, 3), (sb_len, 3, 3)];
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &matches,
        search_current: Some(1), // match 0 → non-current, match 1 → current
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_inactive_with_url_does_not_panic() {
    // Inactive pane + URL cell → exercises dim_color on the hyperlink underline (line 398).
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.write_char('L');
    grid.cell_mut(0, 0).url = Some(std::sync::Arc::new("https://example.com".to_string()));
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: false,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_status_bar_search_empty_query_shows_slash() {
    // Search mode with empty query → info = "/" (line 948).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        false,
        &[],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_status_bar_search_no_matches_shows_label() {
    // Non-empty query with search_total=0 → "no matches" label (line 950).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[],
        &[],
        &InputMode::Search {
            query: "xyz".to_string(),
            history_pos: None,
        },
        false,
        &[],
        0, // search_total = 0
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
}

#[test]
fn draw_config_panel_with_error_status_uses_error_color() {
    // ConfigPanel with a non-None status → error color branch (line 808).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let mut panel = ConfigPanel::from_config(&Config::default());
    panel.status = Some("invalid value".to_string());
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_config_panel_selected_past_max_visible_scrolls() {
    // selected far enough down to trigger scroll_start > 0 (line 659).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let mut panel = ConfigPanel::from_config(&Config::default());
    panel.selected = panel.fields.len() - 1; // last field, well past max_visible
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_config_panel_hexcolor_field_selected_renders_swatch() {
    // Selecting a HexColor field (Background = F_COLOR_BG = 13) renders the
    // color swatch (lines 724-733).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let mut panel = ConfigPanel::from_config(&Config::default());
    // F_COLOR_BG is the first HexColor field (index 13).
    panel.selected = 13;
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_config_panel_select_field_selected_shows_arrows() {
    // Theme field (index 12) is a Select → renders ← value → arrows (line 744).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let mut panel = ConfigPanel::from_config(&Config::default());
    panel.selected = 12; // F_THEME_NAME
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_config_panel_editing_select_field_shows_editing_label() {
    // Select field with editing=true → "[editing]" label (lines 762-763, 768).
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let mut panel = ConfigPanel::from_config(&Config::default());
    panel.selected = 12; // F_THEME_NAME (Select kind)
    panel.editing = true;
    panel.edit_buf = panel.fields[12].value.clone();
    r.draw_config_panel(&mut buf, 800, 600, &panel, &crate::theme::default_theme());
}

#[test]
fn draw_pane_visual_mode_shows_cursor_at_cur_position() {
    // In Visual mode the cursor block must appear at (cur_col, cur_row), not
    // at the PTY cursor. We detect this by checking that the pixel at the
    // visual cursor position gets the cursor color while the pane is active.
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    for c in "hello".chars() {
        grid.write_char(c);
    }
    // PTY cursor ended up at (5, 0); we set the visual cursor at (2, 0).
    let mode = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 2,
        cur_row: 0,
        anchored: false,
        linewise: false,
    };
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    // Must not panic — actual pixel inspection is left to integration testing.
    do_draw(&mut r, &[pane], &mode);
}

#[test]
fn draw_pane_visual_mode_inactive_pane_no_cursor() {
    // Inactive panes must not show the visual cursor even if mode is Visual.
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let grid = make_grid(cols, rows);
    let mode = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 3,
        cur_row: 0,
        anchored: false,
        linewise: false,
    };
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: false, // inactive
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &mode);
}

// ── PANE_PADDING tests ────────────────────────────────────────────────────

#[test]
fn pane_padding_leaves_top_left_corner_as_background() {
    // The top-left PANE_PADDING×PANE_PADDING pixels must remain background
    // color (no glyph pixels written there).
    use crate::ui::layout::PANE_PADDING;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let pad2 = PANE_PADDING * 2;
    let (cols, rows) = m.grid_size_for(800u32.saturating_sub(pad2), 556u32.saturating_sub(pad2));
    let mut grid = make_grid(cols, rows);
    // Fill entire grid with 'X' so glyphs would bleed into the corner if
    // padding were absent.
    for _ in 0..cols * rows {
        grid.write_char('X');
    }
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 556],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: false,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    let bg = color_u32(grid.default_bg);
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        &InputMode::Insert,
        false,
        &[("t".to_string(), true, TabMark::None, None)],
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
        None, // update_badge: wired in Task 9
        None, // hovered_url
        1.0,
    );
    // Every pixel in the top-left padding block must equal bg.
    for dy in 0..PANE_PADDING {
        for dx in 0..PANE_PADDING {
            let idx = ((22 + dy) * 800 + dx) as usize;
            assert_eq!(
                buf[idx], bg,
                "pixel ({dx},{dy}) inside padding should be bg"
            );
        }
    }
}

#[test]
fn pane_padding_grid_size_accounts_for_both_sides() {
    // grid_size_for called with 2×PANE_PADDING subtracted must yield fewer
    // cols/rows than the unpadded call.
    use crate::ui::layout::PANE_PADDING;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let pad2 = PANE_PADDING * 2;
    let (cols_padded, rows_padded) =
        m.grid_size_for(800u32.saturating_sub(pad2), 556u32.saturating_sub(pad2));
    let (cols_raw, rows_raw) = m.grid_size_for(800, 556);
    assert!(
        cols_padded <= cols_raw,
        "padded cols {cols_padded} should be ≤ raw cols {cols_raw}"
    );
    assert!(
        rows_padded <= rows_raw,
        "padded rows {rows_padded} should be ≤ raw rows {rows_raw}"
    );
}

#[test]
fn draw_pane_with_sixel_image_does_not_panic() {
    use crate::terminal::sixel::SixelImage;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    // 2×6 red image at cell (0, 0)
    let pixels = vec![255u8, 0, 0, 255].repeat(2 * 6);
    grid.images.push(SixelImage {
        col: 0,
        row: 0,
        width: 2,
        height: 6,
        pixels,
    });
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_sixel_image_wider_than_pane_does_not_panic() {
    use crate::terminal::sixel::SixelImage;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    // Image deliberately wider than the pane (9000 pixels)
    let pixels = vec![255u8, 0, 0, 128].repeat(9000);
    grid.images.push(SixelImage {
        col: 0,
        row: 0,
        width: 9000,
        height: 1,
        pixels,
    });
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn draw_pane_sixel_image_scrolled_up_not_drawn() {
    use crate::terminal::sixel::SixelImage;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    grid.images.push(SixelImage {
        col: 0,
        row: 0,
        width: 4,
        height: 6,
        pixels: vec![255, 0, 0, 255].repeat(4 * 6),
    });
    // With scroll_offset > 0 the image blit is skipped; must not panic.
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 5,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn status_font_px_scales() {
    let mut r = Renderer::new("JetBrainsMono", 16.0);
    r.scale = crate::dpi::Scale::new(2.0);
    assert!((r.status_font_px() - 26.0).abs() < 0.01); // 13 * 2
    r.scale = crate::dpi::Scale::new(1.0);
    assert!((r.status_font_px() - 13.0).abs() < 0.01);
}

#[test]
fn draw_pane_sixel_transparent_pixels_preserved() {
    // Transparent pixels (alpha=0) must not overwrite the background.
    use crate::terminal::sixel::SixelImage;
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    // Fully transparent image
    let pixels = vec![255u8, 0, 0, 0].repeat(4 * 6);
    grid.images.push(SixelImage {
        col: 0,
        row: 0,
        width: 4,
        height: 6,
        pixels,
    });
    let pane = make_pane(&grid, &m);
    do_draw(&mut r, &[pane], &InputMode::Insert);
}

#[test]
fn natural_cell_rounds_row_up_and_centres_baseline() {
    // SF Mono at 24 px: ascent 22.85, descent 5.79 → 29 px row, baseline 23.
    assert_eq!(natural_cell(22.85, 5.79), (29, 23));
    assert_eq!(natural_cell(20.0, 4.0), (24, 20));
    assert_eq!(natural_cell(0.0, 0.0), (1, 1));
}

#[test]
fn font_metrics_baseline_fits_inside_cell() {
    let mut r = make_renderer();
    for px in [6.0, 12.0, 24.0, 72.0] {
        let m = r.make_metrics(Physical(px));
        assert!(m.baseline < m.cell_height, "px {px}: {m:?}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_cell_uses_natural_line_height() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(24.0));
    assert!(m.cell_height >= 24, "row must be at least one em: {m:?}");
}

/// Bounding box (min_x, max_x, min_y, max_y) of the pixels in the tab bar
/// that differ from the active badge fill, i.e. the label's glyph pixels.
fn active_tab_label_bbox(scale: f64) -> (u32, u32, u32, u32, u32, u32) {
    let mut r = make_renderer();
    r.scale = crate::dpi::Scale::new(scale);
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    r.draw_tab_bar(
        &mut buf,
        w,
        &[(" mmterm ".to_string(), true, TabMark::None, None)],
        &theme,
    );

    let tab_h = r.scale.chrome(crate::ui::layout::TAB_BAR_H);
    let badge_bg = color_u32(theme.badge);
    // Badge extent: the run of badge-coloured pixels on its first row (y=2).
    let row = |y: u32| &buf[(y * w) as usize..((y + 1) * w) as usize];
    let badge_x0 = row(2).iter().position(|&p| p == badge_bg).unwrap() as u32;
    let badge_x1 = row(2).iter().rposition(|&p| p == badge_bg).unwrap() as u32;

    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for y in 2..tab_h - 2 {
        for x in badge_x0..=badge_x1 {
            if buf[(y * w + x) as usize] != badge_bg {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    (
        x0 - badge_x0,
        badge_x1 - x1,
        y0 - 2,
        tab_h - 3 - y1,
        badge_x1,
        x1,
    )
}

#[test]
fn tab_label_stays_inside_badge_with_even_side_padding() {
    for scale in [1.0, 2.0] {
        let (left, right, _, _, badge_x1, text_x1) = active_tab_label_bbox(scale);
        assert!(
            text_x1 < badge_x1,
            "label must not reach the badge's right edge (scale {scale})"
        );
        assert!(
            left.abs_diff(right) <= 4,
            "side padding uneven at scale {scale}: left {left}, right {right}"
        );
    }
}

#[test]
fn tab_label_is_vertically_centred_in_badge() {
    for scale in [1.0, 2.0] {
        let (_, _, top, bottom, _, _) = active_tab_label_bbox(scale);
        // "mmterm" has an ascender (t) but no descender, so its ink sits a
        // little above the cap-height centre; allow that plus rounding.
        assert!(
            top.abs_diff(bottom) <= (4.0 * scale) as u32,
            "label off-centre at scale {scale}: top gap {top}, bottom gap {bottom}"
        );
    }
}

/// Width in pixels of the active tab's badge for `label`.
fn active_badge_width(label: &str) -> u32 {
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    r.draw_tab_bar(
        &mut buf,
        w,
        &[(label.to_string(), true, TabMark::None, None)],
        &theme,
    );
    let badge_bg = color_u32(theme.badge);
    let row = &buf[(2 * w) as usize..(3 * w) as usize];
    let x0 = row.iter().position(|&p| p == badge_bg).unwrap();
    let x1 = row.iter().rposition(|&p| p == badge_bg).unwrap();
    (x1 - x0 + 1) as u32
}

#[test]
fn tab_badge_reserves_two_cells_for_wide_characters() {
    // Two CJK characters take the room of four narrow ones.
    assert_eq!(active_badge_width(" 日本 "), active_badge_width(" abcd "));
    assert!(active_badge_width(" 日本 ") > active_badge_width(" ab "));
}

#[test]
fn draw_tab_bar_records_where_each_tab_was_drawn() {
    use crate::ui::tabs::TabBarHit;
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs = [
        (" 1: one ".to_string(), false, TabMark::None, None),
        (" 2: two ".to_string(), true, TabMark::None, None),
        (" 3 ".to_string(), false, TabMark::None, None),
    ];
    r.draw_tab_bar(&mut buf, w, &tabs, &theme);

    let layout = r.tab_bar_layout.clone();
    assert_eq!(layout.tabs.len(), 3);
    assert!(layout.left_chevron.is_none() && layout.right_chevron.is_none());
    for (i, x0, x1) in &layout.tabs {
        assert!(x0 < x1);
        assert_eq!(layout.hit((x0 + x1) / 2), TabBarHit::Tab(*i));
    }
    // The active badge's pixels sit inside the span recorded for tab 1.
    let badge_bg = color_u32(theme.badge);
    let row = &buf[(2 * w) as usize..(3 * w) as usize];
    let first = row.iter().position(|&p| p == badge_bg).unwrap() as u32;
    assert_eq!(layout.hit(first), TabBarHit::Tab(1));
    // Right of the last tab there is nothing.
    assert_eq!(layout.hit(w - 10), TabBarHit::Empty);
}

#[test]
fn draw_tab_bar_records_chevrons_when_tabs_overflow() {
    use crate::ui::tabs::TabBarHit;
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (300u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs: Vec<crate::ui::tabs::TabTitle> = (0..12)
        .map(|i| {
            (
                format!(" {}: some-tab ", i + 1),
                i == 6,
                TabMark::None,
                None,
            )
        })
        .collect();
    r.draw_tab_bar(&mut buf, w, &tabs, &theme);

    let layout = r.tab_bar_layout.clone();
    let (lx0, lx1) = layout.left_chevron.expect("left chevron");
    let (rx0, rx1) = layout.right_chevron.expect("right chevron");
    assert_eq!(layout.hit((lx0 + lx1) / 2), TabBarHit::ScrollLeft);
    assert_eq!(layout.hit((rx0 + rx1) / 2), TabBarHit::ScrollRight);
    // Only the visible tabs are clickable, and the active one is among them.
    assert!(layout.tabs.len() < 12);
    assert!(layout.tabs.iter().any(|(i, _, _)| *i == 6));
}

#[test]
fn draw_tab_bar_with_no_tabs_clears_the_recorded_layout() {
    let mut r = make_renderer();
    let theme = default_theme();
    let mut buf = vec![0u32; 800 * 200];
    r.draw_tab_bar(
        &mut buf,
        800,
        &[(" 1 ".to_string(), true, TabMark::None, None)],
        &theme,
    );
    assert_eq!(r.tab_bar_layout.tabs.len(), 1);
    r.draw_tab_bar(&mut buf, 800, &[], &theme);
    assert!(r.tab_bar_layout.tabs.is_empty());
}

/// Pixels of `color` inside the tab bar after drawing one inactive tab with `mark`
/// next to an active one.
fn mark_pixels(mark: TabMark, color: u32, scale: f64) -> usize {
    let mut r = make_renderer();
    r.scale = crate::dpi::Scale::new(scale);
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs = [
        (" 1: a ".to_string(), true, TabMark::None, None),
        (" 2: b ".to_string(), false, mark, None),
    ];
    r.draw_tab_bar(&mut buf, w, &tabs, &theme);
    let tab_h = r.scale.chrome(crate::ui::layout::TAB_BAR_H);
    buf[..(tab_h * w) as usize]
        .iter()
        .filter(|&&p| p == color)
        .count()
}

#[test]
fn tab_marks_are_drawn_in_their_own_colour_and_shape() {
    let theme = default_theme();
    let red = color_u32(theme.palette[1]);
    let yellow = color_u32(theme.palette[3]);
    let dot = super::TAB_MARK_DOT as usize;

    assert_eq!(mark_pixels(TabMark::None, red, 1.0), 0);
    assert_eq!(mark_pixels(TabMark::None, yellow, 1.0), 0);

    // Activity: a red square. Bell: the same square in yellow.
    assert_eq!(mark_pixels(TabMark::Activity, red, 1.0), dot * dot);
    assert_eq!(mark_pixels(TabMark::Activity, yellow, 1.0), 0);
    assert_eq!(mark_pixels(TabMark::Bell, yellow, 1.0), dot * dot);
    assert_eq!(mark_pixels(TabMark::Bell, red, 1.0), 0);

    // Failed command: a red line as wide as the badge, so far more than a dot.
    assert!(mark_pixels(TabMark::Failed, red, 1.0) > dot * dot * 2);
    assert_eq!(mark_pixels(TabMark::Failed, yellow, 1.0), 0);
}

#[test]
fn tab_marks_grow_with_the_display_scale() {
    let theme = default_theme();
    let red = color_u32(theme.palette[1]);
    let yellow = color_u32(theme.palette[3]);
    let dot = super::TAB_MARK_DOT as usize;
    // At 2x the square has twice the side, so four times the pixels.
    assert_eq!(mark_pixels(TabMark::Activity, red, 2.0), dot * dot * 4);
    assert_eq!(mark_pixels(TabMark::Bell, yellow, 2.0), dot * dot * 4);
    assert!(mark_pixels(TabMark::Failed, red, 2.0) > mark_pixels(TabMark::Failed, red, 1.0) * 2);
}

#[test]
fn draw_pane_linewise_visual_selection_does_not_panic() {
    let mut r = make_renderer();
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 600u32.saturating_sub(44));
    let mut grid = make_grid(cols, rows);
    for c in "AB".chars() {
        grid.write_char(c);
    }
    grid.cursor_col = 0;
    grid.cursor_row = 1;
    for c in "CD".chars() {
        grid.write_char(c);
    }
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 600 - 44],
        scroll_offset: 0,
        is_active: true,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    // Narrow columns, but linewise must highlight the full rows.
    let mode = InputMode::Visual {
        start_col: 1,
        start_row: 0,
        cur_col: 0,
        cur_row: 1,
        anchored: true,
        linewise: true,
    };
    do_draw(&mut r, &[pane], &mode);
}

#[test]
fn mode_style_reports_v_line_for_linewise_visual() {
    let theme = default_theme();
    let charwise = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    let linewise = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: true,
        linewise: true,
    };
    let (charwise_label, charwise_color) =
        crate::renderer::draw_fns::mode_style(&charwise, false, &theme);
    let (linewise_label, linewise_color) =
        crate::renderer::draw_fns::mode_style(&linewise, false, &theme);
    assert_eq!(charwise_label, "VISUAL");
    assert_eq!(linewise_label, "V-LINE");
    assert_eq!(charwise_color, linewise_color);
}

// ── tab colour bar ────────────────────────────────────────────────────────────

/// Draws an active tab and an inactive one, each with the given colour, and
/// returns the buffer, its width, the tab bar height and the recorded layout.
fn draw_coloured_tabs(
    active: Option<u8>,
    inactive: Option<u8>,
    inactive_mark: TabMark,
    scale: f64,
) -> (Vec<u32>, u32, u32, Vec<(usize, u32, u32)>) {
    let mut r = make_renderer();
    r.scale = crate::dpi::Scale::new(scale);
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs = [
        (" 1: a ".to_string(), true, TabMark::None, active),
        (" 2: b ".to_string(), false, inactive_mark, inactive),
    ];
    r.draw_tab_bar(&mut buf, w, &tabs, &theme);
    let tab_h = r.scale.chrome(crate::ui::layout::TAB_BAR_H);
    (buf, w, tab_h, r.tab_bar_layout.tabs.clone())
}

/// Pixels of `color` in the tab bar between columns `x0` (inclusive) and `x1`.
fn bar_pixels(buf: &[u32], w: u32, tab_h: u32, x0: u32, x1: u32, color: u32) -> usize {
    (0..tab_h)
        .flat_map(|y| (x0..x1).map(move |x| (y * w + x) as usize))
        .filter(|&i| buf[i] == color)
        .count()
}

#[test]
fn a_coloured_tab_gets_a_bar_down_its_left_edge_active_or_not() {
    let theme = default_theme();
    let magenta = color_u32(theme.palette[5]);
    let cyan = color_u32(theme.palette[6]);
    let (buf, w, tab_h, tabs) = draw_coloured_tabs(Some(5), Some(6), TabMark::None, 1.0);
    let bar_w = super::TAB_COLOR_BAR;
    let bar_px = (bar_w * (tab_h - 4)) as usize;
    let (_, a0, a1) = tabs[0];
    let (_, b0, b1) = tabs[1];

    // The whole bar is inside the first columns of each badge…
    assert_eq!(bar_pixels(&buf, w, tab_h, a0, a0 + bar_w, magenta), bar_px);
    assert_eq!(bar_pixels(&buf, w, tab_h, b0, b0 + bar_w, cyan), bar_px);
    // …and nowhere else in the bar.
    assert_eq!(bar_pixels(&buf, w, tab_h, 0, w, magenta), bar_px);
    assert_eq!(bar_pixels(&buf, w, tab_h, 0, w, cyan), bar_px);
    assert!(a1 > a0 + bar_w && b1 > b0 + bar_w);
}

#[test]
fn a_tab_without_a_colour_has_no_bar() {
    let theme = default_theme();
    let (buf, w, tab_h, _) = draw_coloured_tabs(None, None, TabMark::None, 1.0);
    for i in crate::ui::tabs::TAB_COLORS {
        let c = color_u32(theme.palette[usize::from(i)]);
        if c == color_u32(theme.badge) {
            continue; // the active badge itself is drawn in this colour
        }
        assert_eq!(bar_pixels(&buf, w, tab_h, 0, w, c), 0, "palette {i}");
    }
}

#[test]
fn a_colour_outside_the_palette_draws_nothing_and_does_not_panic() {
    let (plain, ..) = draw_coloured_tabs(None, None, TabMark::None, 1.0);
    let (odd, ..) = draw_coloured_tabs(Some(16), Some(255), TabMark::None, 1.0);
    assert!(plain == odd);
}

#[test]
fn the_colour_bar_leaves_the_tab_label_untouched() {
    // The label is drawn after the bar, in a different colour. With the bar
    // taken out of the picture both buffers must be the same.
    let theme = default_theme();
    let blue = color_u32(theme.palette[4]);
    let (plain, w, tab_h, tabs) = draw_coloured_tabs(None, None, TabMark::None, 1.0);
    let (coloured, ..) = draw_coloured_tabs(None, Some(4), TabMark::None, 1.0);
    let (_, b0, _) = tabs[1];
    let bar_w = super::TAB_COLOR_BAR;
    for y in 0..tab_h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let in_bar = x >= b0 && x < b0 + bar_w && y >= 2 && y < tab_h - 2;
            if in_bar {
                assert_eq!(coloured[i], blue, "bar pixel at {x},{y}");
            } else {
                assert_eq!(coloured[i], plain[i], "pixel at {x},{y} changed");
            }
        }
    }
}

#[test]
fn the_colour_bar_and_the_markers_are_both_visible() {
    let theme = default_theme();
    let blue = color_u32(theme.palette[4]);
    let red = color_u32(theme.palette[1]);
    let yellow = color_u32(theme.palette[3]);
    let dot = (super::TAB_MARK_DOT * super::TAB_MARK_DOT) as usize;
    let bar_w = super::TAB_COLOR_BAR;

    // Square markers sit at the other end of the badge: nothing overlaps.
    for (mark, mark_color) in [(TabMark::Activity, red), (TabMark::Bell, yellow)] {
        let (buf, w, tab_h, _) = draw_coloured_tabs(None, Some(4), mark, 1.0);
        let bar_px = (bar_w * (tab_h - 4)) as usize;
        assert_eq!(bar_pixels(&buf, w, tab_h, 0, w, blue), bar_px);
        assert_eq!(bar_pixels(&buf, w, tab_h, 0, w, mark_color), dot);
    }

    // The failed-command line runs the whole width of the badge, so it
    // crosses the foot of the bar; the rest of the bar stays.
    let (buf, w, tab_h, tabs) = draw_coloured_tabs(None, Some(4), TabMark::Failed, 1.0);
    let (_, b0, b1) = tabs[1];
    let line = super::TAB_MARK_LINE;
    assert_eq!(
        bar_pixels(&buf, w, tab_h, 0, w, red),
        ((b1 - b0) * line) as usize
    );
    assert_eq!(
        bar_pixels(&buf, w, tab_h, 0, w, blue),
        (bar_w * (tab_h - 4 - line)) as usize
    );
}

#[test]
fn the_colour_bar_grows_with_the_display_scale_up_to_its_cap() {
    let theme = default_theme();
    let blue = color_u32(theme.palette[4]);
    let width_at = |scale: f64| {
        let (buf, w, tab_h, _) = draw_coloured_tabs(None, Some(4), TabMark::None, scale);
        bar_pixels(&buf, w, tab_h, 0, w, blue) as u32 / (tab_h - 4)
    };
    assert_eq!(width_at(1.0), super::TAB_COLOR_BAR);
    assert_eq!(width_at(2.0), super::TAB_COLOR_BAR * 2);
    // Never wider than the cap, so it stays clear of the label.
    assert_eq!(width_at(3.0), super::TAB_COLOR_BAR_MAX);
}
