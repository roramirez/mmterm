use super::*;

// ── SGR encoding ─────────────────────────────────────────────────────────────

#[test]
fn sgr_press_produces_capital_m() {
    let bytes = encode_mouse_event(0, 0, 0, false, true);
    assert!(bytes.ends_with(b"M"));
    assert!(bytes.starts_with(b"\x1b[<"));
}

#[test]
fn sgr_release_produces_lowercase_m() {
    let bytes = encode_mouse_event(0, 0, 0, true, true);
    assert!(bytes.ends_with(b"m"));
}

#[test]
fn sgr_encodes_1_indexed_col_and_row() {
    // col=2, row=3 → ";3;4M"
    let s = String::from_utf8(encode_mouse_event(0, 2, 3, false, true)).unwrap();
    assert!(s.contains(";3;4M"), "got: {s}");
}

#[test]
fn sgr_encodes_button() {
    // btn=2 → "\x1b[<2;..."
    let s = String::from_utf8(encode_mouse_event(2, 0, 0, false, true)).unwrap();
    assert!(s.starts_with("\x1b[<2;"), "got: {s}");
}

// ── X10 encoding ─────────────────────────────────────────────────────────────

#[test]
fn x10_starts_with_csi_m() {
    let bytes = encode_mouse_event(0, 0, 0, false, false);
    assert_eq!(&bytes[..3], b"\x1b[M");
    assert_eq!(bytes.len(), 6);
}

#[test]
fn x10_button_offset_by_32() {
    let bytes = encode_mouse_event(1, 0, 0, false, false);
    assert_eq!(bytes[3], 1 + 32);
}

#[test]
fn x10_col_offset_by_33() {
    // col=0 → byte = 0 + 1 + 32 = 33
    let bytes = encode_mouse_event(0, 0, 0, false, false);
    assert_eq!(bytes[4], 33);
}

#[test]
fn x10_row_offset_by_33() {
    let bytes = encode_mouse_event(0, 0, 0, false, false);
    assert_eq!(bytes[5], 33);
}

#[test]
fn x10_col_and_row_incremented() {
    // col=2, row=3 → col_byte = 2+1+32=35, row_byte = 3+1+32=36
    let bytes = encode_mouse_event(0, 2, 3, false, false);
    assert_eq!(bytes[4], 35);
    assert_eq!(bytes[5], 36);
}

#[test]
fn x10_release_ignored_for_encoding() {
    // X10 doesn't encode release differently — same byte sequence.
    let press = encode_mouse_event(0, 0, 0, false, false);
    let release = encode_mouse_event(0, 0, 0, true, false);
    assert_eq!(press, release);
}

// ── Trackpad scroll accumulation ─────────────────────────────────────────────

#[test]
fn small_pixel_deltas_do_not_scroll_until_a_cell_is_covered() {
    let mut acc = ScrollAccumulator::default();
    // 20 px cell: nine 2 px events stay inside the line, the tenth completes it.
    for _ in 0..9 {
        assert_eq!(acc.push_pixels(2.0, 20), 0);
    }
    assert_eq!(acc.push_pixels(2.0, 20), 1);
    assert_eq!(
        acc.push_pixels(2.0, 20),
        0,
        "remainder restarts after a line"
    );
}

#[test]
fn pixel_total_maps_to_lines_regardless_of_event_size() {
    let mut fine = ScrollAccumulator::default();
    let fine_lines: i32 = (0..100).map(|_| fine.push_pixels(1.0, 20)).sum();
    let mut coarse = ScrollAccumulator::default();
    let coarse_lines: i32 = (0..4).map(|_| coarse.push_pixels(25.0, 20)).sum();
    assert_eq!(fine_lines, 5);
    assert_eq!(coarse_lines, 5);
}

#[test]
fn large_pixel_delta_scrolls_several_lines_and_keeps_the_rest() {
    let mut acc = ScrollAccumulator::default();
    assert_eq!(acc.push_pixels(70.0, 20), 3);
    assert_eq!(
        acc.push_pixels(10.0, 20),
        1,
        "10 px left over + 10 px = one line"
    );
}

#[test]
fn downward_pixels_give_negative_lines() {
    let mut acc = ScrollAccumulator::default();
    assert_eq!(acc.push_pixels(-15.0, 20), 0);
    assert_eq!(acc.push_pixels(-15.0, 20), -1);
}

#[test]
fn reversing_direction_drops_the_pending_remainder() {
    let mut acc = ScrollAccumulator::default();
    assert_eq!(acc.push_pixels(19.0, 20), 0);
    // Without the reset, -19 would only cancel the pending +19.
    assert_eq!(acc.push_pixels(-19.0, 20), 0);
    assert_eq!(acc.push_pixels(-1.0, 20), -1);
}

#[test]
fn degenerate_pixel_input_is_ignored() {
    let mut acc = ScrollAccumulator::default();
    assert_eq!(acc.push_pixels(50.0, 0), 0, "zero cell height");
    assert_eq!(acc.push_pixels(f32::NAN, 20), 0);
    assert_eq!(acc.push_pixels(f32::INFINITY, 20), 0);
    assert_eq!(acc.push_pixels(20.0, 20), 1, "state is intact afterwards");
}

