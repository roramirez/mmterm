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
