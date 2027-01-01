use std::collections::HashSet;

use super::*;
use crate::config::tui_config::{ConfigPanel, Field, FieldKind};

fn make_panel(value: &str, kind: FieldKind) -> ConfigPanel {
    ConfigPanel {
        fields: vec![Field {
            label: "Test",
            hint: "hint",
            value: value.to_string(),
            kind,
            section: None,
        }],
        selected: 0,
        editing: false,
        edit_buf: String::new(),
        status: None,
        collapsed: HashSet::new(),
        version: "",
    }
}

// ── field_value_display ───────────────────────────────────────────────────────

#[test]
fn field_value_display_text_not_editing_no_cursor() {
    let panel = make_panel("hello", FieldKind::Text);
    let s = field_value_display(&panel, 0, false, false, false);
    assert_eq!(s, "hello");
}

#[test]
fn field_value_display_text_editing_appends_cursor() {
    let panel = make_panel("hello", FieldKind::Text);
    let s = field_value_display(&panel, 0, false, false, true);
    assert_eq!(s, "hello_");
}

#[test]
fn field_value_display_select_not_selected_shows_plain() {
    let options = vec!["a".to_string(), "b".to_string()];
    let panel = make_panel("a", FieldKind::Select(options));
    // is_select=true but is_sel=false → plain value
    let s = field_value_display(&panel, 0, true, false, false);
    assert_eq!(s, "a");
}

#[test]
fn field_value_display_select_selected_shows_arrows() {
    let options = vec!["dark".to_string(), "light".to_string()];
    let panel = make_panel("dark", FieldKind::Select(options));
    let s = field_value_display(&panel, 0, true, true, false);
    assert_eq!(s, "\u{2190} dark \u{2192}");
}

#[test]
fn field_value_display_select_selected_no_cursor_even_when_editing() {
    let options = vec!["dark".to_string()];
    let panel = make_panel("dark", FieldKind::Select(options));
    // Select + selected → arrows, no cursor even if is_editing=true
    let s = field_value_display(&panel, 0, true, true, true);
    assert_eq!(s, "\u{2190} dark \u{2192}");
    assert!(!s.contains('_'));
}

// ── draw_hex_color_swatch ─────────────────────────────────────────────────────

fn make_layout(bw: u32) -> FieldRowLayout {
    FieldRowLayout {
        px: 10,
        panel_w: bw - 20,
        pad: 10,
        cw: 8,
        fp: 14.0,
        row_h: 20,
        c: OverlayColors::from_theme(&crate::theme::default_theme()),
        sel: 0,
    }
}

#[test]
fn draw_hex_color_swatch_non_hexcolor_field_leaves_buffer_unchanged() {
    let bw = 400u32;
    let bh = 100u32;
    let mut buf = vec![0u32; (bw * bh) as usize];
    let panel = make_panel("hello", FieldKind::Text);
    let l = make_layout(bw);
    draw_hex_color_swatch(&mut buf, bw, &panel, 0, 5, &l);
    assert!(
        buf.iter().all(|&p| p == 0),
        "non-HexColor must not touch buffer"
    );
}

#[test]
fn draw_hex_color_swatch_invalid_hex_leaves_buffer_unchanged() {
    let bw = 400u32;
    let bh = 100u32;
    let mut buf = vec![0u32; (bw * bh) as usize];
    let panel = make_panel("gggggg", FieldKind::HexColor);
    let l = make_layout(bw);
    draw_hex_color_swatch(&mut buf, bw, &panel, 0, 5, &l);
    assert!(
        buf.iter().all(|&p| p == 0),
        "invalid hex must not touch buffer"
    );
}

#[test]
fn draw_hex_color_swatch_valid_hex_fills_swatch_pixels() {
    let bw = 400u32;
    let bh = 100u32;
    let mut buf = vec![0u32; (bw * bh) as usize];
    // Red: #FF0000 → packed as 0xff_ff_00_00
    let panel = make_panel("#FF0000", FieldKind::HexColor);
    let l = make_layout(bw);
    let draw_y = 10u32;
    draw_hex_color_swatch(&mut buf, bw, &panel, 0, draw_y, &l);

    // The swatch is drawn at x = px + panel_w - pad - 10, y = draw_y + 2, 8×(row_h-4)
    let swatch_x = l.px + l.panel_w - l.pad - 10;
    let swatch_y = draw_y + 2;
    let expected_color = 0xff_00_00_00 | 0xff_00_00u32; // 0xff_ff_00_00
    let idx = (swatch_y * bw + swatch_x) as usize;
    assert_eq!(
        buf[idx], expected_color,
        "swatch pixel must have the hex color with full alpha"
    );
}

