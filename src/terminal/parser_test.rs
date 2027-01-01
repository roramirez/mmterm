use super::super::grid::{Color, Grid, GridColors};
use super::*;

/// Test wrapper: pairs a TerminalParser with a Grid so existing tests
/// can call `p.process()` and `p.grid.*` without modification.
struct TestParser {
    inner: TerminalParser,
    pub grid: Grid,
}

impl TestParser {
    fn process(&mut self, bytes: &[u8]) {
        self.inner.process(bytes, &mut self.grid);
    }
}

fn make_parser(cols: usize, rows: usize) -> TestParser {
    TestParser {
        inner: TerminalParser::new(),
        grid: Grid::with_colors(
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
        ),
    }
}

#[test]
fn prints_characters() {
    let mut p = make_parser(10, 5);
    p.process(b"hi");
    assert_eq!(p.grid.cell(0, 0).c, 'h');
    assert_eq!(p.grid.cell(1, 0).c, 'i');
}

#[test]
fn carriage_return_resets_col() {
    let mut p = make_parser(10, 5);
    p.process(b"hello\r");
    assert_eq!(p.grid.cursor_col, 0);
}

#[test]
fn linefeed_advances_row() {
    let mut p = make_parser(10, 5);
    p.process(b"\n");
    assert_eq!(p.grid.cursor_row, 1);
}

#[test]
fn backspace_moves_cursor_back() {
    let mut p = make_parser(10, 5);
    p.process(b"AB\x08");
    assert_eq!(p.grid.cursor_col, 1);
}

#[test]
fn tab_advances_to_8_boundary() {
    let mut p = make_parser(20, 5);
    p.process(b"\t");
    assert_eq!(p.grid.cursor_col, 8);
    p.process(b"\t");
    assert_eq!(p.grid.cursor_col, 16);
}

#[test]
fn bell_sets_pending_flag() {
    let mut p = make_parser(10, 5);
    p.process(b"\x07");
    assert!(p.grid.bell_pending);
}

#[test]
fn cursor_up_csi_a() {
    let mut p = make_parser(10, 5);
    p.grid.cursor_row = 3;
    p.process(b"\x1b[2A");
    assert_eq!(p.grid.cursor_row, 1);
}

#[test]
fn cursor_down_csi_b() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[2B");
    assert_eq!(p.grid.cursor_row, 2);
}

#[test]
fn cursor_forward_csi_c() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[3C");
    assert_eq!(p.grid.cursor_col, 3);
}

#[test]
fn cursor_back_csi_d() {
    let mut p = make_parser(10, 5);
    p.grid.cursor_col = 5;
    p.process(b"\x1b[2D");
    assert_eq!(p.grid.cursor_col, 3);
}

#[test]
fn cursor_position_csi_h() {
    let mut p = make_parser(10, 10);
    p.process(b"\x1b[3;5H");
    assert_eq!(p.grid.cursor_row, 2);
    assert_eq!(p.grid.cursor_col, 4);
}

#[test]
fn cursor_position_home_no_params() {
    let mut p = make_parser(10, 10);
    p.grid.cursor_row = 5;
    p.grid.cursor_col = 5;
    p.process(b"\x1b[H");
    assert_eq!(p.grid.cursor_row, 0);
    assert_eq!(p.grid.cursor_col, 0);
}

#[test]
fn cha_sets_column() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[5G");
    assert_eq!(p.grid.cursor_col, 4);
}

#[test]
fn vpa_sets_row() {
    let mut p = make_parser(10, 10);
    p.process(b"\x1b[3d");
    assert_eq!(p.grid.cursor_row, 2);
}

#[test]
fn sgr_bold() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1m");
    assert!(p.grid.bold);
}

#[test]
fn sgr_dim_and_underline() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[2;4m");
    assert!(p.grid.dim);
    assert!(p.grid.underline);
}

#[test]
fn sgr_reverse() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[7m");
    assert!(p.grid.reverse);
    p.process(b"\x1b[27m");
    assert!(!p.grid.reverse);
}

#[test]
fn sgr_strikethrough() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[9m");
    assert!(p.grid.strikethrough);
    p.process(b"\x1b[29m");
    assert!(!p.grid.strikethrough);
}

#[test]
fn sgr_blink() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[5m");
    assert!(p.grid.blink);
    p.process(b"\x1b[25m");
    assert!(!p.grid.blink);
}

#[test]
fn sgr_blink_stamped_on_cell() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[5mA\x1b[25mB");
    assert!(p.grid.cell(0, 0).blink);
    assert!(!p.grid.cell(1, 0).blink);
}

#[test]
fn sgr_reset_clears_attributes() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1;2;4;9m");
    p.process(b"\x1b[0m");
    assert!(!p.grid.bold);
    assert!(!p.grid.dim);
    assert!(!p.grid.underline);
    assert!(!p.grid.strikethrough);
    assert!(!p.grid.blink);
}

#[test]
fn erase_in_line_to_end() {
    let mut p = make_parser(10, 5);
    p.process(b"hello");
    p.grid.cursor_col = 2;
    p.process(b"\x1b[K");
    assert_eq!(p.grid.cell(0, 0).c, 'h');
    assert_eq!(p.grid.cell(1, 0).c, 'e');
    assert_eq!(p.grid.cell(2, 0).c, ' ');
    assert_eq!(p.grid.cell(4, 0).c, ' ');
}

#[test]
fn erase_in_display_below() {
    let mut p = make_parser(5, 4);
    p.process(b"AAAAA");
    p.grid.cursor_row = 0;
    p.grid.cursor_col = 0;
    p.process(b"\x1b[J");
    assert_eq!(p.grid.cell(0, 0).c, ' ');
}

#[test]
fn dch_deletes_characters() {
    let mut p = make_parser(10, 5);
    p.process(b"ABCDE");
    p.grid.cursor_col = 1;
    p.process(b"\x1b[2P");
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, 'D');
    assert_eq!(p.grid.cell(2, 0).c, 'E');
    assert_eq!(p.grid.cell(3, 0).c, ' ');
}

#[test]
fn ich_inserts_blank_characters() {
    let mut p = make_parser(10, 5);
    p.process(b"ABCDE");
    p.grid.cursor_col = 1;
    p.process(b"\x1b[2@");
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, ' ');
    assert_eq!(p.grid.cell(2, 0).c, ' ');
    assert_eq!(p.grid.cell(3, 0).c, 'B');
    assert_eq!(p.grid.cell(4, 0).c, 'C');
}

#[test]
fn ech_erases_in_place() {
    let mut p = make_parser(10, 5);
    p.process(b"ABCDE");
    p.grid.cursor_col = 1;
    p.process(b"\x1b[3X");
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, ' ');
    assert_eq!(p.grid.cell(2, 0).c, ' ');
    assert_eq!(p.grid.cell(3, 0).c, ' ');
    assert_eq!(p.grid.cell(4, 0).c, 'E');
}

#[test]
fn alternate_screen_via_csi_1049() {
    let mut p = make_parser(10, 5);
    p.process(b"hello");
    p.process(b"\x1b[?1049h");
    assert_eq!(p.grid.cell(0, 0).c, ' ');
    p.process(b"\x1b[?1049l");
    assert_eq!(p.grid.cell(0, 0).c, 'h');
}

#[test]
fn application_cursor_keys_mode() {
    let mut p = make_parser(10, 5);
    assert!(!p.grid.application_cursor_keys);
    p.process(b"\x1b[?1h");
    assert!(p.grid.application_cursor_keys);
    p.process(b"\x1b[?1l");
    assert!(!p.grid.application_cursor_keys);
}

#[test]
fn bracketed_paste_mode() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?2004h");
    assert!(p.grid.bracketed_paste);
    p.process(b"\x1b[?2004l");
    assert!(!p.grid.bracketed_paste);
}

