use super::visible_labels;
use crate::dpi::Physical;
use crate::input::InputMode;
use crate::input::hints::{Hint, HintKind};
use crate::renderer::draw_fns::color_u32;
use crate::renderer::{PaneView, Renderer};
use crate::terminal::Grid;
use crate::terminal::grid::{Color, CursorShape, GridColors, ShellState};
use crate::theme::default_theme;
use crate::ui::tabs::TabMark;

fn hint(row: usize, col: usize, label: &str) -> Hint {
    Hint {
        row,
        col,
        text: "/tmp/x".to_string(),
        kind: HintKind::Path,
        label: label.to_string(),
    }
}

#[test]
fn every_label_is_shown_before_anything_is_typed() {
    let hints = [hint(0, 2, "a"), hint(3, 0, "ma")];
    assert_eq!(
        visible_labels(&hints, ""),
        [(0, 2, "", "a"), (3, 0, "", "ma")]
    );
}

#[test]
fn typing_a_prefix_hides_the_other_labels_and_splits_the_rest() {
    let hints = [hint(0, 2, "a"), hint(3, 0, "ma"), hint(4, 1, "ms")];
    assert_eq!(
        visible_labels(&hints, "m"),
        [(3, 0, "m", "a"), (4, 1, "m", "s")]
    );
    // Case of the typed letter does not matter.
    assert_eq!(visible_labels(&hints, "M").len(), 2);
    assert!(visible_labels(&hints, "z").is_empty());
}

fn grid(cols: usize, rows: usize) -> Grid {
    Grid::with_colors(
        cols,
        rows,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::CURSOR,
            selection: Color::SELECTION,
            palette: [Color::BLACK; 16],
        },
        100,
    )
}

/// Draw one 800×600 frame with a single pane in `mode`; `is_active` says
/// whether that pane has the focus.
fn frame(mode: &InputMode, is_active: bool) -> Vec<u32> {
    let mut r = Renderer::new("JetBrainsMono", 16.0);
    let m = r.make_metrics(Physical(16.0));
    let (cols, rows) = m.grid_size_for(800, 556);
    let grid = grid(cols, rows);
    let pane = PaneView {
        grid: &grid,
        rect: [0, 22, 800, 556],
        scroll_offset: 0,
        is_active,
        show_cursor: false,
        blink_visible: true,
        search_matches: &[],
        search_current: None,
        hovered_url: None,
        cursor_shape: CursorShape::Block,
        metrics: &m,
    };
    let mut buf = vec![0u32; 800 * 600];
    let theme = default_theme();
    r.draw(
        &mut buf,
        800,
        600,
        &[pane],
        &[],
        mode,
        false,
        &[("shell".to_string(), true, TabMark::None)],
        0,
        0,
        false,
        None,
        None,
        0.55,
        None,
        false,
        false,
        ShellState::Unknown,
        None,
        &theme,
        None,
        None,
        1.0,
    );
    buf
}

/// Pixels of the pane area (between the tab bar and the status bar) painted `color`.
fn count_in_pane(buf: &[u32], color: u32) -> usize {
    buf[22 * 800..578 * 800]
        .iter()
        .filter(|&&p| p == color)
        .count()
}

fn hints_mode(hints: Vec<Hint>, typed: &str) -> InputMode {
    InputMode::Hints {
        hints,
        typed: typed.to_string(),
        return_normal: false,
    }
}

#[test]
fn labels_are_painted_on_the_active_pane() {
    let pending = color_u32(default_theme().palette[3]);
    assert_eq!(count_in_pane(&frame(&InputMode::Insert, true), pending), 0);
    let one = count_in_pane(
        &frame(&hints_mode(vec![hint(1, 1, "a")], ""), true),
        pending,
    );
    assert!(one > 0);
    let two = count_in_pane(
        &frame(
            &hints_mode(vec![hint(1, 1, "a"), hint(2, 5, "s")], ""),
            true,
        ),
        pending,
    );
    assert!(two > one);
}

#[test]
fn labels_are_not_painted_on_a_pane_without_focus() {
    let pending = color_u32(default_theme().palette[3]);
    let buf = frame(&hints_mode(vec![hint(1, 1, "a")], ""), false);
    assert_eq!(count_in_pane(&buf, pending), 0);
}

#[test]
fn typed_letters_change_color_and_other_labels_disappear() {
    let theme = default_theme();
    let pending = color_u32(theme.palette[3]);
    let done = color_u32(theme.palette[8]);
    let hints = vec![hint(1, 1, "a"), hint(2, 1, "ma"), hint(3, 1, "ms")];
    let before = frame(&hints_mode(hints.clone(), ""), true);
    let after = frame(&hints_mode(hints, "m"), true);
    assert_eq!(count_in_pane(&before, done), 0);
    assert!(count_in_pane(&after, done) > 0);
    // 5 pending letters before; 2 after ("a" is gone, both "m" are typed).
    assert!(count_in_pane(&after, pending) < count_in_pane(&before, pending));
}

#[test]
fn a_label_outside_the_pane_is_skipped_without_panicking() {
    let pending = color_u32(default_theme().palette[3]);
    let buf = frame(
        &hints_mode(vec![hint(10_000, 0, "a"), hint(0, 10_000, "ms")], ""),
        true,
    );
    assert_eq!(count_in_pane(&buf, pending), 0);
}