#[test]
fn draw_hex_color_swatch_without_hash_prefix_also_works() {
    let bw = 400u32;
    let bh = 100u32;
    let mut buf = vec![0u32; (bw * bh) as usize];
    // Green without # prefix
    let panel = make_panel("00FF00", FieldKind::HexColor);
    let l = make_layout(bw);
    let draw_y = 5u32;
    draw_hex_color_swatch(&mut buf, bw, &panel, 0, draw_y, &l);

    let swatch_x = l.px + l.panel_w - l.pad - 10;
    let swatch_y = draw_y + 2;
    let expected_color = 0xff_00_00_00 | 0x00_ff_00u32;
    let idx = (swatch_y * bw + swatch_x) as usize;
    assert_eq!(buf[idx], expected_color);
}

// ── hint_text_y ───────────────────────────────────────────────────────────────

#[test]
fn hint_text_y_places_below_rect_when_room() {
    // bottom + 4 + line_h <= bh → use bottom + 4
    let y = hint_text_y(100, 200, 20, 400);
    assert_eq!(y, 204);
}

#[test]
fn hint_text_y_places_above_rect_when_below_clips() {
    // bottom=380, line_h=20, bh=400 → below clips (380+4+20=404 > 400)
    // top=10 >= line_h+4=24 → above: 10 - 20 - 4 < 0, so check: top(10) >= 24? No.
    // Fallback: bh.saturating_sub(line_h + 4) = 400-24 = 376
    // Actually: top=50 >= 24 → above = 50 - 20 - 4 = 26
    let y = hint_text_y(50, 380, 20, 400);
    assert_eq!(y, 26);
}

#[test]
fn hint_text_y_fallback_when_neither_above_nor_below_fits() {
    // bottom=390, line_h=20, bh=400 → below clips (414 > 400)
    // top=5, line_h+4=24 → top(5) < 24, so above doesn't fit
    // fallback: 400 - 24 = 376
    let y = hint_text_y(5, 390, 20, 400);
    assert_eq!(y, 376);
}

// ── Renderer overlay methods ──────────────────────────────────────────────────

fn make_renderer() -> crate::renderer::Renderer {
    crate::renderer::Renderer::new("JetBrainsMono", 16.0)
}

#[test]
fn draw_command_palette_empty_entries_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    r.draw_command_palette(
        &mut buf,
        800,
        600,
        "",
        &[],
        0,
        0,
        &crate::theme::default_theme(),
    );
}

#[test]
fn draw_command_palette_with_entries_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let entries = vec![
        ("Split Vertical", "Ctrl+W s"),
        ("New Tab", "Ctrl+T"),
        ("Quit", "Ctrl+Q"),
    ];
    r.draw_command_palette(
        &mut buf,
        800,
        600,
        "sp",
        &entries,
        entries.len(),
        0,
        &crate::theme::default_theme(),
    );
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_command_palette_selected_entry_differs_from_unselected() {
    let mut r = make_renderer();
    let entries = vec![("Split Vertical", "Ctrl+W s"), ("New Tab", "Ctrl+T")];

    let mut buf_sel0 = vec![0u32; 800 * 600];
    r.draw_command_palette(
        &mut buf_sel0,
        800,
        600,
        "",
        &entries,
        entries.len(),
        0,
        &crate::theme::default_theme(),
    );

    let mut buf_sel1 = vec![0u32; 800 * 600];
    r.draw_command_palette(
        &mut buf_sel1,
        800,
        600,
        "",
        &entries,
        entries.len(),
        1,
        &crate::theme::default_theme(),
    );

    assert_ne!(
        buf_sel0, buf_sel1,
        "selected row should produce different pixels"
    );
}

#[test]
fn draw_screenshot_selector_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    r.draw_screenshot_selector(&mut buf, 800, 600, 400, 300, 100, 80);
}

#[test]
fn draw_screenshot_selector_dims_outside_rect() {
    let mut r = make_renderer();
    // Fill with white; after draw the outside should be dimmed.
    let mut buf = vec![0xff_ff_ff_ffu32; 800 * 600];
    r.draw_screenshot_selector(&mut buf, 800, 600, 400, 300, 50, 50);
    // Pixel at top-left corner (0, 0) is outside the selection → dimmed
    let top_left = buf[0];
    assert!(
        (top_left >> 16) & 0xFF < 0xFF,
        "outside pixel must be dimmed"
    );
}