#[test]
fn synchronized_output_mode() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?2026h");
    assert!(p.grid.synchronized_output);
    p.process(b"\x1b[?2026l");
    assert!(!p.grid.synchronized_output);
}

#[test]
fn scroll_region_sets_top_and_bottom() {
    let mut p = make_parser(10, 10);
    p.process(b"\x1b[2;5r");
    assert_eq!(p.grid.scroll_top, 1);
    assert_eq!(p.grid.scroll_bottom, 4);
}

#[test]
fn decsc_decrc_saves_and_restores_cursor() {
    let mut p = make_parser(10, 10);
    p.grid.cursor_col = 3;
    p.grid.cursor_row = 4;
    p.process(b"\x1b7");
    p.grid.cursor_col = 0;
    p.grid.cursor_row = 0;
    p.process(b"\x1b8");
    assert_eq!(p.grid.cursor_col, 3);
    assert_eq!(p.grid.cursor_row, 4);
}

#[test]
fn osc_title() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b]0;my title\x07");
    assert_eq!(p.grid.osc_title.as_deref(), Some("my title"));
}

#[test]
fn osc7_cwd() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b]7;file:///home/user/code\x07");
    assert_eq!(p.grid.cwd.as_deref(), Some("/home/user/code"));
}

#[test]
fn color256_palette_range() {
    let palette = [Color::rgb(1, 2, 3); 16];
    assert_eq!(color256(0, &palette), Color::rgb(1, 2, 3));
    assert_eq!(color256(15, &palette), Color::rgb(1, 2, 3));
}

#[test]
fn color256_grayscale_range() {
    let palette = [Color::BLACK; 16];
    assert_eq!(color256(232, &palette), Color::rgb(8, 8, 8));
    assert_eq!(color256(255, &palette), Color::rgb(238, 238, 238));
}

#[test]
fn parse_osc7_absolute_path() {
    assert_eq!(
        parse_osc7_uri("file:///home/user"),
        Some("/home/user".to_string())
    );
}

#[test]
fn parse_osc7_with_hostname() {
    assert_eq!(
        parse_osc7_uri("file://mymachine/home/user"),
        Some("/home/user".to_string())
    );
}

// ── DEC private modes ────────────────────────────────────────────────────────

#[test]
fn cursor_visibility_mode() {
    let mut p = make_parser(10, 5);
    assert!(p.grid.cursor_visible);
    p.process(b"\x1b[?25l");
    assert!(!p.grid.cursor_visible);
    p.process(b"\x1b[?25h");
    assert!(p.grid.cursor_visible);
}

#[test]
fn mouse_mode_1000() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?1000h");
    assert_eq!(p.grid.mouse_mode, 1000);
    p.process(b"\x1b[?1000l");
    assert_eq!(p.grid.mouse_mode, 0);
}

#[test]
fn mouse_mode_1002() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?1002h");
    assert_eq!(p.grid.mouse_mode, 1002);
    p.process(b"\x1b[?1002l");
    assert_eq!(p.grid.mouse_mode, 0);
}

#[test]
fn mouse_mode_1003() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?1003h");
    assert_eq!(p.grid.mouse_mode, 1003);
    p.process(b"\x1b[?1003l");
    assert_eq!(p.grid.mouse_mode, 0);
}

#[test]
fn mouse_sgr_mode_1006() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?1006h");
    assert!(p.grid.mouse_sgr);
    p.process(b"\x1b[?1006l");
    assert!(!p.grid.mouse_sgr);
}

// ── Erase in display ─────────────────────────────────────────────────────────

#[test]
fn erase_in_display_above() {
    let mut p = make_parser(5, 4);
    for _ in 0..4 {
        p.process(b"AAAAA\r\n");
    }
    p.grid.cursor_row = 2;
    p.grid.cursor_col = 2;
    p.process(b"\x1b[1J"); // erase above cursor
    assert_eq!(p.grid.cell(0, 0).c, ' ');
    assert_eq!(p.grid.cell(0, 1).c, ' ');
    assert_eq!(p.grid.cell(3, 2).c, 'A'); // after cursor unaffected
}

#[test]
fn erase_in_display_all() {
    let mut p = make_parser(5, 4);
    p.process(b"AAAAA");
    p.process(b"\x1b[2J");
    assert_eq!(p.grid.cell(0, 0).c, ' ');
}

// ── Erase in line ─────────────────────────────────────────────────────────────

#[test]
fn erase_in_line_before_cursor() {
    let mut p = make_parser(10, 5);
    p.process(b"hello");
    p.grid.cursor_col = 2;
    p.process(b"\x1b[1K");
    assert_eq!(p.grid.cell(0, 0).c, ' ');
    assert_eq!(p.grid.cell(1, 0).c, ' ');
    assert_eq!(p.grid.cell(2, 0).c, ' ');
    assert_eq!(p.grid.cell(3, 0).c, 'l');
}

#[test]
fn erase_in_line_entire() {
    let mut p = make_parser(10, 5);
    p.process(b"hello");
    p.grid.cursor_col = 2;
    p.process(b"\x1b[2K");
    for col in 0..5 {
        assert_eq!(p.grid.cell(col, 0).c, ' ');
    }
}

// ── SGR — untested branches ───────────────────────────────────────────────────

#[test]
fn sgr_bold_dim_off_code_22() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1;2m"); // bold + dim
    p.process(b"\x1b[22m"); // turn both off
    assert!(!p.grid.bold);
    assert!(!p.grid.dim);
}

#[test]
fn sgr_underline_off_code_24() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4m");
    p.process(b"\x1b[24m");
    assert!(!p.grid.underline);
}

#[test]
fn sgr_underline_style_subparam_enables() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4:3m"); // curly underline
    assert!(p.grid.underline);
}

#[test]
fn sgr_underline_subparam_zero_disables() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4:3m");
    p.process(b"\x1b[4:0m"); // style "none" turns underline off
    assert!(!p.grid.underline);
}

#[test]
fn sgr_underline_subparam_zero_disables_within_group() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4m");
    p.process(b"\x1b[1;4:0;3m"); // mixed params around the colon form
    assert!(!p.grid.underline);
    assert!(p.grid.bold);
    assert!(p.grid.italic);
}

#[test]
fn sgr_underline_colon_style_does_not_leak_into_italic() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4:3m"); // the ":3" must not be read as SGR 3
    assert!(!p.grid.italic);
}

#[test]
fn sgr_truecolor_colon_form_foreground() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[38:2:255:128:0m");
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).fg, Color::rgb(255, 128, 0));
}

#[test]
fn sgr_truecolor_colon_form_with_colorspace_id() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[38:2::255:128:0m");
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).fg, Color::rgb(255, 128, 0));
}

#[test]
fn sgr_256_colon_form_background() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[48:5:21m");
    p.process(b"X");
    let expected = color256(21, &[Color::BLACK; 16]);
    assert_eq!(p.grid.cell(0, 0).bg, expected);
}

#[test]
fn sgr_256_color_foreground() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[38;5;196m"); // color index 196
    p.process(b"X");
    // 196 = 16 + (5*36 + 0*6 + 0) = 16+180 = 196 → r=5,g=0,b=0 → rgb(215,0,0)
    let expected = color256(196, &[Color::BLACK; 16]);
    assert_eq!(p.grid.cell(0, 0).fg, expected);
}

#[test]
fn sgr_256_color_background() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[48;5;21m"); // color index 21
    p.process(b"X");
    let expected = color256(21, &[Color::BLACK; 16]);
    assert_eq!(p.grid.cell(0, 0).bg, expected);
}

#[test]
fn sgr_truecolor_foreground() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[38;2;255;128;0m");
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).fg, Color::rgb(255, 128, 0));
}

#[test]
fn sgr_truecolor_background() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[48;2;10;20;30m");
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).bg, Color::rgb(10, 20, 30));
}

