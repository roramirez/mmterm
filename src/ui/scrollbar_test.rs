use super::*;

/// A pane 800x600 at (100, 22), 50 rows on screen.
fn bar(sb_len: usize) -> Bar {
    Bar {
        rect: [100, 22, 800, 600],
        rows: 50,
        sb_len,
    }
}

fn thumb(b: &Bar, offset: usize) -> Thumb {
    b.thumb(offset, THUMB_W, MIN_THUMB_H).expect("thumb")
}

// ── existence ───────────────────────────────────────────────────────────────

#[test]
fn no_scrollbar_without_scrollback() {
    let b = bar(0);
    assert!(!b.exists());
    assert_eq!(b.thumb(0, THUMB_W, MIN_THUMB_H), None);
}

#[test]
fn no_scrollbar_in_an_empty_rect() {
    let b = Bar {
        rect: [0, 0, 0, 0],
        rows: 50,
        sb_len: 100,
    };
    assert!(!b.exists());
    assert_eq!(b.thumb(0, THUMB_W, MIN_THUMB_H), None);
}

#[test]
fn no_hit_without_scrollback() {
    let b = bar(0);
    let t = Thumb {
        x: 898,
        y: 22,
        w: 2,
        h: 600,
    };
    assert_eq!(b.hit(&t, HIT_W, 899.0, 300.0), None);
}

// ── thumb rect ──────────────────────────────────────────────────────────────

#[test]
fn thumb_sits_on_the_right_edge() {
    let t = thumb(&bar(150), 0);
    assert_eq!(t.w, THUMB_W);
    assert_eq!(t.x + t.w, 100 + 800);
}

#[test]
fn thumb_height_is_the_visible_share_of_the_history() {
    // 50 rows of 200 lines: a quarter of the pane.
    assert_eq!(thumb(&bar(150), 0).h, 150);
}

#[test]
fn thumb_is_at_the_bottom_at_live_view() {
    let t = thumb(&bar(150), 0);
    assert_eq!(t.y + t.h, 22 + 600);
}

#[test]
fn thumb_is_at_the_top_when_scrolled_all_the_way_back() {
    assert_eq!(thumb(&bar(150), 150).y, 22);
}

#[test]
fn thumb_moves_up_as_the_pane_scrolls_back() {
    let b = bar(150);
    assert!(thumb(&b, 100).y < thumb(&b, 50).y);
    assert!(thumb(&b, 50).y < thumb(&b, 0).y);
}

#[test]
fn thumb_offset_past_the_scrollback_is_the_top() {
    let b = bar(150);
    assert_eq!(thumb(&b, 10_000), thumb(&b, 150));
}

#[test]
fn thumb_has_a_minimum_height() {
    // 50 rows of 100_050 lines would be a fraction of a pixel.
    let b = bar(100_000);
    assert_eq!(thumb(&b, 100_000).h, MIN_THUMB_H);
    assert_eq!(b.thumb(100_000, 4, 8).map(|t| (t.w, t.h)), Some((4, 8)));
}

#[test]
fn thumb_never_leaves_the_pane() {
    let b = bar(100_000);
    for offset in [0, 1, 500, 99_999, 100_000] {
        let t = thumb(&b, offset);
        assert!(t.y >= 22, "offset {offset}");
        assert!(t.y + t.h <= 22 + 600, "offset {offset}");
    }
}

#[test]
fn thumb_is_no_wider_than_a_narrow_pane() {
    let b = Bar {
        rect: [10, 10, 1, 100],
        rows: 5,
        sb_len: 5,
    };
    let t = thumb(&b, 0);
    assert_eq!((t.x, t.w), (10, 1));
}

// ── hit-testing ─────────────────────────────────────────────────────────────

#[test]
fn hit_on_the_drawn_thumb_is_the_thumb() {
    let b = bar(150);
    let t = thumb(&b, 75);
    let (x, y) = (t.x as f64, t.y as f64);
    assert_eq!(b.hit(&t, HIT_W, x, y), Some(Hit::Thumb));
    assert_eq!(
        b.hit(&t, HIT_W, x + 1.0, y + t.h as f64 - 1.0),
        Some(Hit::Thumb)
    );
}

#[test]
fn hit_area_is_wider_than_the_thumb() {
    let b = bar(150);
    let t = thumb(&b, 75);
    let y = t.y as f64 + 1.0;
    let left = (900 - HIT_W) as f64;
    assert_eq!(b.hit(&t, HIT_W, left, y), Some(Hit::Thumb));
    assert_eq!(b.hit(&t, HIT_W, left - 1.0, y), None);
}

#[test]
fn hit_stops_at_the_pane_edges() {
    let b = bar(150);
    let t = thumb(&b, 75);
    assert_eq!(b.hit(&t, HIT_W, 900.0, 300.0), None);
    assert_eq!(b.hit(&t, HIT_W, 899.0, 21.0), None);
    assert_eq!(b.hit(&t, HIT_W, 899.0, 622.0), None);
    assert!(b.hit(&t, HIT_W, 899.0, 22.0).is_some());
    assert!(b.hit(&t, HIT_W, 899.0, 621.0).is_some());
}

