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

// ── context menu ──────────────────────────────────────────────────────────────

const MENU_BG: u32 = 0xff_80_80_80;

fn draw_menu(rect: [u32; 4], selected: Option<usize>) -> Vec<u32> {
    let mut r = make_renderer();
    let theme = crate::theme::default_theme();
    let mut buf = vec![MENU_BG; 800 * 600];
    r.draw_context_menu(
        &mut buf,
        800,
        600,
        rect,
        &[("Copy", false), ("Paste", true), ("New tab", true)],
        selected,
        &theme,
    );
    buf
}

fn menu_rect(r: &mut Renderer) -> [u32; 4] {
    let (cw, row_h) = r.context_menu_metrics();
    [100, 50, 11 * cw + 2, 3 * row_h + 2]
}

#[test]
fn context_menu_metrics_match_the_panel_font() {
    let mut r = make_renderer();
    let (_, cw, row_h) = r.panel_font_metrics();
    assert_eq!(r.context_menu_metrics(), (cw, row_h));
}

#[test]
fn draw_context_menu_paints_only_inside_its_rect() {
    let rect = menu_rect(&mut make_renderer());
    let buf = draw_menu(rect, None);
    let [x, y, w, h] = rect;
    for py in 0..600u32 {
        for px in 0..800u32 {
            let inside = px >= x && px < x + w && py >= y && py < y + h;
            let pixel = buf[(py * 800 + px) as usize];
            if inside {
                assert_ne!(pixel, MENU_BG, "({px},{py}) inside the menu is painted");
            } else {
                assert_eq!(pixel, MENU_BG, "({px},{py}) outside is left alone");
            }
        }
    }
}

#[test]
fn draw_context_menu_highlights_the_selected_row() {
    let mut r = make_renderer();
    let rect = menu_rect(&mut r);
    let (_, row_h) = r.context_menu_metrics();
    let plain = draw_menu(rect, None);
    let lit = draw_menu(rect, Some(1));
    // Last pixel column of a row: never covered by a label.
    let at = |row: u32| ((rect[1] + 1 + row * row_h + 1) * 800 + rect[0] + rect[2] - 2) as usize;
    assert_ne!(plain[at(1)], lit[at(1)], "the selected row is lifted");
    assert_eq!(plain[at(2)], lit[at(2)], "the other rows are not");
}

#[test]
fn draw_context_menu_never_highlights_a_disabled_row() {
    let rect = menu_rect(&mut make_renderer());
    assert_eq!(draw_menu(rect, None), draw_menu(rect, Some(0)));
}

#[test]
fn draw_context_menu_skips_a_rect_that_leaves_the_buffer() {
    for rect in [
        [750, 50, 100, 60],
        [100, 580, 100, 60],
        [100, 50, 2, 60],
        [100, 50, 100, 0],
    ] {
        let buf = draw_menu(rect, Some(1));
        assert!(buf.iter().all(|&p| p == MENU_BG), "{rect:?}");
    }
}
