use super::super::text::{Renderer, color_u32};
use crate::theme::default_theme;
use crate::ui::tabs::TabMark;

fn make_renderer() -> Renderer {
    Renderer::new("JetBrainsMono", 16.0)
}

#[test]
fn draw_side_tabs_stacks_one_row_per_tab() {
    use crate::ui::tabs::TabBarHit;
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (800u32, 400u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs = [
        (" 1: one ".to_string(), false, TabMark::None),
        (" 2: two ".to_string(), true, TabMark::None),
        (" 3 ".to_string(), false, TabMark::None),
    ];
    r.draw_side_tabs(&mut buf, w, h, &tabs, &theme);

    let layout = r.tab_bar_layout.clone();
    assert_eq!(layout.tabs.len(), 3);
    assert!(layout.left_chevron.is_none() && layout.right_chevron.is_none());
    // Rows go down the sidebar without overlapping.
    for pair in layout.tabs.windows(2) {
        assert!(pair[0].2 <= pair[1].1);
    }
    for (i, y0, y1) in &layout.tabs {
        assert_eq!(layout.hit((y0 + y1) / 2), TabBarHit::Tab(*i));
    }
    // The active badge is painted in the row recorded for tab 1, inside the
    // sidebar.
    let badge_bg = color_u32(theme.badge);
    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    let (_, y0, y1) = layout.tabs[1];
    let row = ((y0 + y1) / 2 * w) as usize;
    assert!(buf[row..row + side_w as usize].contains(&badge_bg));
    assert!(!buf[row + side_w as usize..row + w as usize].contains(&badge_bg));
    let (_, y0, y1) = layout.tabs[0];
    let row = ((y0 + y1) / 2 * w) as usize;
    assert!(!buf[row..row + w as usize].contains(&badge_bg));
}

#[test]
fn draw_side_tabs_leaves_the_panes_and_status_bar_alone() {
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (800u32, 400u32);
    const UNTOUCHED: u32 = 0x00ab_cdef;
    let mut buf = vec![UNTOUCHED; (w * h) as usize];
    let tabs = [(
        " 1: a-rather-long-tab-name-x ".to_string(),
        true,
        TabMark::None,
    )];
    r.draw_side_tabs(&mut buf, w, h, &tabs, &theme);

    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    let status_top = h - r.scale.chrome(crate::ui::layout::STATUS_BAR_H);
    for y in 0..h {
        for x in 0..w {
            let touched = buf[(y * w + x) as usize] != UNTOUCHED;
            if x >= side_w || y >= status_top {
                assert!(!touched, "pixel ({x}, {y}) outside the sidebar was drawn");
            } else {
                assert!(touched, "pixel ({x}, {y}) inside the sidebar was not drawn");
            }
        }
    }
    // The line between the sidebar and the panes.
    assert_eq!(buf[(side_w - 1) as usize], color_u32(theme.separator));
}

#[test]
fn draw_side_tabs_scrolls_when_the_rows_do_not_fit() {
    use crate::ui::tabs::TabBarHit;
    let mut r = make_renderer();
    let theme = default_theme();
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs: Vec<crate::ui::tabs::TabTitle> = (0..30)
        .map(|i| (format!(" {}: some-tab ", i + 1), i == 15, TabMark::None))
        .collect();
    r.draw_side_tabs(&mut buf, w, h, &tabs, &theme);

    let layout = r.tab_bar_layout.clone();
    let (uy0, uy1) = layout.left_chevron.expect("rows hidden above");
    let (dy0, dy1) = layout.right_chevron.expect("rows hidden below");
    assert_eq!(layout.hit((uy0 + uy1) / 2), TabBarHit::ScrollLeft);
    assert_eq!(layout.hit((dy0 + dy1) / 2), TabBarHit::ScrollRight);
    assert!(layout.tabs.len() < 30);
    assert!(layout.tabs.iter().any(|(i, _, _)| *i == 15));
    // Every row, the chevrons included, is above the status bar.
    let status_top = h - r.scale.chrome(crate::ui::layout::STATUS_BAR_H);
    assert!(dy1 <= status_top);
    assert!(layout.tabs.iter().all(|(_, _, y1)| *y1 <= dy0));
}

#[test]
fn draw_side_tabs_with_no_tabs_clears_the_recorded_layout() {
    let mut r = make_renderer();
    let theme = default_theme();
    let mut buf = vec![0u32; 800 * 200];
    let one = [(" 1 ".to_string(), true, TabMark::None)];
    r.draw_side_tabs(&mut buf, 800, 200, &one, &theme);
    assert_eq!(r.tab_bar_layout.tabs.len(), 1);
    r.draw_side_tabs(&mut buf, 800, 200, &[], &theme);
    assert!(r.tab_bar_layout.tabs.is_empty());
}

#[test]
fn draw_side_tabs_marks_an_inactive_tab() {
    let count = |mark: TabMark, color: u32| {
        let mut r = make_renderer();
        let theme = default_theme();
        let (w, h) = (800u32, 200u32);
        let mut buf = vec![0u32; (w * h) as usize];
        let tabs = [
            (" 1: a ".to_string(), true, TabMark::None),
            (" 2: b ".to_string(), false, mark),
        ];
        r.draw_side_tabs(&mut buf, w, h, &tabs, &theme);
        // Only the second row: the marker must follow its tab down the bar.
        let (_, y0, y1) = r.tab_bar_layout.tabs[1];
        buf[(y0 * w) as usize..(y1 * w) as usize]
            .iter()
            .filter(|&&p| p == color)
            .count()
    };
    let theme = default_theme();
    let red = color_u32(theme.palette[1]);
    let yellow = color_u32(theme.palette[3]);
    assert_eq!(count(TabMark::None, red), 0);
    assert!(count(TabMark::Activity, red) > 0);
    assert!(count(TabMark::Failed, red) > 0);
    assert!(count(TabMark::Bell, yellow) > 0);
}

#[test]
fn draw_side_tabs_in_a_tiny_window_does_not_panic() {
    let mut r = make_renderer();
    let theme = default_theme();
    let tabs = [(" 1: a ".to_string(), true, TabMark::Failed)];
    for (w, h) in [(1u32, 1u32), (40, 10), (180, 22), (10, 400)] {
        let mut buf = vec![0u32; (w * h) as usize];
        r.draw_side_tabs(&mut buf, w, h, &tabs, &theme);
    }
}

// ── list styling ──────────────────────────────────────────────────────────────

use super::{SIDE_TAB_ROW_H, SideColors, fill_circle, mix};

/// Draws `tabs` in an 800x400 window and returns the buffer, its width and
/// the renderer (for the recorded layout).
fn draw(tabs: &[crate::ui::tabs::TabTitle], hovered: Option<usize>) -> (Vec<u32>, u32, Renderer) {
    let mut r = make_renderer();
    r.hovered_tab = hovered;
    let (w, h) = (800u32, 400u32);
    let mut buf = vec![0u32; (w * h) as usize];
    r.draw_side_tabs(&mut buf, w, h, tabs, &default_theme());
    (buf, w, r)
}

fn three_tabs(mark: TabMark) -> [crate::ui::tabs::TabTitle; 3] {
    [
        (" 1: one ".to_string(), false, TabMark::None),
        (" 2: two ".to_string(), true, TabMark::None),
        (" 3: three ".to_string(), false, mark),
    ]
}

#[test]
fn mix_moves_a_color_towards_another() {
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 0), 0xFF00_0000);
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 100), 0xFFFF_FFFF);
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 50), 0xFF80_8080);
    // Channels are mixed on their own, and the result is opaque.
    assert_eq!(mix(0x00FF_0000, 0x0000_00FF, 50), 0xFF80_0080);
    // Symmetric: dark towards light moves as far as light towards dark.
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 10) & 0xFF, 26);
    assert_eq!(mix(0xFFFF_FFFF, 0xFF00_0000, 10) & 0xFF, 255 - 26 + 1);
    // Out-of-range percentages are clamped.
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 250), 0xFFFF_FFFF);
}