#[test]
fn draw_screenshot_selector_zero_size_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    // half_w=0, half_h=0 → sel_w=0, sel_h=0 → draw_selection_border exits early
    r.draw_screenshot_selector(&mut buf, 800, 600, 400, 300, 0, 0);
}

#[test]
fn draw_paste_confirm_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = crate::theme::default_theme();
    r.draw_paste_confirm(&mut buf, 800, 600, 12, &theme);
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_paste_confirm_dims_background() {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let mut buf = vec![0xff_80_80_80u32; 800 * 600];
    r.draw_paste_confirm(&mut buf, 800, 600, 3, &theme);
    assert!(buf.iter().any(|&p| ((p >> 16) & 0xFF) < 0x80));
}

#[test]
fn draw_save_session_confirm_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    let theme = crate::theme::default_theme();
    r.draw_save_session_confirm(&mut buf, 800, 600, &theme);
    assert!(buf.iter().any(|&p| p != 0));
}

#[test]
fn draw_save_session_confirm_dims_background() {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let mut buf = vec![0xff_80_80_80u32; 800 * 600];
    r.draw_save_session_confirm(&mut buf, 800, 600, &theme);
    assert!(buf.iter().any(|&p| ((p >> 16) & 0xFF) < 0x80));
}

// ── collapse_indicator ────────────────────────────────────────────────────────

#[test]
fn collapse_indicator_collapsed_returns_plus() {
    assert_eq!(collapse_indicator(true), "[+]");
}

#[test]
fn collapse_indicator_expanded_returns_minus() {
    assert_eq!(collapse_indicator(false), "[-]");
}

// ── config_panel_hint ─────────────────────────────────────────────────────────

fn make_section_panel(collapsed: bool) -> ConfigPanel {
    use crate::config::tui_config::Field;
    let mut c = HashSet::new();
    if collapsed {
        c.insert("General");
    }
    ConfigPanel {
        fields: vec![Field {
            label: "Restore Session",
            hint: "restore on launch",
            value: "true".to_string(),
            kind: FieldKind::Bool,
            section: Some("General"),
        }],
        selected: 0,
        editing: false,
        edit_buf: String::new(),
        status: None,
        collapsed: c,
        version: "",
    }
}

#[test]
fn config_panel_hint_non_section_field_shows_field_hint() {
    let panel = make_panel("hello", FieldKind::Text);
    let hint = config_panel_hint(&panel);
    assert!(
        hint.contains("hint:"),
        "expected 'hint:' prefix, got: {hint}"
    );
}

#[test]
fn config_panel_hint_collapsed_section_says_expand() {
    let panel = make_section_panel(true);
    let hint = config_panel_hint(&panel);
    assert!(
        hint.contains("expand"),
        "collapsed section should say 'expand', got: {hint}"
    );
}

#[test]
fn config_panel_hint_expanded_section_says_collapse() {
    let panel = make_section_panel(false);
    let hint = config_panel_hint(&panel);
    assert!(
        hint.contains("collapse"),
        "expanded section should say 'collapse', got: {hint}"
    );
}

// ── draw_screenshot_name_input ────────────────────────────────────────────────

#[test]
fn draw_screenshot_name_input_does_not_panic() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    r.draw_screenshot_name_input(
        &mut buf,
        800,
        600,
        400,
        300,
        100,
        80,
        "myshot",
        &crate::theme::default_theme(),
    );
}

#[test]
fn draw_screenshot_name_input_draws_something() {
    let mut r = make_renderer();
    let mut buf = vec![0u32; 800 * 600];
    r.draw_screenshot_name_input(
        &mut buf,
        800,
        600,
        400,
        300,
        100,
        80,
        "test",
        &crate::theme::default_theme(),
    );
    assert!(
        buf.iter().any(|&p| p != 0),
        "draw_screenshot_name_input must write at least one pixel"
    );
}

// ── text width helpers ────────────────────────────────────────────────────────

#[test]
fn text_px_counts_display_columns_not_bytes() {
    assert_eq!(text_px("", 9), 0);
    assert_eq!(text_px("Ctrl+T", 9), 54);
    // Arrows are three bytes each but one column.
    assert_eq!(text_px("Ctrl+Shift+\u{2192}", 9), 12 * 9);
    assert_eq!(text_px("\u{2191}\u{2193}", 9), 18);
    // Wide characters take two columns.
    assert_eq!(text_px("\u{65e5}\u{672c}", 9), 36);
}

#[test]
fn right_aligned_x_ends_at_the_right_padding() {
    // Panel 100..500, pad 10: text 90 px wide ends at 490.
    assert_eq!(right_aligned_x(100, 400, 10, 90), 400);
    assert_eq!(right_aligned_x(100, 400, 10, 0), 490);
}