#[test]
fn sgr_default_fg_code_39() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[31m"); // red fg
    p.process(b"\x1b[39m"); // reset to default
    assert_eq!(p.grid.fg, p.grid.default_fg);
}

#[test]
fn sgr_default_bg_code_49() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[41m"); // red bg
    p.process(b"\x1b[49m"); // reset to default
    assert_eq!(p.grid.bg, p.grid.default_bg);
}

#[test]
fn sgr_bright_foreground() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[90m"); // bright black fg
    assert_eq!(p.grid.fg, p.grid.palette[8]);
}

#[test]
fn sgr_bright_background() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[100m"); // bright black bg
    assert_eq!(p.grid.bg, p.grid.palette[8]);
}

// ── Scroll / insert / delete line ────────────────────────────────────────────

#[test]
fn csi_scroll_up_s() {
    let mut p = make_parser(5, 4);
    p.process(b"AAAAA");
    p.process(b"\x1b[2S"); // scroll up 2
    assert_eq!(p.grid.scrollback_len(), 2);
}

#[test]
fn csi_scroll_down_t() {
    let mut p = make_parser(5, 4);
    p.grid.cursor_row = 1;
    p.process(b"AAAAA");
    p.grid.cursor_row = 1;
    p.grid.cursor_col = 0;
    p.process(b"\x1b[1T"); // scroll down 1
    assert_eq!(p.grid.cell(0, 2).c, 'A');
}

#[test]
fn csi_insert_line_l() {
    let mut p = make_parser(5, 5);
    p.process(b"AAAAA\r\nBBBBB");
    p.grid.cursor_row = 0;
    p.grid.cursor_col = 0;
    p.process(b"\x1b[1L"); // insert 1 line at row 0
    assert_eq!(p.grid.cell(0, 0).c, ' ');
    assert_eq!(p.grid.cell(0, 1).c, 'A');
}

#[test]
fn csi_delete_line_m() {
    let mut p = make_parser(5, 5);
    p.process(b"AAAAA\r\nBBBBB");
    p.grid.cursor_row = 0;
    p.grid.cursor_col = 0;
    p.process(b"\x1b[1M"); // delete 1 line at row 0
    assert_eq!(p.grid.cell(0, 0).c, 'B');
}

// ── OSC 8 hyperlink ──────────────────────────────────────────────────────────

#[test]
fn osc8_hyperlink_sets_url_on_cells() {
    let mut p = make_parser(20, 5);
    p.process(b"\x1b]8;;https://example.com\x07");
    p.process(b"link");
    p.process(b"\x1b]8;;\x07"); // close
    assert!(p.grid.cell(0, 0).url.is_some());
    assert_eq!(
        p.grid.cell(0, 0).url.as_deref().map(|s| s.as_str()),
        Some("https://example.com")
    );
    assert!(p.grid.cell(4, 0).url.is_none());
}

// ── color256 rgb cube ────────────────────────────────────────────────────────

#[test]
fn color256_rgb_cube() {
    let palette = [Color::BLACK; 16];
    // index 16 = r=0,g=0,b=0 in the 6x6x6 cube → all zero → rgb(0,0,0)
    assert_eq!(color256(16, &palette), Color::rgb(0, 0, 0));
    // index 231 = last cube entry = r=5,g=5,b=5 → f(5)=55+5*40=255
    assert_eq!(color256(231, &palette), Color::rgb(255, 255, 255));
}

// ── SGR reset (code 0) inside multi-param sequence ───────────────────────────

#[test]
fn sgr_reset_code_zero_in_multi_param_sequence() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1;0;4m"); // bold, then reset (0), then underline
    assert!(!p.grid.bold); // reset cleared bold
    assert!(p.grid.underline); // underline set after reset
}

// ── Scroll region with single param (p1 defaults to rows-1) ──────────────────

#[test]
fn scroll_region_single_param_uses_full_height() {
    let mut p = make_parser(10, 10);
    p.process(b"\x1b[3r"); // top=3, no bottom param → bottom=rows-1
    assert_eq!(p.grid.scroll_top, 2);
    assert_eq!(p.grid.scroll_bottom, 9);
}

// ── ESC M: reverse index ──────────────────────────────────────────────────────

#[test]
fn reverse_index_moves_cursor_up() {
    let mut p = make_parser(10, 5);
    p.grid.cursor_row = 2;
    p.process(b"\x1bM");
    assert_eq!(p.grid.cursor_row, 1);
}

#[test]
fn reverse_index_at_scroll_top_scrolls_content_down() {
    let mut p = make_parser(10, 5);
    p.process(b"AAAAA");
    p.grid.cursor_row = 0;
    p.grid.cursor_col = 0;
    p.process(b"\x1bM"); // at scroll_top → scroll_down(1)
    assert_eq!(p.grid.cell(0, 1).c, 'A');
    assert_eq!(p.grid.cell(0, 0).c, ' ');
}

// ── Additional edge cases ─────────────────────────────────────────────────────

#[test]
fn crlf_moves_to_col_zero_next_row() {
    let mut p = make_parser(10, 5);
    p.process(b"AB\r\n");
    assert_eq!(p.grid.cursor_col, 0);
    assert_eq!(p.grid.cursor_row, 1);
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, 'B');
}

#[test]
fn cursor_position_clamps_to_grid_bounds() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[999;999H");
    assert_eq!(p.grid.cursor_row, 4);
    assert_eq!(p.grid.cursor_col, 9);
}

#[test]
fn nul_byte_is_ignored() {
    let mut p = make_parser(10, 5);
    p.process(b"A\x00B");
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, 'B');
    assert_eq!(p.grid.cursor_col, 2);
}

#[test]
fn sgr_bold_persists_across_chars() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1mAB\x1b[0mC");
    assert!(p.grid.cell(0, 0).bold);
    assert!(p.grid.cell(1, 0).bold);
    assert!(!p.grid.cell(2, 0).bold);
}

#[test]
fn cursor_up_clamps_at_scroll_top() {
    let mut p = make_parser(10, 5);
    p.grid.scroll_top = 2;
    p.grid.cursor_row = 2;
    p.process(b"\x1b[10A");
    assert_eq!(p.grid.cursor_row, 0);
}

#[test]
fn cursor_down_clamps_at_last_row() {
    let mut p = make_parser(10, 5);
    p.grid.cursor_row = 3;
    p.process(b"\x1b[10B");
    assert_eq!(p.grid.cursor_row, 4);
}

#[test]
fn cha_clamps_to_last_col() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[999G");
    assert_eq!(p.grid.cursor_col, 9);
}

#[test]
fn multiple_scroll_ups_accumulate_scrollback() {
    let mut p = make_parser(5, 3);
    p.process(b"line1\r\nline2\r\nline3\r\nline4\r\n");
    assert!(p.grid.scrollback_len() > 0);
}

#[test]
fn sgr_underline_off_code_24_clears_underline() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[4m");
    assert!(p.grid.underline);
    p.process(b"\x1b[24m");
    assert!(!p.grid.underline);
}

#[test]
fn dcs_sequence_hook_put_unhook_do_not_panic() {
    // DCS: \x1bP<data>\x1b\\ — exercises hook(), put(), and unhook()
    let mut p = make_parser(10, 5);
    p.process(b"\x1bPhello\x1b\\");
    // No assertion beyond "did not panic"; parser should remain usable
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).c, 'X');
}

#[test]
fn osc_title_empty_string_clears_title() {
    let mut p = make_parser(10, 5);
    // Set a title first
    p.process(b"\x1b]2;my title\x07");
    assert_eq!(p.grid.osc_title.as_deref(), Some("my title"));
    // Send OSC with empty title — should clear to None
    p.process(b"\x1b]2;\x07");
    assert!(p.grid.osc_title.is_none());
}

