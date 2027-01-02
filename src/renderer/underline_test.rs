use super::*;
use crate::terminal::grid::UnderlineStyle;

const W: u32 = 40;
const H: u32 = 40;
const BG: u32 = 0;
const RED: u32 = 0x00ff_0000;

fn area(cell_w: u32, cell_h: u32) -> UnderlineArea {
    UnderlineArea {
        x: 4,
        y: 2,
        w: cell_w,
        cell_w,
        cell_h,
        clip: [0, 0, W, H],
    }
}

fn paint(style: UnderlineStyle, a: &UnderlineArea) -> Vec<u32> {
    let mut buf = vec![BG; (W * H) as usize];
    draw_underline(&mut buf, W, style, a, RED);
    buf
}

/// `(x, y)` of every painted pixel.
fn painted(buf: &[u32]) -> Vec<(u32, u32)> {
    buf.iter()
        .enumerate()
        .filter(|(_, p)| **p != BG)
        .map(|(i, _)| (i as u32 % W, i as u32 / W))
        .collect()
}

fn rows(px: &[(u32, u32)]) -> Vec<u32> {
    let mut r: Vec<u32> = px.iter().map(|p| p.1).collect();
    r.sort_unstable();
    r.dedup();
    r
}

const ALL: [UnderlineStyle; 5] = [
    UnderlineStyle::Single,
    UnderlineStyle::Double,
    UnderlineStyle::Curly,
    UnderlineStyle::Dotted,
    UnderlineStyle::Dashed,
];

#[test]
fn none_paints_nothing() {
    let buf = paint(UnderlineStyle::None, &area(8, 16));
    assert!(painted(&buf).is_empty());
}

#[test]
fn every_style_paints_only_the_requested_color_inside_the_cell() {
    for (cw, ch) in [(8, 16), (10, 20), (17, 34), (3, 5)] {
        let a = area(cw, ch);
        for style in ALL {
            let buf = paint(style, &a);
            let px = painted(&buf);
            assert!(!px.is_empty(), "{style:?} {cw}x{ch} painted nothing");
            for &(x, y) in &px {
                assert_eq!(buf[(y * W + x) as usize], RED);
                assert!(x >= a.x && x < a.x + a.w, "{style:?} x={x} outside cell");
                assert!(
                    y >= a.y + a.cell_h / 2 && y < a.y + a.cell_h,
                    "{style:?} {cw}x{ch} y={y} outside the bottom half of the cell"
                );
            }
        }
    }
}

#[test]
fn single_is_one_full_row_two_pixels_above_the_cell_bottom() {
    let a = area(8, 16);
    let px = painted(&paint(UnderlineStyle::Single, &a));
    assert_eq!(rows(&px), vec![a.y + 14]);
    assert_eq!(px.len(), 8);
}

#[test]
fn double_is_two_full_rows_with_a_gap() {
    let a = area(8, 16);
    let px = painted(&paint(UnderlineStyle::Double, &a));
    let r = rows(&px);
    assert_eq!(r.len(), 2);
    assert!(r[1] - r[0] >= 2, "rows {r:?} must not touch");
    assert_eq!(px.len(), 16);
}

#[test]
fn curly_spans_several_rows_and_differs_from_single() {
    let a = area(8, 16);
    let single = paint(UnderlineStyle::Single, &a);
    let curly = paint(UnderlineStyle::Curly, &a);
    assert_ne!(single, curly);
    let px = painted(&curly);
    assert!(
        rows(&px).len() >= 3,
        "wave must go up and down: {:?}",
        rows(&px)
    );
    // One stroke per column: the wave is continuous across the whole cell.
    let mut cols: Vec<u32> = px.iter().map(|p| p.0).collect();
    cols.sort_unstable();
    cols.dedup();
    assert_eq!(cols.len(), 8);
}

#[test]
fn curly_wave_joins_up_between_cells() {
    // Same offset at the start of every period, and never a jump of more
    // than one amplitude step between neighbouring columns at the seam.
    for (cw, amp) in [(8, 1), (10, 2), (17, 3)] {
        assert_eq!(curly_offset(0, cw, amp), curly_offset(cw, cw, amp));
        let last = curly_offset(cw - 1, cw, amp) as i32;
        let first = curly_offset(0, cw, amp) as i32;
        assert!((last - first).abs() <= amp as i32);
        for rel in 0..cw {
            assert!(curly_offset(rel, cw, amp) <= 2 * amp);
        }
    }
    assert_eq!(
        curly_offset(5, 0, 1),
        1,
        "zero cell width must not divide by zero"
    );
}

#[test]
fn curly_grows_with_the_cell_height() {
    let small = rows(&painted(&paint(UnderlineStyle::Curly, &area(8, 16)))).len();
    let big = rows(&painted(&paint(UnderlineStyle::Curly, &area(16, 32)))).len();
    assert!(
        big > small,
        "HiDPI wave ({big} rows) must be taller than {small}"
    );
    assert_eq!(stroke(16), 1);
    assert_eq!(stroke(32), 2);
    assert_eq!(stroke(0), 1);
}

#[test]
fn dotted_has_gaps_on_a_single_row() {
    let a = area(8, 16);
    let px = painted(&paint(UnderlineStyle::Dotted, &a));
    assert_eq!(rows(&px).len(), 1);
    assert_eq!(px.len(), 4, "every other pixel of an 8 px cell");
}

#[test]
fn dashed_has_one_gap_per_cell_and_longer_runs_than_dotted() {
    let a = area(10, 16);
    let px = painted(&paint(UnderlineStyle::Dashed, &a));
    assert_eq!(rows(&px).len(), 1);
    assert_eq!(px.len(), 6);
    let xs: Vec<u32> = px.iter().map(|p| p.0).collect();
    assert_eq!(
        xs,
        (a.x..a.x + 6).collect::<Vec<_>>(),
        "one contiguous dash"
    );
}

#[test]
fn all_five_styles_are_pairwise_different() {
    let a = area(10, 20);
    let bufs: Vec<Vec<u32>> = ALL.iter().map(|s| paint(*s, &a)).collect();
    for i in 0..bufs.len() {
        for j in i + 1..bufs.len() {
            assert_ne!(bufs[i], bufs[j], "{:?} vs {:?}", ALL[i], ALL[j]);
        }
    }
}

#[test]
fn wide_cell_is_underlined_across_both_columns() {
    let mut a = area(8, 16);
    a.w = 16;
    for style in ALL {
        let px = painted(&paint(style, &a));
        assert!(
            px.iter().any(|p| p.0 >= a.x + 8),
            "{style:?} stops after one cell"
        );
    }
}

#[test]
fn nothing_is_painted_outside_the_clip_rect() {
    let mut a = area(8, 16);
    a.clip = [6, 0, 3, 16]; // clips left, right and the cell's last rows
    for style in ALL {
        for &(x, y) in &painted(&paint(style, &a)) {
            assert!((6..9).contains(&x) && y < 16, "{style:?} wrote ({x},{y})");
        }
    }
}

#[test]
fn short_buffer_and_degenerate_cells_do_not_panic() {
    for style in ALL {
        let mut tiny = vec![BG; 10];
        draw_underline(&mut tiny, W, style, &area(8, 16), RED);
        let mut buf = vec![BG; (W * H) as usize];
        draw_underline(&mut buf, W, style, &area(0, 0), RED);
        draw_underline(&mut buf, W, style, &area(1, 1), RED);
        let mut off = area(8, 16);
        off.x = W - 2; // runs past the right edge of the buffer
        draw_underline(&mut buf, W, style, &off, RED);
    }
}
