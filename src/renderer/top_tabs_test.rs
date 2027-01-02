use super::super::tab_style::{MARK_DOT, TabColors, fill_circle};
use super::super::text::Renderer;
use super::TAB_LINE;
use crate::theme::default_theme;
use crate::ui::layout::TAB_BAR_H;
use crate::ui::tabs::{TabBarHit, TabMark, TabTitle};

fn make_renderer() -> Renderer {
    Renderer::new("JetBrainsMono", 16.0)
}

/// Draws `tabs` in an 800 px wide bar at `scale` and returns the buffer, its
/// width and the renderer (for the recorded layout).
fn draw(tabs: &[TabTitle], hovered: Option<usize>, scale: f64) -> (Vec<u32>, u32, Renderer) {
    let mut r = make_renderer();
    r.scale = crate::dpi::Scale::new(scale);
    r.hovered_tab = hovered;
    let (w, h) = (800u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    r.draw_tab_bar(&mut buf, w, tabs, &default_theme());
    (buf, w, r)
}

fn three_tabs(mark: TabMark) -> [TabTitle; 3] {
    [
        (" 1: one ".to_string(), false, TabMark::None),
        (" 2: two ".to_string(), true, TabMark::None),
        (" 3: three ".to_string(), false, mark),
    ]
}

/// Gaps (left, right, top, bottom) between the active tab's edges and the
/// ink of its label.
fn active_label_gaps(scale: f64) -> (u32, u32, u32, u32) {
    let tabs = [(" mmterm ".to_string(), true, TabMark::None)];
    let (buf, w, r) = draw(&tabs, None, scale);
    let c = TabColors::new(&default_theme());
    let (_, tab_x0, tab_x1) = r.tab_bar_layout.tabs[0];
    // The tab's body: above the accent line.
    let body_h = r.scale.chrome(TAB_BAR_H) - r.scale.chrome(TAB_LINE);

    let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
    for y in 0..body_h {
        for x in tab_x0..tab_x1 {
            if buf[(y * w + x) as usize] != c.active {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    (
        x0 - tab_x0,
        tab_x1 - 1 - x1,
        y0,
        r.scale.chrome(TAB_BAR_H) - 1 - y1,
    )
}

#[test]
fn tab_label_stays_inside_the_tab_with_even_side_padding() {
    for scale in [1.0, 2.0] {
        let (left, right, _, _) = active_label_gaps(scale);
        assert!(
            right > 0,
            "label must not reach the tab's right edge (scale {scale})"
        );
        assert!(
            left.abs_diff(right) <= 4,
            "side padding uneven at scale {scale}: left {left}, right {right}"
        );
    }
}

#[test]
fn tab_label_is_vertically_centred_in_the_bar() {
    for scale in [1.0, 2.0] {
        let (_, _, top, bottom) = active_label_gaps(scale);
        // "mmterm" has an ascender (t) but no descender, so its ink sits a
        // little above the cap-height centre; allow that plus rounding.
        assert!(
            top.abs_diff(bottom) <= (4.0 * scale) as u32,
            "label off-centre at scale {scale}: top gap {top}, bottom gap {bottom}"
        );
    }
}

/// Width in pixels of the only tab of a bar, labelled `label`.
fn tab_width(label: &str) -> u32 {
    let (_, _, r) = draw(&[(label.to_string(), true, TabMark::None)], None, 1.0);
    let (_, x0, x1) = r.tab_bar_layout.tabs[0];
    x1 - x0
}

#[test]
fn tab_reserves_two_cells_for_wide_characters() {
    // Two CJK characters take the room of four narrow ones.
    assert_eq!(tab_width(" 日本 "), tab_width(" abcd "));
    assert!(tab_width(" 日本 ") > tab_width(" ab "));
}

#[test]
fn draw_tab_bar_records_where_each_tab_was_drawn() {
    let tabs = [
        (" 1: one ".to_string(), false, TabMark::None),
        (" 2: two ".to_string(), true, TabMark::None),
        (" 3 ".to_string(), false, TabMark::None),
    ];
    let (buf, w, r) = draw(&tabs, None, 1.0);
    let c = TabColors::new(&default_theme());

    let layout = r.tab_bar_layout.clone();
    assert_eq!(layout.tabs.len(), 3);
    assert!(layout.left_chevron.is_none() && layout.right_chevron.is_none());
    for pair in layout.tabs.windows(2) {
        assert!(pair[0].2 <= pair[1].1, "tabs must not overlap");
    }
    for (i, x0, x1) in &layout.tabs {
        assert!(x0 < x1);
        assert_eq!(layout.hit((x0 + x1) / 2), TabBarHit::Tab(*i));
    }
    // The lifted background is painted exactly over the span recorded for
    // the active tab.
    let row = &buf[w as usize..(2 * w) as usize];
    let first = row.iter().position(|&p| p == c.active).unwrap() as u32;
    let last = row.iter().rposition(|&p| p == c.active).unwrap() as u32;
    let (_, x0, x1) = layout.tabs[1];
    assert_eq!((first, last + 1), (x0, x1));
    // Right of the last tab there is nothing.
    assert_eq!(layout.hit(w - 10), TabBarHit::Empty);
}

#[test]
fn draw_tab_bar_records_chevrons_when_tabs_overflow() {
    let mut r = make_renderer();
    let (w, h) = (300u32, 200u32);
    let mut buf = vec![0u32; (w * h) as usize];
    let tabs: Vec<TabTitle> = (0..12)
        .map(|i| (format!(" {}: some-tab ", i + 1), i == 6, TabMark::None))
        .collect();
    r.draw_tab_bar(&mut buf, w, &tabs, &default_theme());

    let layout = r.tab_bar_layout.clone();
    let (lx0, lx1) = layout.left_chevron.expect("left chevron");
    let (rx0, rx1) = layout.right_chevron.expect("right chevron");
    assert_eq!(layout.hit((lx0 + lx1) / 2), TabBarHit::ScrollLeft);
    assert_eq!(layout.hit((rx0 + rx1) / 2), TabBarHit::ScrollRight);
    // Only the visible tabs are clickable, and the active one is among them.
    assert!(layout.tabs.len() < 12);
    assert!(layout.tabs.iter().any(|(i, _, _)| *i == 6));
    // Nothing is drawn over the right chevron.
    assert!(layout.tabs.iter().all(|(_, _, x1)| *x1 <= rx0));
}

#[test]
fn draw_tab_bar_with_no_tabs_clears_the_recorded_layout() {
    let mut r = make_renderer();
    let theme = default_theme();
    let mut buf = vec![0u32; 800 * 200];
    let one = [(" 1 ".to_string(), true, TabMark::None)];
    r.draw_tab_bar(&mut buf, 800, &one, &theme);
    assert_eq!(r.tab_bar_layout.tabs.len(), 1);
    r.draw_tab_bar(&mut buf, 800, &[], &theme);
    assert!(r.tab_bar_layout.tabs.is_empty());
}

#[test]
fn draw_tab_bar_draws_the_bar_and_nothing_below_it() {
    const UNTOUCHED: u32 = 0x00ab_cdef;
    let mut r = make_renderer();
    let (w, h) = (800u32, 100u32);
    let mut buf = vec![UNTOUCHED; (w * h) as usize];
    r.draw_tab_bar(&mut buf, w, &three_tabs(TabMark::Bell), &default_theme());
    let bar_h = r.scale.chrome(TAB_BAR_H);
    for (i, &p) in buf.iter().enumerate() {
        assert_eq!(p != UNTOUCHED, (i as u32 / w) < bar_h, "pixel {i}");
    }
}

#[test]
fn draw_tab_bar_in_a_tiny_window_does_not_panic() {
    let mut r = make_renderer();
    let tabs = three_tabs(TabMark::Failed);
    for (w, h) in [(1u32, 1u32), (10, 4), (40, 22), (300, 1)] {
        let mut buf = vec![0u32; (w * h) as usize];
        r.draw_tab_bar(&mut buf, w, &tabs, &default_theme());
    }
}

/// Colors of a tab's body (one pixel in from its top-left corner) and of the
/// bar's bottom row under it.
fn body_and_bottom(buf: &[u32], w: u32, r: &Renderer, i: usize) -> (u32, u32) {
    let (_, x0, _) = r.tab_bar_layout.tabs[i];
    let bottom = r.scale.chrome(TAB_BAR_H) - 1;
    (
        buf[(w + x0 + 1) as usize],
        buf[(bottom * w + x0 + 1) as usize],
    )
}

#[test]
fn the_active_tab_is_lifted_and_underlined_with_the_accent() {
    let c = TabColors::new(&default_theme());
    for scale in [1.0, 2.0] {
        let (buf, w, r) = draw(&three_tabs(TabMark::None), None, scale);
        assert_eq!(body_and_bottom(&buf, w, &r, 1), (c.active, c.accent));
        // Inactive tabs are text on the bar: no box, and the bar's own line
        // under them.
        for i in [0, 2] {
            assert_eq!(body_and_bottom(&buf, w, &r, i), (c.bg, c.separator));
        }
        // The accent line is as wide as the tab and `TAB_LINE` thick.
        let (_, x0, x1) = r.tab_bar_layout.tabs[1];
        let bar_h = r.scale.chrome(TAB_BAR_H);
        let line = r.scale.chrome(TAB_LINE);
        let row = |y: u32| &buf[(y * w + x0) as usize..(y * w + x1) as usize];
        for y in bar_h - line..bar_h {
            assert!(row(y).iter().all(|&p| p == c.accent));
        }
        assert!(row(bar_h - line - 1).iter().all(|&p| p != c.accent));
    }
}

#[test]
fn the_tab_under_the_pointer_is_lifted_less_than_the_active_one() {
    let c = TabColors::new(&default_theme());
    let (buf, w, r) = draw(&three_tabs(TabMark::None), Some(0), 1.0);
    // Lifted, but the bar's line still runs under it.
    assert_eq!(body_and_bottom(&buf, w, &r, 0), (c.hover, c.separator));
    assert_eq!(body_and_bottom(&buf, w, &r, 1), (c.active, c.accent));
    assert_eq!(body_and_bottom(&buf, w, &r, 2), (c.bg, c.separator));
}

#[test]
fn hovering_the_active_tab_keeps_it_active() {
    let c = TabColors::new(&default_theme());
    let (buf, w, r) = draw(&three_tabs(TabMark::None), Some(1), 1.0);
    assert_eq!(body_and_bottom(&buf, w, &r, 1), (c.active, c.accent));
}

#[test]
fn the_number_of_the_active_tab_is_drawn_in_the_accent() {
    let c = TabColors::new(&default_theme());
    let (buf, w, r) = draw(&three_tabs(TabMark::None), None, 2.0);
    let body_h = r.scale.chrome(TAB_BAR_H) - r.scale.chrome(TAB_LINE);
    // Accent pixels above the accent line, per tab: only the active tab's
    // number has them.
    let accent_ink = |i: usize| {
        let (_, x0, x1) = r.tab_bar_layout.tabs[i];
        (0..body_h)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| buf[(y * w + x) as usize] == c.accent)
            .count()
    };
    assert!(accent_ink(1) > 0);
    assert_eq!(accent_ink(0), 0);
    assert_eq!(accent_ink(2), 0);
}

/// Pixels a dot of the marker's size has at `scale`.
fn dot_pixels(scale: f64) -> usize {
    let d = crate::dpi::Scale::new(scale).chrome(MARK_DOT);
    let mut buf = vec![0u32; (d * d) as usize];
    fill_circle(&mut buf, d, 0, 0, d, 1);
    buf.iter().filter(|&&p| p == 1).count()
}

/// Pixels of `color` in the third tab of a bar, drawn with `mark`.
fn mark_pixels(mark: TabMark, color: u32, scale: f64) -> Vec<(u32, u32)> {
    let (buf, w, r) = draw(&three_tabs(mark), None, scale);
    let (_, x0, x1) = r.tab_bar_layout.tabs[2];
    (0..r.scale.chrome(TAB_BAR_H))
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| buf[(y * w + x) as usize] == color)
        .collect()
}

#[test]
fn tab_marks_are_drawn_in_their_own_colour_and_shape() {
    let c = TabColors::new(&default_theme());
    let (red, yellow) = (c.failed, c.bell);
    for scale in [1.0, 2.0] {
        assert!(mark_pixels(TabMark::None, red, scale).is_empty());
        assert!(mark_pixels(TabMark::None, yellow, scale).is_empty());

        // Activity: a red dot. Bell: the same dot in yellow.
        let dot = dot_pixels(scale);
        assert_eq!(mark_pixels(TabMark::Activity, red, scale).len(), dot);
        assert!(mark_pixels(TabMark::Activity, yellow, scale).is_empty());
        assert_eq!(mark_pixels(TabMark::Bell, yellow, scale).len(), dot);
        assert!(mark_pixels(TabMark::Bell, red, scale).is_empty());

        // Failed command: a red line under the tab, as wide as the tab.
        let line = crate::dpi::Scale::new(scale).chrome(TAB_LINE);
        let failed = mark_pixels(TabMark::Failed, red, scale);
        let (_, _, r) = draw(&three_tabs(TabMark::Failed), None, scale);
        let (_, x0, x1) = r.tab_bar_layout.tabs[2];
        assert_eq!(failed.len() as u32, (x1 - x0) * line);
        let bar_h = r.scale.chrome(TAB_BAR_H);
        assert!(failed.iter().all(|&(_, y)| y >= bar_h - line));
        assert!(mark_pixels(TabMark::Failed, yellow, scale).is_empty());
    }
}

#[test]
fn the_dot_is_centred_on_the_bar_at_the_right_end_of_its_tab() {
    let c = TabColors::new(&default_theme());
    for scale in [1.0, 2.0] {
        for (mark, color) in [(TabMark::Activity, c.failed), (TabMark::Bell, c.bell)] {
            let hits = mark_pixels(mark, color, scale);
            let (_, _, r) = draw(&three_tabs(mark), None, scale);
            let (_, x0, x1) = r.tab_bar_layout.tabs[2];
            let bar_h = r.scale.chrome(TAB_BAR_H);
            let min_x = hits.iter().map(|h| h.0).min().unwrap();
            let max_x = hits.iter().map(|h| h.0).max().unwrap();
            let min_y = hits.iter().map(|h| h.1).min().unwrap();
            let max_y = hits.iter().map(|h| h.1).max().unwrap();
            // In the right half of the tab, clear of its edge.
            assert!(min_x > (x0 + x1) / 2 && max_x < x1 - 1);
            // The same gap above and below, give or take 1px.
            assert!(min_y.abs_diff(bar_h - 1 - max_y) <= 1);
        }
    }
}

#[test]
fn a_marker_does_not_change_the_width_of_its_tab() {
    let width = |mark: TabMark| {
        let (_, _, r) = draw(&three_tabs(mark), None, 1.0);
        let (_, x0, x1) = r.tab_bar_layout.tabs[2];
        x1 - x0
    };
    let plain = width(TabMark::None);
    for mark in [TabMark::Activity, TabMark::Bell, TabMark::Failed] {
        assert_eq!(width(mark), plain);
    }
}
