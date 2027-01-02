use winit::keyboard::{Key, NamedKey};

use crate::app_state::AppState;
use crate::config::Config;
use crate::input::InputMode;
use crate::input::keybindings::Action;
use crate::theme::default_theme;
use crate::ui::context_menu::{ContextMenu, MenuCommand, MenuMetrics, MenuTarget};

const M: MenuMetrics = MenuMetrics {
    cell_w: 8,
    row_h: 20,
};

fn state() -> AppState {
    let mut s = AppState::new(Config::default(), default_theme());
    s.add_empty_tab();
    s
}

fn pane_menu(has_selection: bool) -> ContextMenu {
    ContextMenu::open(
        MenuTarget::Pane {
            has_selection,
            url: None,
        },
        (100, 50),
        M,
        (800, 600),
    )
}

fn visual(anchored: bool) -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 3,
        cur_row: 0,
        anchored,
        linewise: false,
    }
}

fn every_mode() -> Vec<InputMode> {
    vec![
        InputMode::Normal,
        InputMode::Insert,
        visual(true),
        visual(false),
        InputMode::RenameTab { buf: "x".into() },
        InputMode::Search {
            query: "q".into(),
            history_pos: None,
        },
        InputMode::CommandPalette {
            query: "q".into(),
            selected: 0,
        },
        InputMode::QuitSave,
        InputMode::Screenshot {
            cx: 5,
            cy: 5,
            half_w: 1,
            half_h: 1,
        },
        InputMode::ScreenshotName {
            cx: 5,
            cy: 5,
            half_w: 1,
            half_h: 1,
            name: "n".into(),
        },
    ]
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

/// Pixel inside row `i` of the state's open menu.
fn row_px(s: &AppState, i: u32) -> (f64, f64) {
    let menu = s.context_menu.as_ref().expect("menu open");
    let [x, y, _, _] = menu.rect;
    ((x + 10) as f64, (y + 1 + i * menu.row_h + 4) as f64)
}

// ── keys ─────────────────────────────────────────────────────────────────────

#[test]
fn keys_do_nothing_without_a_menu() {
    for mode in every_mode() {
        let mut s = state();
        s.set_mode(mode.clone());
        for key in [
            named(NamedKey::Enter),
            named(NamedKey::Escape),
            named(NamedKey::ArrowDown),
            ch("j"),
        ] {
            assert!(s.context_menu_key(&key, false).is_none());
        }
        assert!(s.context_menu.is_none());
        assert_eq!(s.mode(), &mode);
    }
}

#[test]
fn escape_closes_the_menu_in_every_mode_and_keeps_the_mode() {
    for mode in every_mode() {
        for chord in [false, true] {
            let mut s = state();
            s.set_mode(mode.clone());
            s.context_menu = Some(pane_menu(true));
            assert!(
                s.context_menu_key(&named(NamedKey::Escape), chord)
                    .is_none()
            );
            assert!(s.context_menu.is_none(), "mode {mode:?}");
            assert_eq!(s.mode(), &mode);
        }
    }
}

#[test]
fn arrows_and_jk_move_the_highlight_in_every_mode() {
    for mode in every_mode() {
        let mut s = state();
        s.set_mode(mode.clone());
        s.context_menu = Some(pane_menu(true));
        let selected = |s: &AppState| s.context_menu.as_ref().and_then(|m| m.selected);

        assert!(
            s.context_menu_key(&named(NamedKey::ArrowDown), false)
                .is_none()
        );
        assert_eq!(selected(&s), Some(0), "mode {mode:?}");
        assert!(s.context_menu_key(&ch("j"), false).is_none());
        assert_eq!(selected(&s), Some(1));
        assert!(s.context_menu_key(&ch("k"), false).is_none());
        assert_eq!(selected(&s), Some(0));
        assert!(
            s.context_menu_key(&named(NamedKey::ArrowUp), false)
                .is_none()
        );
        assert_eq!(selected(&s), Some(5), "wraps to the last row");
        assert_eq!(s.mode(), &mode, "keys never change the mode");
    }
}

#[test]
fn enter_runs_the_highlighted_row_and_closes_in_every_mode() {
    for mode in every_mode() {
        let mut s = state();
        s.set_mode(mode.clone());
        s.context_menu = Some(pane_menu(false));
        s.context_menu_key(&named(NamedKey::ArrowDown), false); // Paste
        let command = s.context_menu_key(&named(NamedKey::Enter), false);
        match command {
            Some(MenuCommand::Run(a)) => assert!(matches!(a[..], [Action::Paste])),
            _ => panic!("Enter should run Paste in mode {mode:?}"),
        }
        assert!(s.context_menu.is_none());
        assert_eq!(s.mode(), &mode);
    }
}

#[test]
fn enter_with_nothing_highlighted_keeps_the_menu_open() {
    let mut s = state();
    s.context_menu = Some(pane_menu(true));
    assert!(s.context_menu_key(&named(NamedKey::Enter), false).is_none());
    assert!(s.context_menu.is_some());
}

#[test]
fn other_keys_and_chords_are_swallowed_in_every_mode() {
    for mode in every_mode() {
        let mut s = state();
        s.set_mode(mode.clone());
        let menu = pane_menu(true);
        s.context_menu = Some(menu.clone());
        for (key, chord) in [
            (ch("a"), false),
            (ch("q"), true), // Ctrl+Q
            (ch("w"), true), // Ctrl+W
            (ch("j"), true), // Ctrl+J / Alt+J / Cmd+J
            (ch("k"), true),
            (ch("J"), false), // Shift+J
            (ch("v"), true),
            (named(NamedKey::Tab), false),
            (named(NamedKey::Space), false),
            (named(NamedKey::ArrowLeft), false),
        ] {
            assert!(s.context_menu_key(&key, chord).is_none(), "{key:?}");
        }
        assert_eq!(s.context_menu.as_ref(), Some(&menu), "menu untouched");
        assert_eq!(s.mode(), &mode);
    }
}

// ── presses ──────────────────────────────────────────────────────────────────

#[test]
fn a_press_without_a_menu_does_nothing() {
    let mut s = state();
    assert!(s.context_menu_press(10.0, 10.0).is_none());
    assert!(s.context_menu.is_none());
}

#[test]
fn a_press_on_a_row_runs_it_and_closes() {
    let mut s = state();
    s.context_menu = Some(pane_menu(true));
    let (px, py) = row_px(&s, 2); // Split right
    match s.context_menu_press(px, py) {
        Some(MenuCommand::Run(a)) => assert!(matches!(a[..], [Action::SplitH])),
        _ => panic!("the row should run"),
    }
    assert!(s.context_menu.is_none());
}

#[test]
fn a_press_on_a_disabled_row_keeps_the_menu_open() {
    let mut s = state();
    s.context_menu = Some(pane_menu(false));
    let (px, py) = row_px(&s, 0); // Copy, disabled
    assert!(s.context_menu_press(px, py).is_none());
    assert!(s.context_menu.is_some());
}

#[test]
fn a_press_on_the_border_keeps_the_menu_open() {
    let mut s = state();
    s.context_menu = Some(pane_menu(true));
    let [x, y, _, _] = s.context_menu.as_ref().unwrap().rect;
    assert!(s.context_menu_press(x as f64, y as f64).is_none());
    assert!(s.context_menu.is_some());
}

#[test]
fn a_press_outside_closes_without_running_anything() {
    let mut s = state();
    s.context_menu = Some(pane_menu(true));
    assert!(s.context_menu_press(700.0, 500.0).is_none());
    assert!(s.context_menu.is_none());
}

#[test]
fn a_tab_menu_row_selects_the_tab_then_acts() {
    let mut s = state();
    s.add_empty_tab();
    s.context_menu = Some(ContextMenu::open(
        MenuTarget::Tab(1),
        (40, 5),
        M,
        (800, 600),
    ));
    let (px, py) = row_px(&s, 1); // Close tab
    match s.context_menu_press(px, py) {
        Some(MenuCommand::Run(a)) => {
            assert!(matches!(a[..], [Action::GoToTab(1), Action::CloseTab]))
        }
        _ => panic!("the row should run"),
    }
}

// ── has_selection ────────────────────────────────────────────────────────────

#[test]
fn only_an_anchored_visual_selection_counts() {
    for mode in every_mode() {
        let mut s = state();
        s.set_mode(mode.clone());
        let expected = matches!(mode, InputMode::Visual { anchored: true, .. });
        assert_eq!(s.has_selection(), expected, "mode {mode:?}");
    }
}

// ── blocking ─────────────────────────────────────────────────────────────────

#[test]
fn an_open_menu_blocks_the_input_behind_it() {
    let mut s = state();
    assert!(!s.tab_bar_mouse_blocked());
    s.context_menu = Some(pane_menu(true));
    assert!(s.tab_bar_mouse_blocked());
    s.context_menu_key(&named(NamedKey::Escape), false);
    assert!(!s.tab_bar_mouse_blocked());
}
