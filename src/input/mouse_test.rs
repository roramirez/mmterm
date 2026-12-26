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
