use super::*;
use crate::app_state::AppState;
use crate::config::Config;
use crate::input::InputMode;
use crate::theme::default_theme;
use crate::ui::layout::{STATUS_BAR_H, TAB_BAR_H};
use crate::ui::tabs::TabMark;

fn make_state() -> AppState {
    AppState::new(Config::default(), default_theme())
}

// Helper that collects a snapshot of rect/is_active/etc. for testing.
struct ViewSnapshot {
    rect: [u32; 4],
    is_active: bool,
    search_matches_len: usize,
    search_current: Option<usize>,
    hovered_url: Option<String>,
}

fn collect_snapshots(state: &AppState, w: u32, h: u32) -> Vec<ViewSnapshot> {
    let guards = acquire_grid_guards(state);
    let views = collect_pane_views(state, &guards, w, h, TAB_BAR_H, STATUS_BAR_H);
    views
        .iter()
        .map(|v| ViewSnapshot {
            rect: v.rect,
            is_active: v.is_active,
            search_matches_len: v.search_matches.len(),
            search_current: v.search_current,
            hovered_url: v.hovered_url.map(|s| s.to_string()),
        })
        .collect()
}

// ── collect_pane_views ────────────────────────────────────────────────────────

#[test]
fn collect_pane_views_empty_tab_returns_empty() {
    let mut state = make_state();
    state.add_empty_tab();
    let snaps = collect_snapshots(&state, 800, 600);
    assert!(snaps.is_empty());
}

#[test]
fn collect_pane_views_single_pane_rect_spans_usable_area() {
    let mut state = make_state();
    state.add_test_pane();
    let snaps = collect_snapshots(&state, 800, 600);
    assert_eq!(snaps.len(), 1);
    let rect = snaps[0].rect;
    assert_eq!(rect[0], 0);
    assert_eq!(rect[1], TAB_BAR_H);
    assert_eq!(rect[2], 800);
    assert_eq!(rect[3], 578u32.saturating_sub(TAB_BAR_H + STATUS_BAR_H));
}

#[test]
fn collect_pane_views_single_pane_is_active() {
    let mut state = make_state();
    state.add_test_pane();
    let snaps = collect_snapshots(&state, 800, 600);
    assert!(snaps[0].is_active);
}

#[test]
fn collect_pane_views_zoomed_fills_window() {
    let mut state = make_state();
    state.add_test_pane();
    state.tabs[state.active_tab].zoomed = true;
    let (w, h) = (800u32, 600u32);
    let snaps = collect_snapshots(&state, w, h);
    assert_eq!(snaps.len(), 1);
    let rect = snaps[0].rect;
    assert_eq!(rect[0], 0);
    assert_eq!(rect[1], TAB_BAR_H);
    assert_eq!(rect[2], w);
    assert_eq!(rect[3], h.saturating_sub(TAB_BAR_H + STATUS_BAR_H));
    assert!(snaps[0].is_active);
}

#[test]
fn collect_pane_views_zoomed_no_active_pane_returns_empty() {
    let mut state = make_state();
    state.add_empty_tab();
    state.tabs[state.active_tab].zoomed = true;
    let snaps = collect_snapshots(&state, 800, 600);
    assert!(snaps.is_empty());
}

#[test]
fn collect_pane_views_no_search_returns_empty_matches() {
    let mut state = make_state();
    state.add_test_pane();
    let snaps = collect_snapshots(&state, 800, 600);
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].search_matches_len, 0);
    assert!(snaps[0].search_current.is_none());
}

#[test]
fn collect_pane_views_search_matches_assigned_to_active_pane() {
    let mut state = make_state();
    state.add_test_pane();
    state.search_matches = vec![(0, 0, 3), (1, 2, 5)];
    state.search_current = 1;
    let snaps = collect_snapshots(&state, 800, 600);
    assert_eq!(snaps.len(), 1);
    assert_eq!(snaps[0].search_matches_len, 2);
    assert_eq!(snaps[0].search_current, Some(1));
}

#[test]
fn collect_pane_views_hovered_url_propagated() {
    let mut state = make_state();
    state.add_test_pane();
    state.hovered_url = Some("https://example.com".into());
    let snaps = collect_snapshots(&state, 800, 600);
    assert_eq!(snaps[0].hovered_url.as_deref(), Some("https://example.com"));
}

// ── build_tab_titles ──────────────────────────────────────────────────────────

#[test]
fn build_tab_titles_single_tab_is_active() {
    let mut state = make_state();
    state.add_empty_tab();
    let titles = build_tab_titles(&state);
    assert_eq!(titles.len(), 1);
    let (label, is_active, has_activity) = &titles[0];
    assert!(is_active);
    assert_eq!(*has_activity, TabMark::None);
    assert!(label.contains('1'));
}

#[test]
fn build_tab_titles_multiple_only_one_active() {
    let mut state = make_state();
    state.add_empty_tab();
    state.add_empty_tab();
    state.add_empty_tab();
    state.active_tab = 1;
    let titles = build_tab_titles(&state);
    assert_eq!(titles.len(), 3);
    let active_count = titles.iter().filter(|(_, a, _)| *a).count();
    assert_eq!(active_count, 1);
    assert!(titles[1].1);
}