#[test]
fn dsr_reports_cursor_position() {
    let mut p = make_parser(80, 24);
    // Move cursor to row 3, col 5 (0-indexed), then send DSR
    p.process(b"\x1b[4;6H"); // CSI 4;6 H → row=3, col=5 (1-indexed input)
    p.process(b"\x1b[6n"); // CSI 6 n → DSR request
    assert_eq!(p.grid.pending_responses, b"\x1b[4;6R");
}

#[test]
fn dsr_reports_origin_when_at_home() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[6n");
    assert_eq!(p.grid.pending_responses, b"\x1b[1;1R");
}

#[test]
fn da_responds_with_vt100_attributes() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[c"); // CSI c → DA request (p0 defaults to 0)
    assert_eq!(p.grid.pending_responses, b"\x1b[?1;0c");
}

#[test]
fn da_explicit_zero_responds_with_vt100_attributes() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[0c"); // CSI 0 c → DA request
    assert_eq!(p.grid.pending_responses, b"\x1b[?1;0c");
}

#[test]
fn dsr_accumulates_with_other_responses() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[6n\x1b[c"); // DSR followed immediately by DA
    assert_eq!(p.grid.pending_responses, b"\x1b[1;1R\x1b[?1;0c");
}

#[test]
fn decsc_saves_and_decrc_restores_cursor_position() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H"); // move to row 4, col 9
    p.process(b"\x1b7"); // DECSC
    p.process(b"\x1b[1;1H"); // move away
    p.process(b"\x1b8"); // DECRC
    assert_eq!(p.grid.cursor_row, 4);
    assert_eq!(p.grid.cursor_col, 9);
}

#[test]
fn decsc_saves_and_decrc_restores_sgr_attributes() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[1;4;7m"); // bold + underline + reverse
    p.process(b"\x1b7"); // DECSC
    p.process(b"\x1b[0m"); // reset SGR
    assert!(!p.grid.bold);
    assert!(!p.grid.underline);
    assert!(!p.grid.reverse);
    p.process(b"\x1b8"); // DECRC
    assert!(p.grid.bold);
    assert!(p.grid.underline);
    assert!(p.grid.reverse);
}

#[test]
fn decsc_saves_and_decrc_restores_colors() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[31m"); // red foreground
    p.process(b"\x1b[42m"); // green background
    let saved_fg = p.grid.fg;
    let saved_bg = p.grid.bg;
    p.process(b"\x1b7"); // DECSC
    p.process(b"\x1b[0m"); // reset
    p.process(b"\x1b8"); // DECRC
    assert_eq!(p.grid.fg, saved_fg);
    assert_eq!(p.grid.bg, saved_bg);
}

#[test]
fn decrc_without_decsc_is_noop() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H");
    p.process(b"\x1b8"); // DECRC with no prior DECSC — should do nothing
    assert_eq!(p.grid.cursor_row, 4);
    assert_eq!(p.grid.cursor_col, 9);
}

#[test]
fn decsc_decrc_clamps_cursor_to_resized_grid() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[20;70H"); // row 19, col 69
    p.process(b"\x1b7"); // DECSC
    p.grid.resize(40, 10); // shrink grid
    p.process(b"\x1b8"); // DECRC — must clamp
    assert!(p.grid.cursor_row <= 9);
    assert!(p.grid.cursor_col <= 39);
}

#[test]
fn sgr_italic_on_sets_italic() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[3m");
    assert!(p.grid.italic);
}

#[test]
fn sgr_italic_off_clears_italic() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[3m");
    p.process(b"\x1b[23m");
    assert!(!p.grid.italic);
}

#[test]
fn sgr_reset_clears_italic() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[3m");
    p.process(b"\x1b[0m");
    assert!(!p.grid.italic);
}

#[test]
fn write_char_stamps_italic_on_cell() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[3m");
    p.process(b"A");
    assert!(p.grid.cell(0, 0).italic);
}

#[test]
fn write_char_no_italic_by_default() {
    let mut p = make_parser(80, 24);
    p.process(b"A");
    assert!(!p.grid.cell(0, 0).italic);
}

#[test]
fn decscusr_block_variants_set_block_shape() {
    let mut p = make_parser(80, 24);
    for code in [0u16, 1, 2] {
        p.process(format!("\x1b[{} q", code).as_bytes());
        assert_eq!(
            p.grid.cursor_shape,
            super::super::grid::CursorShape::Block,
            "code {code}"
        );
    }
}

#[test]
fn decscusr_underline_variants_set_underline_shape() {
    let mut p = make_parser(80, 24);
    for code in [3u16, 4] {
        p.process(format!("\x1b[{} q", code).as_bytes());
        assert_eq!(
            p.grid.cursor_shape,
            super::super::grid::CursorShape::Underline,
            "code {code}"
        );
    }
}

#[test]
fn decscusr_beam_variants_set_beam_shape() {
    let mut p = make_parser(80, 24);
    for code in [5u16, 6] {
        p.process(format!("\x1b[{} q", code).as_bytes());
        assert_eq!(
            p.grid.cursor_shape,
            super::super::grid::CursorShape::Beam,
            "code {code}"
        );
    }
}

#[test]
fn decscusr_zero_resets_to_default_cursor_shape() {
    use super::super::grid::CursorShape;
    let mut p = make_parser(80, 24);
    p.grid.default_cursor_shape = CursorShape::Beam;
    p.process(b"\x1b[2 q"); // explicit block
    assert_eq!(p.grid.cursor_shape, CursorShape::Block);
    p.process(b"\x1b[0 q"); // reset to configured default
    assert_eq!(p.grid.cursor_shape, CursorShape::Beam);
}

#[test]
fn decscusr_resets_to_block_on_alternate_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5 q"); // beam
    p.process(b"\x1b[?1049h"); // enter alt screen (resets shape)
    assert_eq!(p.grid.cursor_shape, super::super::grid::CursorShape::Block);
}

#[test]
fn sgr_overline_on_sets_overline() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[53m");
    assert!(p.grid.overline);
}

#[test]
fn sgr_overline_off_clears_overline() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[53m");
    p.process(b"\x1b[55m");
    assert!(!p.grid.overline);
}

#[test]
fn sgr_reset_clears_overline() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[53m");
    p.process(b"\x1b[0m");
    assert!(!p.grid.overline);
}

#[test]
fn write_char_stamps_overline_on_cell() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[53m");
    p.process(b"A");
    assert!(p.grid.cell(0, 0).overline);
}

#[test]
fn osc52_write_decodes_base64_to_pending_clipboard_write() {
    let mut p = make_parser(80, 24);
    // "hello" in base64 is "aGVsbG8="
    p.process(b"\x1b]52;c;aGVsbG8=\x07");
    assert_eq!(p.grid.pending_clipboard_write.as_deref(), Some("hello"));
}

#[test]
fn osc52_read_request_sets_pending_clipboard_read() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]52;c;?\x07");
    assert!(p.grid.pending_clipboard_read);
}

#[test]
fn osc52_invalid_base64_does_not_set_pending_write() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]52;c;not!valid!base64!!!\x07");
    assert!(p.grid.pending_clipboard_write.is_none());
}

#[test]
fn osc52_write_with_st_terminator() {
    let mut p = make_parser(80, 24);
    // Same as write test but using ST (ESC \) instead of BEL
    p.process(b"\x1b]52;c;aGVsbG8=\x1b\\");
    assert_eq!(p.grid.pending_clipboard_write.as_deref(), Some("hello"));
}

#[test]
fn osc52_write_handles_payload_larger_than_1kb() {
    let mut p = make_parser(80, 24);
    // ~1 KB of text -> ~1.3 KB of base64, past vte's 1024-byte OSC buffer
    let text = "x".repeat(981);
    let encoded = BASE64.encode(text.as_bytes());
    let mut seq = b"\x1b]52;c;".to_vec();
    seq.extend_from_slice(encoded.as_bytes());
    seq.extend_from_slice(b"\x07");
    p.process(&seq);
    assert_eq!(
        p.grid.pending_clipboard_write.as_deref(),
        Some(text.as_str())
    );
}