#[test]
fn hit_above_and_below_the_thumb_is_the_track() {
    let b = bar(150);
    let t = thumb(&b, 75);
    assert_eq!(b.hit(&t, HIT_W, 899.0, t.y as f64 - 1.0), Some(Hit::Above));
    assert_eq!(
        b.hit(&t, HIT_W, 899.0, (t.y + t.h) as f64),
        Some(Hit::Below)
    );
}

#[test]
fn no_track_below_the_thumb_at_live_view_nor_above_it_at_the_top() {
    let b = bar(150);
    let live = thumb(&b, 0);
    assert_eq!(b.hit(&live, HIT_W, 899.0, 621.0), Some(Hit::Thumb));
    let top = thumb(&b, 150);
    assert_eq!(b.hit(&top, HIT_W, 899.0, 22.0), Some(Hit::Thumb));
}

#[test]
fn hit_strip_wider_than_the_pane_is_the_whole_pane() {
    let b = Bar {
        rect: [10, 10, 4, 100],
        rows: 5,
        sb_len: 5,
    };
    let t = thumb(&b, 0);
    assert!(b.hit(&t, HIT_W, 10.0, 50.0).is_some());
    assert_eq!(b.hit(&t, HIT_W, 9.0, 50.0), None);
}

// ── separator overlap ───────────────────────────────────────────────────────

#[test]
fn thumb_takes_the_press_even_in_a_separator_grab_zone() {
    assert!(takes_press(Hit::Thumb, true));
    assert!(takes_press(Hit::Thumb, false));
}

#[test]
fn track_leaves_the_press_to_the_separator() {
    assert!(!takes_press(Hit::Above, true));
    assert!(!takes_press(Hit::Below, true));
    assert!(takes_press(Hit::Above, false));
    assert!(takes_press(Hit::Below, false));
}

// ── drag: pixels → scroll offset ────────────────────────────────────────────

#[test]
fn drag_without_movement_keeps_the_offset() {
    let b = bar(150);
    for offset in [0, 1, 75, 149, 150] {
        assert_eq!(b.drag_offset(offset, 0.0), offset);
    }
}

#[test]
fn drag_is_proportional_to_the_history() {
    // 200 lines over 600 px: 3 px per line.
    let b = bar(150);
    assert_eq!(b.drag_offset(0, -3.0), 1);
    assert_eq!(b.drag_offset(0, -300.0), 100);
    assert_eq!(b.drag_offset(100, 150.0), 50);
}

#[test]
fn drag_up_scrolls_back_and_down_scrolls_forward() {
    let b = bar(150);
    assert!(b.drag_offset(75, -30.0) > 75);
    assert!(b.drag_offset(75, 30.0) < 75);
}

#[test]
fn drag_rounds_to_the_nearest_line() {
    let b = bar(150);
    assert_eq!(b.drag_offset(10, -1.0), 10);
    assert_eq!(b.drag_offset(10, -2.0), 11);
    assert_eq!(b.drag_offset(10, 2.0), 9);
}

#[test]
fn drag_clamps_to_the_scrollback() {
    let b = bar(150);
    assert_eq!(b.drag_offset(140, -10_000.0), 150);
    assert_eq!(b.drag_offset(10, 10_000.0), 0);
    assert_eq!(b.drag_offset(0, 5.0), 0);
    assert_eq!(b.drag_offset(150, -5.0), 150);
}

#[test]
fn drag_from_a_stale_offset_is_clamped() {
    // The scrollback shrank (cleared) while the button was down.
    let b = bar(20);
    assert_eq!(b.drag_offset(150, 0.0), 20);
}

#[test]
fn drag_moves_the_thumb_with_the_pointer() {
    // Dragging 120 px up moves the drawn thumb 120 px up.
    let b = bar(150);
    let before = thumb(&b, 20).y;
    let after = thumb(&b, b.drag_offset(20, -120.0)).y;
    assert_eq!(before - after, 120);
}

#[test]
fn drag_in_a_pane_without_height_does_nothing() {
    let b = Bar {
        rect: [0, 0, 10, 0],
        rows: 5,
        sb_len: 30,
    };
    assert_eq!(b.drag_offset(7, -50.0), 7);
    assert_eq!(b.drag_offset(99, -50.0), 30);
}

// ── track press: one page ───────────────────────────────────────────────────

#[test]
fn press_above_the_thumb_scrolls_one_page_back() {
    assert_eq!(bar(150).page_offset(Hit::Above, 20), 70);
}

#[test]
fn press_below_the_thumb_scrolls_one_page_forward() {
    assert_eq!(bar(150).page_offset(Hit::Below, 70), 20);
}

#[test]
fn page_is_clamped_at_both_ends() {
    let b = bar(150);
    assert_eq!(b.page_offset(Hit::Above, 120), 150);
    assert_eq!(b.page_offset(Hit::Below, 30), 0);
    assert_eq!(b.page_offset(Hit::Below, 0), 0);
}

#[test]
fn press_on_the_thumb_does_not_page() {
    let b = bar(150);
    assert_eq!(b.page_offset(Hit::Thumb, 42), 42);
}