#[test]
fn build_tab_titles_tab_with_name_uses_name() {
    let mut state = make_state();
    state.add_empty_tab();
    state.tabs[state.active_tab].name = Some("myshell".into());
    let titles = build_tab_titles(&state);
    assert!(titles[0].0.contains("myshell"));
}

#[test]
fn build_tab_titles_activity_flag_reflected() {
    let mut state = make_state();
    state.add_empty_tab();
    state.add_empty_tab();
    state.active_tab = 0;
    state.tabs[1].has_activity = true;
    let titles = build_tab_titles(&state);
    assert_eq!(titles[0].2, TabMark::None);
    assert_eq!(titles[1].2, TabMark::Activity);
}

#[test]
fn build_tab_titles_rename_mode_shows_cursor() {
    let mut state = make_state();
    state.add_empty_tab();
    state.tab_mut().mode = InputMode::RenameTab {
        buf: "newname".into(),
    };
    let titles = build_tab_titles(&state);
    assert!(
        titles[0].0.contains('|'),
        "rename buf should show cursor pipe"
    );
}

#[test]
fn build_tab_titles_rename_mode_inactive_tab_not_affected() {
    let mut state = make_state();
    state.add_empty_tab();
    state.add_empty_tab();
    state.active_tab = 0;
    state.tab_mut().mode = InputMode::RenameTab {
        buf: "newname".into(),
    };
    let titles = build_tab_titles(&state);
    assert!(!titles[1].0.contains('|'));
}

#[test]
fn build_tab_titles_marks_bell_and_failed_command_on_inactive_tabs() {
    let mut state = make_state();
    for _ in 0..4 {
        state.add_empty_tab();
    }
    state.active_tab = 0;
    state.tabs[0].has_bell = true; // active: never marked
    state.tabs[1].has_bell = true;
    state.tabs[2].has_failed = true;
    state.tabs[3].has_failed = true;
    state.tabs[3].has_bell = true;
    let titles = build_tab_titles(&state);
    assert_eq!(titles[0].2, TabMark::None);
    assert_eq!(titles[1].2, TabMark::Bell);
    assert_eq!(titles[2].2, TabMark::Failed);
    assert_eq!(titles[3].2, TabMark::Bell);
}

#[test]
fn collect_pane_views_zoomed_stays_right_of_the_tab_sidebar() {
    let mut state = make_state();
    state.add_test_pane();
    let (w, h) = (800u32, 600u32);
    let tab = &mut state.tabs[state.active_tab];
    tab.zoomed = true;
    tab.layout.left = 180;
    let guards = acquire_grid_guards(&state);
    // Sidebar tabs: nothing is taken from the top of the window.
    let views = collect_pane_views(&state, &guards, w, h, 0, STATUS_BAR_H);
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].rect, [180, 0, w - 180, h - STATUS_BAR_H]);
}

// ── any_text_blink ────────────────────────────────────────────────────────────

fn blink_test_grid(blinking: bool) -> Grid {
    use crate::terminal::grid::{Color, GridColors};
    let mut g = Grid::with_colors(
        10,
        3,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::CURSOR,
            selection: Color::SELECTION,
            palette: [Color::BLACK; 16],
        },
        100,
    );
    g.blink = blinking;
    g.write_char('X');
    g.blink = false;
    g
}

fn blink_test_view<'a>(
    grid: &'a Grid,
    metrics: &'a crate::renderer::FontMetrics,
    scroll_offset: usize,
) -> PaneView<'a> {
    PaneView {
        grid,
        rect: [0, 0, 100, 100],
        scroll_offset,
        is_active: false,
        show_cursor: false,
        blink_visible: true,
        text_blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: grid.cursor_shape,
        metrics,
    }
}

fn blink_test_metrics() -> crate::renderer::FontMetrics {
    crate::renderer::Renderer::new("JetBrainsMono", 16.0).make_metrics(crate::dpi::Physical(16.0))
}

#[test]
fn any_text_blink_false_without_panes_or_blinking_cells() {
    let m = blink_test_metrics();
    assert!(!any_text_blink(&[]));
    let plain = blink_test_grid(false);
    assert!(!any_text_blink(&[
        blink_test_view(&plain, &m, 0),
        blink_test_view(&plain, &m, 0)
    ]));
}

#[test]
fn any_text_blink_true_when_any_visible_pane_blinks() {
    let m = blink_test_metrics();
    let plain = blink_test_grid(false);
    let blinking = blink_test_grid(true);
    // The blinking pane need not be the first nor the active one.
    assert!(any_text_blink(&[
        blink_test_view(&plain, &m, 0),
        blink_test_view(&blinking, &m, 0)
    ]));
}

#[test]
fn any_text_blink_follows_each_pane_scroll_offset() {
    let m = blink_test_metrics();
    let mut g = blink_test_grid(true);
    g.scroll_up(3); // the blinking row is now the oldest scrollback line
    assert!(!any_text_blink(&[blink_test_view(&g, &m, 0)]));
    assert!(any_text_blink(&[blink_test_view(&g, &m, 3)]));
}