#[test]
fn right_aligned_x_never_goes_left_of_the_left_padding() {
    assert_eq!(right_aligned_x(100, 400, 10, 380), 110);
    assert_eq!(right_aligned_x(100, 400, 10, 5000), 110);
    assert_eq!(right_aligned_x(0, 10, 4, 5000), 4);
}

#[test]
fn palette_row_cols_keeps_the_shortcut_and_gives_the_label_the_rest() {
    assert_eq!(palette_row_cols(40, 15), (24, 15));
    // No shortcut: no gap, the label gets the whole row.
    assert_eq!(palette_row_cols(40, 0), (40, 0));
    // Shortcut fills the row: nothing left for the label.
    assert_eq!(palette_row_cols(15, 15), (0, 15));
    assert_eq!(palette_row_cols(16, 15), (0, 15));
    // Shortcut wider than the row is itself cut.
    assert_eq!(palette_row_cols(10, 15), (0, 10));
    assert_eq!(palette_row_cols(0, 15), (0, 0));
}

#[test]
fn fit_end_cuts_with_ellipsis_and_is_empty_without_room() {
    assert_eq!(fit_end("Split Vertical", 20), "Split Vertical");
    assert_eq!(fit_end("Split Vertical", 6), "Split\u{2026}");
    assert_eq!(fit_end("Split Vertical", 1), "\u{2026}");
    assert_eq!(fit_end("Split Vertical", 0), "");
}

#[test]
fn overlay_char_w_is_the_draw_str_advance() {
    let mut r = make_renderer();
    let (fp, cw, _) = r.panel_font_metrics();
    assert!(cw >= r.str_advance(fp, false));
    assert!(cw >= r.str_advance(fp, true));
}

// ── palette right column stays inside the panel ───────────────────────────────

/// Geometry `draw_command_palette` uses for a `bw` wide buffer.
fn palette_geometry(r: &mut crate::renderer::Renderer, bw: u32, bh: u32) -> (u32, u32, u32, u32) {
    let (_, _, row_h) = r.panel_font_metrics();
    let panel_w = (bw as f32 * 0.62) as u32;
    let px = (bw - panel_w) / 2;
    (px, bh / 4, panel_w, row_h)
}

/// Renders the palette with one unselected entry (a second, selected entry is
/// scrolled to so the first row has the plain background) and returns, for
/// the first entry row, the columns whose pixels are not the panel background.
fn palette_first_row_ink(bw: u32, bh: u32, label: &str, shortcut: &str) -> (Vec<u32>, u32, u32) {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let bg = OverlayColors::from_theme(&theme).panel_bg;
    let mut buf = vec![0u32; (bw * bh) as usize];
    let entries = [(label, shortcut), ("Other", "")];
    r.draw_command_palette(&mut buf, bw, bh, "", &entries, 2, 1, &theme);
    let (px, py, panel_w, row_h) = palette_geometry(&mut r, bw, bh);
    let row_y = py + row_h + 1;
    let mut cols = Vec::new();
    // Every column of the buffer from the panel's left interior to the right
    // edge of the buffer, so ink past the border is seen too. Outside the panel the background is
    // the dimmed empty buffer, the same value as the top-left pixel.
    for x in (px + 1)..bw {
        if x == px + panel_w - 1 {
            continue; // the border column itself
        }
        let outside = x >= px + panel_w;
        let inked = (row_y..row_y + row_h).any(|y| {
            let p = buf[(y * bw + x) as usize];
            if outside { p != buf[0] } else { p != bg }
        });
        if inked {
            cols.push(x);
        }
    }
    (cols, px, panel_w)
}

fn assert_shortcut_inside_panel(bw: u32, shortcut: &str) {
    let (cols, px, panel_w) = palette_first_row_ink(bw, 600, "New Tab", shortcut);
    let border = px + panel_w - 1;
    let rightmost = cols.iter().copied().max().expect("row must have ink");
    assert!(
        rightmost < border,
        "{shortcut:?} drawn up to column {rightmost}, border at {border}"
    );
    // The shortcut is actually there: ink in the right half of the panel.
    assert!(
        rightmost > px + panel_w / 2,
        "{shortcut:?} not drawn in the right column"
    );
}

#[test]
fn palette_ascii_shortcut_stays_inside_the_right_border() {
    for bw in [640, 800, 1000, 1337] {
        assert_shortcut_inside_panel(bw, "Ctrl+Shift+PgUp");
        assert_shortcut_inside_panel(bw, "Ctrl+T");
    }
}

