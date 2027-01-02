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

#[test]
fn alternate_scroll_is_on_by_default_and_toggled_by_1007() {
    let mut p = make_parser(80, 24);
    assert!(p.grid.alternate_scroll);
    p.process(b"\x1b[?1007l");
    assert!(!p.grid.alternate_scroll);
    p.process(b"\x1b[?1007h");
    assert!(p.grid.alternate_scroll);
}

#[test]
fn decrqm_reports_alternate_scroll() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?1007$p\x1b[?1007l\x1b[?1007$p\x1b[?1007h\x1b[?1007$p");
    assert_eq!(
        p.grid.pending_responses,
        b"\x1b[?1007;1$y\x1b[?1007;2$y\x1b[?1007;1$y"
    );
}

#[test]
fn full_reset_turns_alternate_scroll_back_on() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?1007l\x1bc");
    assert!(p.grid.alternate_scroll);
}

#[test]
fn alternate_scroll_survives_entering_and_leaving_the_alternate_screen() {
    let mut p = make_parser(80, 24);
    p.process(b"\x1b[?1007l\x1b[?1049h");
    assert!(p.grid.in_alternate_screen());
    assert!(!p.grid.alternate_scroll);
    p.process(b"\x1b[?1049l");
    assert!(!p.grid.alternate_scroll);
}

// --- OSC 1337 File (inline images) ---

use super::super::inline_image::tests::TINY_PNG;

/// `OSC 1337 ; File=<args>:<TINY_PNG>` terminated by `terminator`.
fn inline_image_seq(args: &str, terminator: &str) -> Vec<u8> {
    format!("\x1b]1337;File={args}:{TINY_PNG}{terminator}").into_bytes()
}

fn image_parser() -> TestParser {
    let p = make_parser(80, 24);
    p.grid.cell_px.set(10, 20);
    p
}

#[test]
fn osc_1337_inline_png_is_stored_at_its_own_size() {
    let mut p = image_parser();
    p.process(b"\x1b[5;10H");
    p.process(&inline_image_seq("inline=1", "\x07"));
    assert_eq!(p.grid.images.len(), 1);
    let img = &p.grid.images[0];
    assert_eq!((img.col, img.row), (9, 4), "anchored at the cursor");
    assert_eq!((img.width, img.height), (2, 2));
    assert_eq!(img.pixels.len(), 2 * 2 * 4);
    assert_eq!(&img.pixels[..4], &[255, 0, 0, 255], "first pixel is red");
    assert_eq!(img.pixels[15], 0, "last pixel is transparent");
}

#[test]
fn osc_1337_accepts_st_terminator_and_extra_arguments() {
    let mut p = image_parser();
    p.process(&inline_image_seq(
        "name=dGlueS5wbmc=;size=76;inline=1",
        "\x1b\\",
    ));
    assert_eq!(p.grid.images.len(), 1);
}

#[test]
fn osc_1337_size_in_cells_scales_the_image() {
    let mut p = image_parser();
    // 4 cells × 10 px wide, 3 rows × 20 px tall, stretched
    p.process(&inline_image_seq(
        "inline=1;width=4;height=3;preserveAspectRatio=0",
        "\x07",
    ));
    let img = &p.grid.images[0];
    assert_eq!((img.width, img.height), (40, 60));
    assert_eq!(img.pixels.len(), 40 * 60 * 4);
}

#[test]
fn osc_1337_size_keeps_proportions_by_default() {
    let mut p = image_parser();
    // box of 40×60 px; a square image fits as 40×40
    p.process(&inline_image_seq("inline=1;width=4;height=3", "\x07"));
    let img = &p.grid.images[0];
    assert_eq!((img.width, img.height), (40, 40));
}

#[test]
fn osc_1337_size_in_pixels_and_percent() {
    let mut p = image_parser();
    p.process(&inline_image_seq("inline=1;width=30px", "\x07"));
    assert_eq!((p.grid.images[0].width, p.grid.images[0].height), (30, 30));
    // 10% of 80 cols × 10 px = 80 px
    p.process(&inline_image_seq("inline=1;width=10%", "\x07"));
    assert_eq!((p.grid.images[1].width, p.grid.images[1].height), (80, 80));
}

#[test]
fn osc_1337_moves_the_cursor_past_the_image() {
    let mut p = image_parser();
    p.process(b"\x1b[2;3H"); // row 1, col 2
    // 50×50 px = 5 columns × 3 rows
    p.process(&inline_image_seq("inline=1;width=50px", "\x07"));
    assert_eq!(p.grid.cursor_row, 3);
    assert_eq!(p.grid.cursor_col, 7);
    // Text goes on right after the image.
    p.process(b"\r\nok");
    assert_eq!(p.grid.cell(0, 4).c, 'o');
}

#[test]
fn osc_1337_image_scrolls_with_the_text_and_is_dropped_off_screen() {
    let mut p = image_parser();
    p.process(&inline_image_seq("inline=1;width=20px", "\x07")); // 1 row
    p.process(b"\x1b[24;1H"); // last row
    p.process(b"\n");
    assert!(p.grid.images.is_empty(), "scrolled off the top");

    p.process(b"\x1b[3;1H");
    p.process(&inline_image_seq("inline=1;width=20px", "\x07"));
    p.process(b"\x1b[24;1H\n");
    assert_eq!(p.grid.images[0].row, 1);
}

#[test]
fn osc_1337_at_the_bottom_scrolls_to_make_room() {
    let mut p = image_parser();
    p.process(b"\x1b[24;1H");
    // 60 px tall = 3 rows on the last row
    p.process(&inline_image_seq("inline=1;height=60px", "\x07"));
    assert_eq!(p.grid.images[0].row, 21);
    assert_eq!(p.grid.cursor_row, 23);
    assert_eq!(p.grid.scrollback_len(), 2);
}

#[test]
fn osc_1337_cleared_with_the_screen_and_the_alternate_screen() {
    let mut p = image_parser();
    p.process(&inline_image_seq("inline=1", "\x07"));
    p.process(b"\x1b[2J");
    assert!(p.grid.images.is_empty());
    p.process(&inline_image_seq("inline=1", "\x07"));
    p.process(b"\x1b[?1049h");
    assert!(p.grid.images.is_empty());
    p.process(b"\x1b[?1049l");
    p.process(&inline_image_seq("inline=1", "\x07"));
    p.process(b"\x1bc"); // RIS
    assert!(p.grid.images.is_empty());
}

#[test]
fn osc_1337_without_inline_is_ignored() {
    let mut p = image_parser();
    p.process(&inline_image_seq("inline=0", "\x07"));
    p.process(&inline_image_seq("name=dGlueS5wbmc=;size=76", "\x07"));
    p.process(&inline_image_seq("inline=2", "\x07"));
    assert!(p.grid.images.is_empty());
    assert_eq!((p.grid.cursor_col, p.grid.cursor_row), (0, 0));
}

#[test]
fn osc_1337_malformed_requests_are_ignored() {
    let mut p = image_parser();
    let bad: [&[u8]; 9] = [
        b"\x1b]1337\x07",
        b"\x1b]1337;\x07",
        b"\x1b]1337;File=\x07",
        b"\x1b]1337;File=inline=1\x07",
        b"\x1b]1337;File=inline=1:\x07",
        b"\x1b]1337;File=inline=1:not base64 at all\x07",
        b"\x1b]1337;File=inline=1:aGVsbG8gd29ybGQ=\x07",
        b"\x1b]1337;File=inline=1:iVBORw0KGgoAAAANSUhEUgAAAAIAAAAC\x07",
        b"\x1b]1337;SetUserVar=foo=YmFy\x07",
    ];
    for seq in bad {
        p.process(seq);
        assert!(
            p.grid.images.is_empty(),
            "{:?}",
            String::from_utf8_lossy(seq)
        );
    }
    assert_eq!((p.grid.cursor_col, p.grid.cursor_row), (0, 0));
    // The parser is still in a sane state.
    p.process(b"ok");
    assert_eq!(p.grid.cell(0, 0).c, 'o');
}

#[test]
fn osc_1337_payload_larger_than_one_kib_survives_the_osc_buffer() {
    // A 64×64 PNG of noise does not compress: the OSC string is several KiB.
    use base64::engine::general_purpose::STANDARD;
    use image::ImageEncoder;
    let mut state = 0x2545_f491u32;
    let pixels: Vec<u8> = (0..64 * 64 * 4)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect();
    let mut file = Vec::new();
    image::codecs::png::PngEncoder::new(&mut file)
        .write_image(&pixels, 64, 64, image::ExtendedColorType::Rgba8)
        .expect("encode png");
    let payload = STANDARD.encode(&file);
    assert!(
        payload.len() > 8 * 1024,
        "payload is {} bytes",
        payload.len()
    );

    let mut p = image_parser();
    let seq = format!("\x1b]1337;File=inline=1:{payload}\x07").into_bytes();
    // Fed in small chunks, as the PTY delivers it.
    for chunk in seq.chunks(1000) {
        p.process(chunk);
    }
    assert_eq!(p.grid.images.len(), 1);
    assert_eq!((p.grid.images[0].width, p.grid.images[0].height), (64, 64));
    assert_eq!(p.grid.images[0].pixels, pixels);
}

#[test]
fn osc_1337_more_than_sixteen_parameters_is_ignored() {
    // The OSC parser keeps 16 parameters; a request with more loses its payload.
    let filler = "a=b;".repeat(16);
    let mut p = image_parser();
    p.process(&inline_image_seq(&format!("{filler}inline=1"), "\x07"));
    assert!(p.grid.images.is_empty());
}

#[test]
fn sixel_images_scroll_with_the_text_too() {
    let mut p = image_parser();
    p.process(b"\x1b[3;1H\x1bP0;0;0q@\x1b\\");
    assert_eq!(p.grid.images[0].row, 2);
    p.process(b"\x1b[24;1H\n");
    assert_eq!(p.grid.images[0].row, 1);
}