#[test]
fn wheel_notch_scrolls_at_least_one_line() {
    assert_eq!(wheel_notch_lines(1.0), 1);
    assert_eq!(wheel_notch_lines(-1.0), -1);
    assert_eq!(wheel_notch_lines(0.1), 1, "fractional notch still steps");
    assert_eq!(wheel_notch_lines(-0.1), -1);
    assert_eq!(wheel_notch_lines(2.5), 3);
    assert_eq!(wheel_notch_lines(0.0), 0);
    assert_eq!(wheel_notch_lines(f32::NAN), 0);
}

// ── Alternate scroll ─────────────────────────────────────────────────────────

fn wheel_ctx() -> WheelContext {
    // `less` in Insert mode: alternate screen, no mouse reporting.
    WheelContext {
        mouse_mode: 0,
        alt_screen: true,
        alternate_scroll: true,
        bypass: false,
        keys_to_program: true,
    }
}

#[test]
fn wheel_in_alt_screen_without_mouse_reporting_becomes_cursor_keys() {
    assert_eq!(wheel_target(wheel_ctx()), WheelTarget::CursorKeys);
}

#[test]
fn wheel_on_the_primary_screen_scrolls_the_viewport() {
    let ctx = WheelContext {
        alt_screen: false,
        ..wheel_ctx()
    };
    assert_eq!(wheel_target(ctx), WheelTarget::Viewport);
}

#[test]
fn mouse_reporting_takes_the_wheel_on_either_screen() {
    for mouse_mode in [1000, 1002, 1003] {
        for alt_screen in [false, true] {
            for bypass in [false, true] {
                let ctx = WheelContext {
                    mouse_mode,
                    alt_screen,
                    bypass,
                    ..wheel_ctx()
                };
                assert_eq!(wheel_target(ctx), WheelTarget::Report, "{ctx:?}");
            }
        }
    }
}

#[test]
fn shift_keeps_the_wheel_on_the_viewport_in_alt_screen() {
    let ctx = WheelContext {
        bypass: true,
        ..wheel_ctx()
    };
    assert_eq!(wheel_target(ctx), WheelTarget::Viewport);
}

#[test]
fn mode_1007_reset_turns_alternate_scroll_off() {
    let ctx = WheelContext {
        alternate_scroll: false,
        ..wheel_ctx()
    };
    assert_eq!(wheel_target(ctx), WheelTarget::Viewport);
}

#[test]
fn wheel_sends_no_keys_while_the_keyboard_is_not_with_the_program() {
    let ctx = WheelContext {
        keys_to_program: false,
        ..wheel_ctx()
    };
    assert_eq!(wheel_target(ctx), WheelTarget::Viewport);
}

#[test]
fn alt_scroll_sends_one_key_per_line() {
    assert_eq!(ALT_SCROLL_KEYS_PER_LINE, 1);
    assert_eq!(alt_scroll_key_count(1, 24), 1);
    assert_eq!(alt_scroll_key_count(-1, 24), 1);
    assert_eq!(alt_scroll_key_count(3, 24), 3);
    assert_eq!(alt_scroll_key_count(-7, 24), 7);
    assert_eq!(alt_scroll_key_count(0, 24), 0);
}

#[test]
fn alt_scroll_is_capped_at_one_screenful() {
    assert_eq!(alt_scroll_key_count(500, 24), 24);
    assert_eq!(alt_scroll_key_count(-500, 24), 24);
    assert_eq!(alt_scroll_key_count(i32::MIN, 24), 24);
    assert_eq!(alt_scroll_key_count(5, 0), 1, "degenerate grid still steps");
}

#[test]
fn alt_scroll_encodes_csi_cursor_keys() {
    assert_eq!(encode_alt_scroll(1, 24, false), b"\x1b[A");
    assert_eq!(encode_alt_scroll(-1, 24, false), b"\x1b[B");
    assert_eq!(encode_alt_scroll(3, 24, false), b"\x1b[A\x1b[A\x1b[A");
    assert_eq!(encode_alt_scroll(-2, 24, false), b"\x1b[B\x1b[B");
}

#[test]
fn alt_scroll_honours_application_cursor_keys() {
    assert_eq!(encode_alt_scroll(1, 24, true), b"\x1bOA");
    assert_eq!(encode_alt_scroll(-2, 24, true), b"\x1bOB\x1bOB");
}

#[test]
fn alt_scroll_with_no_movement_sends_nothing() {
    assert!(encode_alt_scroll(0, 24, false).is_empty());
    assert!(encode_alt_scroll(0, 24, true).is_empty());
}

#[test]
fn a_small_trackpad_movement_sends_no_keys_until_a_line_is_covered() {
    // Pixel deltas go through the accumulator first: 3 px events on a 20 px
    // cell produce a key only on the event that completes the line.
    let mut acc = ScrollAccumulator::default();
    let mut sent = Vec::new();
    for _ in 0..7 {
        let lines = acc.push_pixels(-3.0, 20);
        sent.extend(encode_alt_scroll(lines, 24, false));
    }
    assert_eq!(sent, b"\x1b[B", "21 px of movement is one line, one key");
}