#[test]
fn fill_circle_fills_the_middle_and_leaves_the_corners() {
    for d in [1u32, 2, 7, 14] {
        let bw = d + 4;
        let mut buf = vec![0u32; (bw * bw) as usize];
        fill_circle(&mut buf, bw, 2, 2, d, 1);
        let at = |x: u32, y: u32| buf[(y * bw + x) as usize];
        assert_eq!(at(2 + d / 2, 2 + d / 2), 1, "centre of a {d}px dot");
        // Nothing outside the bounding box.
        let painted = buf.iter().filter(|&&p| p == 1).count() as u32;
        assert!(painted <= d * d);
        for (i, &p) in buf.iter().enumerate() {
            let (x, y) = (i as u32 % bw, i as u32 / bw);
            if p == 1 {
                assert!((2..2 + d).contains(&x) && (2..2 + d).contains(&y));
            }
        }
        if d >= 7 {
            assert_eq!(at(2, 2), 0, "corner of a {d}px dot");
            assert_eq!(at(1 + d, 1 + d), 0);
        }
    }
    // Off the buffer: clipped, not a panic.
    fill_circle(&mut [0u32; 4], 2, 5, 5, 7, 1);
}

#[test]
fn side_tab_rows_are_taller_than_the_top_bar_and_scale() {
    assert!(SIDE_TAB_ROW_H > crate::ui::layout::TAB_BAR_H);
    for scale in [1.0, 2.0] {
        let mut r = make_renderer();
        r.scale = crate::dpi::Scale::new(scale);
        let mut buf = vec![0u32; 800 * 400];
        r.draw_side_tabs(
            &mut buf,
            800,
            400,
            &three_tabs(TabMark::None),
            &default_theme(),
        );
        for (_, y0, y1) in &r.tab_bar_layout.tabs {
            assert_eq!(y1 - y0, r.scale.chrome(SIDE_TAB_ROW_H));
        }
    }
}