#[test]
fn palette_arrow_shortcut_stays_inside_the_right_border() {
    for bw in [640, 800, 1000, 1337] {
        assert_shortcut_inside_panel(bw, "Ctrl+Shift+\u{2192}");
        assert_shortcut_inside_panel(bw, "\u{2191}");
    }
}

#[test]
fn palette_shortcut_keeps_a_margin_from_the_border() {
    let mut r = make_renderer();
    let (_, cw, _) = r.panel_font_metrics();
    let (cols, px, panel_w) = palette_first_row_ink(1000, 600, "New Tab", "Ctrl+Shift+PgUp");
    let rightmost = cols.iter().copied().max().expect("row must have ink");
    assert!(rightmost + cw / 2 < px + panel_w);
}

#[test]
fn palette_long_label_is_cut_before_the_shortcut() {
    let mut r = make_renderer();
    let (_, cw, _) = r.panel_font_metrics();
    let bw = 400;
    let long = "A very long command label that cannot possibly fit in this row at all";
    let shortcut = "Ctrl+Shift+PgUp";
    let (cols, px, panel_w) = palette_first_row_ink(bw, 600, long, shortcut);
    let shortcut_x = right_aligned_x(px, panel_w, cw, text_px(shortcut, cw));
    // A clear gap of background separates the label from the shortcut.
    let gap: Vec<u32> = (shortcut_x.saturating_sub(cw / 2)..shortcut_x).collect();
    assert!(
        gap.iter().all(|x| !cols.contains(x)),
        "label ink runs into the shortcut at {shortcut_x}"
    );
    let rightmost = cols.iter().copied().max().expect("row must have ink");
    assert!(rightmost < px + panel_w - 1);
    // The label is still drawn (cut, not dropped).
    assert!(cols.iter().any(|&x| x < shortcut_x.saturating_sub(cw)));
}

#[test]
fn palette_narrow_buffer_does_not_panic_or_cross_the_border() {
    for bw in [40, 80, 120, 200] {
        let (cols, px, panel_w) =
            palette_first_row_ink(bw, 300, "A very long command label", "Ctrl+Shift+\u{2192}");
        if let Some(rightmost) = cols.iter().copied().max() {
            assert!(rightmost < px + panel_w - 1, "bw={bw}");
        }
    }
}

#[test]
fn palette_counter_stays_inside_the_right_border() {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let bg = OverlayColors::from_theme(&theme).panel_bg;
    let (bw, bh) = (1000u32, 600u32);
    let mut buf = vec![0u32; (bw * bh) as usize];
    let long_query = "q".repeat(300);
    let entries = [("New Tab", "Ctrl+T")];
    r.draw_command_palette(&mut buf, bw, bh, &long_query, &entries, 123, 0, &theme);
    let (px, py, panel_w, row_h) = palette_geometry(&mut r, bw, bh);
    let (_, cw, _) = r.panel_font_metrics();
    let inked = |x: u32| {
        (py + 1..py + row_h).any(|y| {
            let p = buf[(y * bw + x) as usize];
            if x >= px + panel_w {
                p != buf[0]
            } else {
                p != bg
            }
        })
    };
    let rightmost = ((px + 1)..bw)
        .filter(|&x| x != px + panel_w - 1 && inked(x))
        .max()
        .expect("query row must have ink");
    assert!(rightmost < px + panel_w - 1);
    // The long query is cut before the counter: a background gap precedes it.
    let count_x = right_aligned_x(px, panel_w, cw, text_px("1/123", cw));
    assert!((count_x - cw / 2..count_x).all(|x| !inked(x)));
}

// ── panel_font_metrics ────────────────────────────────────────────────────────

#[test]
fn panel_font_metrics_returns_consistent_values() {
    let mut r = make_renderer();
    let (fp, cw, row_h) = r.panel_font_metrics();
    assert!(fp > 0.0, "fp must be positive");
    assert!(cw > 0, "cw must be positive");
    assert!(row_h > 0, "row_h must be positive");
}

// ── close-tab confirmation ────────────────────────────────────────────────────

#[test]
fn close_tab_confirm_title_names_the_pane_count() {
    assert_eq!(
        close_tab_confirm_title(3),
        "Close tab? Its 3 panes will close."
    );
}

#[test]
fn draw_close_tab_confirm_draws_and_dims_background() {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let mut buf = vec![0xff_80_80_80u32; 800 * 600];
    r.draw_close_tab_confirm(&mut buf, 800, 600, 2, &theme);
    assert!(buf.iter().any(|&p| ((p >> 16) & 0xFF) < 0x80));
    assert!(buf.iter().any(|&p| p != buf[0]));
}