#[test]
fn dec_line_drawing_box_chars() {
    let mut p = make_parser(80, 24);
    // ESC ( 0 activates DEC Special Graphics; l q k / x x / m q j draws a box
    p.process(b"\x1b(0lqk\r\nmqj\x1b(B");
    // row 0: ┌─┐
    assert_eq!(p.grid.cell(0, 0).c, '┌');
    assert_eq!(p.grid.cell(1, 0).c, '─');
    assert_eq!(p.grid.cell(2, 0).c, '┐');
    // row 1: └─┘
    assert_eq!(p.grid.cell(0, 1).c, '└');
    assert_eq!(p.grid.cell(1, 1).c, '─');
    assert_eq!(p.grid.cell(2, 1).c, '┘');
}

#[test]
fn dec_line_drawing_off_restores_ascii() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b(0q\x1b(Bq");
    assert_eq!(p.grid.cell(0, 0).c, '─'); // in drawing mode
    assert_eq!(p.grid.cell(1, 0).c, 'q'); // back to ASCII
}

#[test]
fn dec_line_drawing_reset_on_alt_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b(0"); // activate
    assert!(p.grid.charset_drawing);
    p.process(b"\x1b[?1049h"); // enter alt screen — should reset
    assert!(!p.grid.charset_drawing);
}

#[test]
fn focus_report_enabled_by_1004h() {
    let mut p = make_parser(80, 24);
    assert!(!p.grid.focus_report);
    p.process(b"\x1b[?1004h");
    assert!(p.grid.focus_report);
}

#[test]
fn focus_report_disabled_by_1004l() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?1004h");
    assert!(p.grid.focus_report);
    p.process(b"\x1b[?1004l");
    assert!(!p.grid.focus_report);
}

#[test]
fn focus_report_off_by_default() {
    let p = make_parser(80, 24);
    assert!(!p.grid.focus_report);
}

#[test]
fn ris_resets_cursor_and_cells() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[3;5Hhello");
    p.process(b"\x1bc");
    assert_eq!(p.grid.cursor_col, 0);
    assert_eq!(p.grid.cursor_row, 0);
    assert_eq!(p.grid.cell(4, 2).c, ' ');
}

#[test]
fn ris_resets_sgr() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[1;3;4mX");
    p.process(b"\x1bc");
    assert!(!p.grid.bold);
    assert!(!p.grid.italic);
    assert!(!p.grid.underline);
}

#[test]
fn ris_clears_scrollback() {
    let mut p = make_parser(10, 3);
    for _ in 0..10 {
        p.process(b"line\n");
    }
    assert!(p.grid.scrollback_len() > 0);
    p.process(b"\x1bc");
    assert_eq!(p.grid.scrollback_len(), 0);
}

#[test]
fn ris_exits_alternate_screen() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?1049h");
    assert!(p.grid.in_alternate_screen());
    p.process(b"\x1bc");
    assert!(!p.grid.in_alternate_screen());
}

#[test]
fn autowrap_on_by_default() {
    let p = make_parser(10, 5);
    assert!(p.grid.autowrap);
}

#[test]
fn autowrap_disabled_by_7l() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?7l");
    assert!(!p.grid.autowrap);
}

#[test]
fn autowrap_enabled_by_7h() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?7l");
    p.process(b"\x1b[?7h");
    assert!(p.grid.autowrap);
}

#[test]
fn autowrap_off_cursor_stays_at_margin() {
    let mut p = make_parser(5, 3);
    p.process(b"\x1b[?7l");
    p.process(b"ABCDEFGH"); // 8 chars into a 5-col terminal
    // cursor must stay in row 0 (no wrap)
    assert_eq!(p.grid.cursor_row, 0);
    // cursor must be clamped to last column
    assert_eq!(p.grid.cursor_col, 4);
}

#[test]
fn autowrap_off_overwrites_last_cell() {
    let mut p = make_parser(5, 3);
    p.process(b"\x1b[?7l");
    p.process(b"ABCDE"); // fills the line exactly
    p.process(b"X"); // must overwrite last cell, not wrap
    assert_eq!(p.grid.cell(4, 0).c, 'X');
    assert_eq!(p.grid.cursor_row, 0);
}

#[test]
fn autowrap_on_wraps_normally() {
    let mut p = make_parser(5, 3);
    p.process(b"ABCDEF"); // 6 chars: wraps after 5
    assert_eq!(p.grid.cursor_row, 1);
    assert_eq!(p.grid.cell(0, 1).c, 'F');
}

// --- DCS / Sixel tests ---

#[test]
fn dcs_sixel_sequence_stores_image_in_grid() {
    // Minimal sixel: DCS 0;0;0 q #0;2;255;0;0 @ ST
    // '#0;2;255;0;0' = define color 0 as red; '@' = bit 0 set → 1 pixel at (0,0)
    let mut p = make_parser(80, 24);
    p.process(b"\x1bP0;0;0q#0;2;255;0;0@\x1b\\");
    assert_eq!(p.grid.images.len(), 1, "one image should be stored");
    let img = &p.grid.images[0];
    assert!(img.width >= 1);
    assert!(img.height >= 1);
}

#[test]
fn dcs_sixel_anchored_at_cursor_position() {
    let mut p = make_parser(80, 24);
    // Move cursor to row 4, col 9 (CSI 5;10 H = row 5, col 10, 1-indexed)
    p.process(b"\x1b[5;10H");
    p.process(b"\x1bP0;0;0q@\x1b\\");
    assert_eq!(p.grid.images.len(), 1);
    assert_eq!(p.grid.images[0].col, 9, "anchored at cursor_col");
    assert_eq!(p.grid.images[0].row, 4, "anchored at cursor_row");
}

#[test]
fn dcs_clear_screen_clears_images() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1bP0;0;0q@\x1b\\");
    assert_eq!(p.grid.images.len(), 1);
    p.process(b"\x1b[2J"); // ED 2 → clear_screen()
    assert!(p.grid.images.is_empty(), "images cleared by clear_screen");
}

#[test]
fn dcs_alternate_screen_enter_clears_images() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1bP0;0;0q@\x1b\\");
    assert_eq!(p.grid.images.len(), 1);
    p.process(b"\x1b[?1049h"); // enter alternate screen
    assert!(
        p.grid.images.is_empty(),
        "images cleared on alt-screen enter"
    );
}

#[test]
fn dcs_alternate_screen_exit_clears_images() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?1049h"); // enter alt screen
    p.process(b"\x1bP0;0;0q@\x1b\\"); // add image in alt screen
    assert_eq!(p.grid.images.len(), 1);
    p.process(b"\x1b[?1049l"); // exit alt screen
    assert!(
        p.grid.images.is_empty(),
        "images cleared on alt-screen exit"
    );
}

#[test]
fn dcs_unknown_sequence_does_not_crash_and_leaves_grid_clean() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1bP$qm\x1b\\"); // DECRQSS: DCS $ q m ST — unknown DCS
    assert_eq!(p.grid.images.len(), 0, "unknown DCS adds no images");
    p.process(b"X");
    assert_eq!(p.grid.cell(0, 0).c, 'X', "grid usable after unknown DCS");
}

#[test]
fn dcs_multiple_sixel_images_accumulate() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1bP0;0;0q@\x1b\\");
    p.process(b"\x1bP0;0;0q@\x1b\\");
    assert_eq!(p.grid.images.len(), 2, "two images should accumulate");
}

// ── param_or_one ─────────────────────────────────────────────────────────────

#[test]
fn param_or_one_zero_returns_one() {
    assert_eq!(super::param_or_one(0), 1);
}

#[test]
fn param_or_one_nonzero_returns_value() {
    assert_eq!(super::param_or_one(5), 5);
    assert_eq!(super::param_or_one(100), 100);
}