#[test]
fn the_active_row_is_lifted_and_has_the_accent_on_its_left_edge() {
    let theme = default_theme();
    let c = SideColors::new(&theme);
    let (buf, w, r) = draw(&three_tabs(TabMark::None), None);
    let px = |x: u32, y: u32| buf[(y * w + x) as usize];
    let mid = |i: usize| {
        let (_, y0, y1) = r.tab_bar_layout.tabs[i];
        (y0 + y1) / 2
    };
    // Far right of a row there is no text: the pixel is the row's background.
    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    assert_eq!(px(0, mid(1)), c.accent);
    assert_eq!(px(side_w - 3, mid(1)), c.row_active);
    // Inactive rows have neither a box nor a bar.
    for i in [0, 2] {
        assert_eq!(px(0, mid(i)), c.bg);
        assert_eq!(px(side_w - 3, mid(i)), c.bg);
    }
    assert_ne!(c.row_active, c.bg);
}

#[test]
fn the_row_under_the_pointer_is_lifted_less_than_the_active_one() {
    let theme = default_theme();
    let c = SideColors::new(&theme);
    let (buf, w, r) = draw(&three_tabs(TabMark::None), Some(0));
    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    let right = |i: usize| {
        let (_, y0, y1) = r.tab_bar_layout.tabs[i];
        buf[((y0 + y1) / 2 * w + side_w - 3) as usize]
    };
    assert_eq!(right(0), c.row_hover);
    assert_eq!(right(1), c.row_active);
    assert_eq!(right(2), c.bg);
    assert!(c.row_hover != c.bg && c.row_hover != c.row_active);
    // The hovered row gets no accent bar.
    let (_, y0, _) = r.tab_bar_layout.tabs[0];
    assert_eq!(buf[(y0 * w) as usize], c.row_hover);
}

#[test]
fn hovering_the_active_row_keeps_it_active() {
    let c = SideColors::new(&default_theme());
    let (buf, w, r) = draw(&three_tabs(TabMark::None), Some(1));
    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    let (_, y0, y1) = r.tab_bar_layout.tabs[1];
    assert_eq!(buf[((y0 + y1) / 2 * w + side_w - 3) as usize], c.row_active);
}

#[test]
fn a_failed_tab_gets_a_red_left_edge_and_no_dot() {
    let c = SideColors::new(&default_theme());
    let (buf, w, r) = draw(&three_tabs(TabMark::Failed), None);
    let (_, y0, y1) = r.tab_bar_layout.tabs[2];
    let row = |y: u32| &buf[(y * w) as usize..((y + 1) * w) as usize];
    for y in y0..y1 {
        assert_eq!(row(y)[0], c.failed, "the bar runs the height of the row");
    }
    // Red is only on the left edge: no dot on the right.
    let accent_w = r.scale.chrome(3) as usize;
    assert!(
        (y0..y1).all(|y| !row(y)[accent_w..].contains(&c.failed)),
        "a failed tab has no dot"
    );
}

#[test]
fn activity_and_bell_are_dots_centred_on_the_right_of_the_row() {
    let c = SideColors::new(&default_theme());
    for (mark, color) in [(TabMark::Activity, c.failed), (TabMark::Bell, c.bell)] {
        let (buf, w, r) = draw(&three_tabs(mark), None);
        let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
        let (_, y0, y1) = r.tab_bar_layout.tabs[2];
        let mut hits = vec![];
        for y in y0..y1 {
            for x in 0..w {
                if buf[(y * w + x) as usize] == color {
                    hits.push((x, y));
                }
            }
        }
        assert!(!hits.is_empty());
        let (min_x, max_x) = (
            hits.iter().map(|h| h.0).min().unwrap(),
            hits.iter().map(|h| h.0).max().unwrap(),
        );
        let (min_y, max_y) = (
            hits.iter().map(|h| h.1).min().unwrap(),
            hits.iter().map(|h| h.1).max().unwrap(),
        );
        // In the right half, inside the sidebar, no left-edge bar.
        assert!(min_x > side_w / 2 && max_x < side_w - 1);
        // Vertically centred: the same gap above and below, give or take 1px.
        assert!((min_y - y0).abs_diff(y1 - 1 - max_y) <= 1);
    }
}

#[test]
fn names_line_up_whatever_the_width_of_their_number() {
    let r = make_renderer();
    let side_w = r.scale.chrome(crate::ui::layout::SIDE_TABS_W);
    let (nine, ten) = (r.side_geom(side_w, 9), r.side_geom(side_w, 10));
    assert_eq!(nine.num_cols, 1);
    assert_eq!(ten.num_cols, 2);
    // A two-digit tab count widens the number column for every row.
    assert_eq!(ten.name_x, nine.name_x + nine.cw);
    assert!(ten.name_cols < nine.name_cols);
    // The name never runs under the dot.
    assert!(nine.name_x + nine.name_cols as u32 * nine.cw <= nine.dot_x);
}