#[test]
fn osc133_prompt_states_track_shell_state() {
    use super::super::grid::ShellState;
    let mut p = make_parser(80, 24);

    p.process(b"\x1b]133;A\x07");
    assert_eq!(p.grid.shell_state, ShellState::PromptStart);

    p.process(b"\x1b]133;B\x07");
    assert_eq!(p.grid.shell_state, ShellState::Prompt);

    p.process(b"\x1b]133;C\x07");
    assert_eq!(p.grid.shell_state, ShellState::Running);
}

#[test]
fn osc133_d_with_code_sets_exit_code() {
    use super::super::grid::ShellState;
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;D;1\x07");
    assert_eq!(p.grid.shell_state, ShellState::Finished);
    assert_eq!(p.grid.last_exit_code, Some(1));
}

#[test]
fn osc133_d_without_code_clears_exit_code() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;D\x07");
    assert_eq!(p.grid.last_exit_code, None);
}

#[test]
fn osc133_a_clears_previous_exit_code() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;D;127\x07");
    assert_eq!(p.grid.last_exit_code, Some(127));
    // A new prompt resets the exit-code badge.
    p.process(b"\x1b]133;A\x07");
    assert_eq!(p.grid.last_exit_code, None);
}

#[test]
fn osc133_unknown_subcommand_is_ignored() {
    use super::super::grid::ShellState;
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;Z\x07");
    assert_eq!(p.grid.shell_state, ShellState::Unknown);
}

#[test]
fn osc777_notify_sets_pending_notification() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]777;notify;Build done;exit 0\x07");
    assert_eq!(
        p.grid.pending_notification,
        Some(("Build done".to_string(), "exit 0".to_string()))
    );
}

#[test]
fn osc777_without_notify_keyword_is_ignored() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]777;other;Title;Body\x07");
    assert!(p.grid.pending_notification.is_none());
}

#[test]
fn rep_repeats_last_printed_char() {
    let mut p = make_parser(10, 3);
    p.process(b"X\x1b[3b"); // print 'X', then REP 3 → total 4 'X'
    for col in 0..4 {
        assert_eq!(p.grid.cell(col, 0).c, 'X');
    }
    assert_eq!(p.grid.cell(4, 0).c, ' ');
    assert_eq!(p.grid.cursor_col, 4);
}

#[test]
fn rep_without_param_repeats_once() {
    let mut p = make_parser(10, 3);
    p.process(b"A\x1b[b"); // REP with no param → repeat once → 2 'A'
    assert_eq!(p.grid.cell(0, 0).c, 'A');
    assert_eq!(p.grid.cell(1, 0).c, 'A');
    assert_eq!(p.grid.cell(2, 0).c, ' ');
}

#[test]
fn rep_with_no_prior_char_is_noop() {
    let mut p = make_parser(10, 3);
    p.process(b"\x1b[5b"); // REP before any print → nothing happens, no panic
    assert_eq!(p.grid.cell(0, 0).c, ' ');
    assert_eq!(p.grid.cursor_col, 0);
}

#[test]
fn rep_repeats_most_recent_char_only() {
    let mut p = make_parser(10, 3);
    p.process(b"ab\x1b[2b"); // 'a','b', then repeat 'b' twice
    assert_eq!(p.grid.cell(0, 0).c, 'a');
    assert_eq!(p.grid.cell(1, 0).c, 'b');
    assert_eq!(p.grid.cell(2, 0).c, 'b');
    assert_eq!(p.grid.cell(3, 0).c, 'b');
    assert_eq!(p.grid.cell(4, 0).c, ' ');
}

#[test]
fn osc_133_d_with_a_code_queues_it_for_the_main_thread() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;D;2\x07");
    assert_eq!(p.grid.pending_command_exit, Some(2));
    // A later success replaces it: the latest result is what gets reported.
    p.process(b"\x1b]133;D;0\x07");
    assert_eq!(p.grid.pending_command_exit, Some(0));
}

#[test]
fn osc_133_d_without_a_code_queues_nothing() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]133;D\x07");
    assert_eq!(p.grid.pending_command_exit, None);
    // Prompt and command start do not report a result either.
    p.process(b"\x1b]133;A\x07\x1b]133;B\x07\x1b]133;C\x07");
    assert_eq!(p.grid.pending_command_exit, None);
}

#[test]
fn osc10_query_reports_foreground() {
    let mut p = make_parser(80, 24);
    // make_parser seeds fg = Color::WHITE (#d8d8d8).
    p.process(b"\x1b]10;?\x1b\\");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]10;rgb:d8d8/d8d8/d8d8\x1b\\"
    );
}

#[test]
fn osc11_query_reports_background() {
    let mut p = make_parser(80, 24);
    // make_parser seeds bg = Color::BLACK (#1e1e2e).
    p.process(b"\x1b]11;?\x1b\\");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\"
    );
}

#[test]
fn osc_color_set_is_ignored() {
    let mut p = make_parser(80, 24);
    // A *set* request (not `?`) must not produce a response.
    p.process(b"\x1b]10;#ff0000\x1b\\");
    assert!(p.grid.pending_responses.is_empty());
}

#[test]
fn synchronized_output_records_when_it_started_and_clears_on_reset() {
    let mut p = make_parser(10, 5);
    assert!(p.grid.synchronized_since.is_none());
    p.process(b"\x1b[?2026h");
    assert!(p.grid.synchronized_since.is_some());
    p.process(b"\x1b[?2026l");
    assert!(p.grid.synchronized_since.is_none());
    // A full reset (RIS) also drops a hold left behind by a crashed program.
    p.process(b"\x1b[?2026h\x1bc");
    assert!(!p.grid.synchronized_output);
    assert!(p.grid.synchronized_since.is_none());
}

#[test]
fn decrqm_reports_mode_state() {
    let mut p = make_parser(80, 24);
    // reset by default (2), set (1) without the query toggling it, reset after
    // disable (2), and unknown mode (0).
    p.process(b"\x1b[?2004$p\x1b[?2004h\x1b[?2004$p\x1b[?1000h\x1b[?1000l\x1b[?1000$p\x1b[?9999$p");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b[?2004;2$y\x1b[?2004;1$y\x1b[?1000;2$y\x1b[?9999;0$y"
    );
    assert!(p.grid.bracketed_paste);
}

#[test]
fn decrqm_reports_synchronized_output() {
    let mut p = make_parser(10, 5);
    p.process(b"\x1b[?2026$p");
    assert_eq!(p.grid.pending_responses, b"\x1b[?2026;2$y");
    p.grid.pending_responses.clear();
    p.process(b"\x1b[?2026h\x1b[?2026$p");
    assert_eq!(p.grid.pending_responses, b"\x1b[?2026;1$y");
}

// ── Tab stops (HT / HTS / TBC / CHT / CBT) ──────────────────────────────────

#[test]
fn hts_sets_a_tab_stop_that_ht_honours() {
    let mut p = make_parser(40, 5);
    // Stop at column 3 (0-based), then back to the start of the line.
    p.process(b"abc\x1bH\r\t");
    assert_eq!(p.grid.cursor_col, 3);
    // The default stops are still there.
    p.process(b"\t");
    assert_eq!(p.grid.cursor_col, 8);
}

#[test]
fn tbc_clears_the_stop_at_the_cursor() {
    let mut p = make_parser(40, 5);
    // `CSI g` at column 8, `CSI 0 g` at column 16.
    p.process(b"\x1b[9G\x1b[g\x1b[17G\x1b[0g\r\t");
    assert_eq!(p.grid.cursor_col, 24);
}

#[test]
fn tbc_3_clears_all_stops_so_ht_goes_to_the_last_column() {
    let mut p = make_parser(40, 5);
    p.process(b"\x1b[3g\t");
    assert_eq!(p.grid.cursor_col, 39);
    // New stops can be set on the now empty line.
    p.process(b"\x1b[6G\x1bH\r\t");
    assert_eq!(p.grid.cursor_col, 5);
}

#[test]
fn tbc_with_an_unknown_parameter_changes_nothing() {
    let mut p = make_parser(40, 5);
    p.process(b"\x1b[9G\x1b[2g\x1b[5g\r\t");
    assert_eq!(p.grid.cursor_col, 8);
}

#[test]
fn cht_moves_forward_n_stops() {
    let mut p = make_parser(80, 5);
    p.process(b"\x1b[I");
    assert_eq!(p.grid.cursor_col, 8);
    p.process(b"\x1b[0I");
    assert_eq!(p.grid.cursor_col, 16);
    p.process(b"\x1b[3I");
    assert_eq!(p.grid.cursor_col, 40);
    // Never past the last column.
    p.process(b"\x1b[500I");
    assert_eq!(p.grid.cursor_col, 79);
}

#[test]
fn cbt_moves_backward_n_stops() {
    let mut p = make_parser(80, 5);
    p.process(b"\x1b[30G\x1b[Z");
    assert_eq!(p.grid.cursor_col, 24);
    // From a stop, it goes to the previous one.
    p.process(b"\x1b[0Z");
    assert_eq!(p.grid.cursor_col, 16);
    p.process(b"\x1b[2Z");
    assert_eq!(p.grid.cursor_col, 0);
    p.process(b"\x1b[30G\x1b[500Z");
    assert_eq!(p.grid.cursor_col, 0);
}

#[test]
fn ht_at_the_last_column_stays_there() {
    let mut p = make_parser(10, 5);
    p.process(b"\t\t\t");
    assert_eq!(p.grid.cursor_col, 9);
    assert_eq!(p.grid.cursor_row, 0);
}

#[test]
fn ris_restores_default_tab_stops() {
    let mut p = make_parser(40, 5);
    p.process(b"\x1b[3g\x1b[4G\x1bH\x1bc\t");
    assert_eq!(p.grid.cursor_col, 8);
}

#[test]
fn tab_stops_are_shared_with_the_alternate_screen() {
    let mut p = make_parser(40, 5);
    p.process(b"\x1b[4G\x1bH\x1b[?1049h\t");
    assert_eq!(p.grid.cursor_col, 3);
    p.process(b"\x1b[?1049l\r\t");
    assert_eq!(p.grid.cursor_col, 3);
}

// ── SCOSC / SCORC (CSI s / CSI u) ───────────────────────────────────────────

#[test]
fn scosc_scorc_save_and_restore_the_position_only() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H\x1b[s\x1b[1m\x1b[20;40H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 9));
    // Attributes set after the save survive the restore.
    assert!(p.grid.bold);
    // The saved position can be restored again.
    p.process(b"\x1b[H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 9));
}

#[test]
fn scorc_without_a_save_does_nothing() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 9));
}

#[test]
fn scosc_is_separate_from_decsc() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[2;2H\x1b7\x1b[3;3H\x1b[s\x1b[9;9H\x1b8");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (1, 1));
    p.process(b"\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (2, 2));
}

#[test]
fn csi_s_with_parameters_is_not_a_save() {
    let mut p = make_parser(80, 24);
    // Save at (4, 9), then DECSLRM (`CSI Pl ; Pr s`) elsewhere must not
    // overwrite the saved position.
    p.process(b"\x1b[5;10H\x1b[s\x1b[20;40H\x1b[1;40s\x1b[5s\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 9));
}

#[test]
fn csi_u_of_the_keyboard_protocol_is_not_a_restore() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H\x1b[s\x1b[20;40H");
    // Push / pop / set / query flags and a key report: none restores.
    p.process(b"\x1b[>1u\x1b[>u\x1b[<u\x1b[<1u\x1b[=1;1u\x1b[?u\x1b[97;5u\x1b[13u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (19, 39));
    assert!(p.grid.pending_responses.is_empty());
    // Nor does `CSI > s` / `CSI ? s` save.
    p.process(b"\x1b[>s\x1b[?s\x1b[H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 9));
}

#[test]
fn scorc_clamps_to_a_smaller_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[20;70H\x1b[s");
    p.grid.resize(40, 10);
    p.process(b"\x1b[H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (9, 39));
}

#[test]
fn ris_forgets_the_scosc_position() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10H\x1b[s\x1bc\x1b[3;3H\x1b[u");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (2, 2));
}

// ── Origin mode (DECOM, ?6) ─────────────────────────────────────────────────

#[test]
fn decom_makes_cup_relative_to_the_scroll_region() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h");
    // Setting the mode homes the cursor to the top of the region.
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 0));
    p.process(b"\x1b[2;3H");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (5, 2));
    // HVP behaves like CUP.
    p.process(b"\x1b[3;4f");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (6, 3));
    // No parameters: home of the region.
    p.process(b"\x1b[H");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (4, 0));
}

#[test]
fn decom_confines_addressing_to_the_scroll_region() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1b[99;1H");
    assert_eq!(p.grid.cursor_row, 9);
    p.process(b"\x1b[99d");
    assert_eq!(p.grid.cursor_row, 9);
    p.process(b"\x1b[1d");
    assert_eq!(p.grid.cursor_row, 4);
    p.process(b"\x1b[3d");
    assert_eq!(p.grid.cursor_row, 6);
}

#[test]
fn decom_reset_homes_the_cursor_and_restores_absolute_addressing() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1b[3;3H\x1b[?6l");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (0, 0));
    p.process(b"\x1b[2;3H");
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (1, 2));
    p.process(b"\x1b[20d");
    assert_eq!(p.grid.cursor_row, 19);
}

#[test]
fn decom_without_a_scroll_region_addresses_the_whole_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?6h\x1b[24;1H");
    assert_eq!(p.grid.cursor_row, 23);
}

#[test]
fn cpr_is_relative_to_the_region_in_origin_mode() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1b[2;3H\x1b[6n");
    assert_eq!(p.grid.pending_responses, b"\x1b[2;3R");
    p.grid.pending_responses.clear();
    p.process(b"\x1b[?6l\x1b[6;3H\x1b[6n");
    assert_eq!(p.grid.pending_responses, b"\x1b[6;3R");
}

#[test]
fn decsc_decrc_save_and_restore_origin_mode() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1b[2;2H\x1b7\x1b[?6l\x1b8");
    assert!(p.grid.origin_mode);
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (5, 1));
    // And the other way round.
    p.process(b"\x1b[?6l\x1b7\x1b[?6h\x1b8");
    assert!(!p.grid.origin_mode);
}

#[test]
fn decrqm_reports_origin_mode() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?6$p\x1b[?6h\x1b[?6$p\x1b[?6l\x1b[?6$p");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b[?6;2$y\x1b[?6;1$y\x1b[?6;2$y"
    );
}

#[test]
fn ris_resets_origin_mode() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1bc\x1b[2;2H");
    assert!(!p.grid.origin_mode);
    assert_eq!(p.grid.cursor_row, 1);
}

#[test]
fn origin_mode_is_per_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[5;10r\x1b[?6h\x1b[?1049h");
    // The alternate screen starts with a full-screen region and absolute
    // addressing.
    assert!(!p.grid.origin_mode);
    p.process(b"\x1b[2;2H");
    assert_eq!(p.grid.cursor_row, 1);
    p.process(b"\x1b[?1049l");
    assert!(p.grid.origin_mode);
    p.process(b"\x1b[1;1H");
    assert_eq!(p.grid.cursor_row, 4);
}

// ── Reverse video (DECSCNM, ?5) ─────────────────────────────────────────────

#[test]
fn decscnm_sets_and_resets_reverse_video() {
    let mut p = make_parser(80, 24);
    assert!(!p.grid.reverse_video);
    p.process(b"\x1b[?5h");
    assert!(p.grid.reverse_video);
    // The cursor and the cells are untouched: only the renderer reacts.
    assert_eq!((p.grid.cursor_row, p.grid.cursor_col), (0, 0));
    p.process(b"\x1b[?5l");
    assert!(!p.grid.reverse_video);
}

#[test]
fn decrqm_reports_reverse_video() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?5$p\x1b[?5h\x1b[?5$p");
    assert_eq!(p.grid.pending_responses, b"\x1b[?5;2$y\x1b[?5;1$y");
}

#[test]
fn reverse_video_survives_the_alternate_screen_and_ends_with_ris() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?5h\x1b[?1049h");
    assert!(p.grid.reverse_video);
    p.process(b"\x1b[?1049l");
    assert!(p.grid.reverse_video);
    p.process(b"\x1bc");
    assert!(!p.grid.reverse_video);
}

// ── XTVERSION (CSI > q) ─────────────────────────────────────────────────────

#[test]
fn xtversion_reports_name_and_version() {
    let expected = format!("\x1bP>|mmterm {}\x1b\\", env!("MMTERM_VERSION"));
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[>q");
    assert_eq!(p.grid.pending_responses, expected.as_bytes());
    p.grid.pending_responses.clear();
    p.process(b"\x1b[>0q");
    assert_eq!(p.grid.pending_responses, expected.as_bytes());
}

#[test]
fn xtversion_ignores_other_parameters_and_forms() {
    let mut p = make_parser(80, 24);
    // Non-zero parameter, no `>` marker, and DECSCUSR must not reply.
    p.process(b"\x1b[>1q\x1b[q\x1b[0q\x1b[2 q");
    assert!(p.grid.pending_responses.is_empty());
}

// ── Palette: OSC 4 / OSC 104 ────────────────────────────────────────────────

fn make_palette_parser() -> TestParser {
    let mut palette = [Color::BLACK; 16];
    for (i, c) in palette.iter_mut().enumerate() {
        *c = Color::rgb(i as u8, 0x10 + i as u8, 0x20 + i as u8);
    }
    let mut p = make_parser(80, 24);
    p.grid.set_theme_palette(palette);
    p
}

#[test]
fn osc4_query_replies_in_16_bit_rgb() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;1;?\x1b\\");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]4;1;rgb:0101/1111/2121\x1b\\"
    );
}

#[test]
fn osc4_query_reply_uses_the_terminator_of_the_query() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;15;?\x07");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]4;15;rgb:0f0f/1f1f/2f2f\x07"
    );
}

#[test]
fn osc4_query_covers_the_256_color_table() {
    let mut p = make_palette_parser();
    // 196 is pure red in the color cube, 232 the darkest gray.
    p.process(b"\x1b]4;196;?\x1b\\\x1b]4;232;?\x1b\\");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]4;196;rgb:ffff/0000/0000\x1b\\\x1b]4;232;rgb:0808/0808/0808\x1b\\"
    );
}

#[test]
fn osc4_sets_an_entry_from_both_spec_forms() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;1;#ff8000\x1b\\");
    assert_eq!(p.grid.palette[1], Color::rgb(0xff, 0x80, 0x00));
    p.process(b"\x1b]4;2;rgb:12/34/56\x07");
    assert_eq!(p.grid.palette[2], Color::rgb(0x12, 0x34, 0x56));
    // The 16-bit form of the replies round-trips, and short forms scale.
    p.process(b"\x1b]4;3;rgb:abab/cdcd/efef\x07\x1b]4;4;rgb:f/0/8\x07");
    assert_eq!(p.grid.palette[3], Color::rgb(0xab, 0xcd, 0xef));
    assert_eq!(p.grid.palette[4], Color::rgb(0xff, 0x00, 0x88));
    // Nothing is answered to a set.
    assert!(p.grid.pending_responses.is_empty());
}

#[test]
fn osc4_new_color_is_used_by_sgr() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;1;#ff8000\x1b\\\x1b[31mX");
    assert_eq!(p.grid.cell(0, 0).fg, Color::rgb(0xff, 0x80, 0x00));
}

#[test]
fn osc4_handles_several_pairs_in_one_sequence() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;1;#010203;2;?;3;rgb:0a/0b/0c\x1b\\");
    assert_eq!(p.grid.palette[1], Color::rgb(1, 2, 3));
    assert_eq!(p.grid.palette[3], Color::rgb(0x0a, 0x0b, 0x0c));
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]4;2;rgb:0202/1212/2222\x1b\\"
    );
}

#[test]
fn osc4_ignores_bad_indices_and_specs() {
    let mut p = make_palette_parser();
    let before = p.grid.palette;
    p.process(b"\x1b]4;16;#ffffff\x1b\\"); // beyond the stored palette
    p.process(b"\x1b]4;256;?\x1b\\"); // beyond the table
    p.process(b"\x1b]4;x;#ffffff\x1b\\");
    p.process(b"\x1b]4;1;red\x1b\\");
    p.process(b"\x1b]4;1;#fff\x1b\\");
    p.process(b"\x1b]4;1;#gggggg\x1b\\");
    p.process(b"\x1b]4;1;rgb:12/34\x1b\\");
    p.process(b"\x1b]4;1;rgb:12/34/56/78\x1b\\");
    p.process(b"\x1b]4;1;rgb:12345/0/0\x1b\\");
    p.process(b"\x1b]4;1;rgb://\x1b\\");
    p.process(b"\x1b]4;1\x1b\\"); // index without a spec
    p.process(b"\x1b]4\x1b\\");
    assert_eq!(p.grid.palette, before);
    assert!(p.grid.pending_responses.is_empty());
}

#[test]
fn osc104_resets_one_entry() {
    let mut p = make_palette_parser();
    let theme = p.grid.palette;
    p.process(b"\x1b]4;1;#ffffff;2;#ffffff\x1b\\\x1b]104;1\x1b\\");
    assert_eq!(p.grid.palette[1], theme[1]);
    assert_eq!(p.grid.palette[2], Color::rgb(0xff, 0xff, 0xff));
}

#[test]
fn osc104_resets_several_entries_and_ignores_bad_ones() {
    let mut p = make_palette_parser();
    let theme = p.grid.palette;
    p.process(b"\x1b]4;1;#ffffff;2;#ffffff;3;#ffffff\x1b\\\x1b]104;1;99;x;3\x07");
    assert_eq!(p.grid.palette[1], theme[1]);
    assert_eq!(p.grid.palette[2], Color::rgb(0xff, 0xff, 0xff));
    assert_eq!(p.grid.palette[3], theme[3]);
}

#[test]
fn osc104_without_an_index_resets_everything() {
    let mut p = make_palette_parser();
    let theme = p.grid.palette;
    p.process(b"\x1b]4;1;#ffffff;9;#ffffff\x1b\\\x1b]104\x1b\\");
    assert_eq!(p.grid.palette, theme);
    p.process(b"\x1b]4;1;#ffffff\x1b\\\x1b]104;\x07");
    assert_eq!(p.grid.palette, theme);
}

#[test]
fn ris_resets_the_palette_to_the_theme() {
    let mut p = make_palette_parser();
    let theme = p.grid.palette;
    p.process(b"\x1b]4;1;#ffffff\x1b\\\x1bc");
    assert_eq!(p.grid.palette, theme);
}

#[test]
fn palette_changes_are_kept_across_the_alternate_screen() {
    let mut p = make_palette_parser();
    p.process(b"\x1b]4;1;#ffffff\x1b\\\x1b[?1049h\x1b[?1049l");
    assert_eq!(p.grid.palette[1], Color::rgb(0xff, 0xff, 0xff));
}

#[test]
fn osc10_and_osc11_queries_still_reply() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b]10;?\x1b\\\x1b]11;?\x1b\\");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b]10;rgb:d8d8/d8d8/d8d8\x1b\\\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\"
    );
}
