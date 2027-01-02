use std::time::{Duration, Instant};

use winit::keyboard::{Key, NamedKey, SmolStr};

use super::{NO_HINTS_NOTICE, NOTICE_DURATION};
use crate::app_state::{AppEffect, AppState};
use crate::config::Config;
use crate::input::InputMode;
use crate::input::hints::{Hint, HintKind};
use crate::input::keybindings::Action;
use crate::theme::default_theme;

fn state() -> AppState {
    let mut s = AppState::new(Config::default(), default_theme());
    s.add_empty_tab();
    s
}

fn hint(label: &str, kind: HintKind, text: &str) -> Hint {
    Hint {
        row: 0,
        col: 0,
        text: text.to_string(),
        kind,
        label: label.to_string(),
    }
}

fn sample() -> Vec<Hint> {
    vec![
        hint("a", HintKind::Url, "https://example.com"),
        hint("s", HintKind::Path, "/tmp/x"),
        hint("ma", HintKind::Hash, "abc1234"),
        hint("ms", HintKind::Url, "https://example.org"),
    ]
}

fn in_hints() -> AppState {
    let mut s = state();
    s.enter_hints(sample(), Instant::now());
    assert!(matches!(s.mode(), InputMode::Hints { .. }));
    s
}

fn char_key(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

fn visual() -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: true,
        linewise: false,
    }
}

fn typed(s: &AppState) -> String {
    match s.mode() {
        InputMode::Hints { typed, .. } => typed.clone(),
        other => panic!("not in hints mode: {other:?}"),
    }
}

// ── entering ─────────────────────────────────────────────────────────────────

#[test]
fn entering_with_matches_sets_the_mode() {
    let mut s = state();
    let effects = s.enter_hints(sample(), Instant::now());
    assert!(matches!(effects[..], [AppEffect::Redraw]));
    match s.mode() {
        InputMode::Hints {
            hints,
            typed,
            return_normal,
        } => {
            assert_eq!(hints, &sample());
            assert!(typed.is_empty());
            assert!(!return_normal);
        }
        other => panic!("{other:?}"),
    }
    assert!(s.status_notice.is_none());
}

#[test]
fn entering_without_matches_keeps_the_mode_and_posts_a_notice() {
    for mode in [InputMode::Insert, InputMode::Normal, visual()] {
        let mut s = state();
        s.set_mode(mode.clone());
        let now = Instant::now();
        let effects = s.enter_hints(vec![], now);
        assert!(matches!(effects[..], [AppEffect::Redraw]));
        assert_eq!(s.mode(), &mode);
        assert_eq!(s.status_notice_at(now), Some(NO_HINTS_NOTICE));
    }
}

#[test]
fn the_notice_expires() {
    let mut s = state();
    let now = Instant::now();
    s.enter_hints(vec![], now);
    let almost = now + NOTICE_DURATION - Duration::from_millis(1);
    assert_eq!(s.status_notice_at(almost), Some(NO_HINTS_NOTICE));
    assert_eq!(s.status_notice_at(now + NOTICE_DURATION), None);
}

#[test]
fn entering_without_a_tab_does_nothing() {
    let mut s = AppState::new(Config::default(), default_theme());
    assert!(s.enter_hints(sample(), Instant::now()).is_empty());
    assert!(s.do_open_hints().is_empty());
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn the_action_on_a_tab_without_a_pane_finds_nothing() {
    let mut s = state();
    let effects = s.dispatch_action(Action::HintsOpen);
    assert!(matches!(effects[..], [AppEffect::Redraw]));
    assert!(matches!(s.mode(), InputMode::Insert));
    assert!(s.status_notice.is_some());
}

#[test]
fn the_action_is_ignored_in_modes_that_own_the_keyboard() {
    let modes = [
        InputMode::RenameTab { buf: String::new() },
        InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        InputMode::CommandPalette {
            query: String::new(),
            selected: 0,
        },
        InputMode::QuitSave,
        InputMode::Screenshot {
            cx: 1,
            cy: 1,
            half_w: 1,
            half_h: 1,
        },
        InputMode::ScreenshotName {
            cx: 1,
            cy: 1,
            half_w: 1,
            half_h: 1,
            name: String::new(),
        },
        InputMode::Hints {
            hints: sample(),
            typed: "m".into(),
            return_normal: true,
        },
    ];
    for mode in modes {
        let mut s = state();
        s.set_mode(mode.clone());
        assert!(s.dispatch_action(Action::HintsOpen).is_empty(), "{mode:?}");
        assert_eq!(s.mode(), &mode);
        assert!(s.status_notice.is_none());
    }
}

// ── leaving ──────────────────────────────────────────────────────────────────

#[test]
fn cancel_returns_to_the_mode_hints_came_from() {
    for (from, back) in [
        (InputMode::Insert, InputMode::Insert),
        (InputMode::Normal, InputMode::Normal),
        (visual(), InputMode::Insert),
    ] {
        let mut s = state();
        s.set_mode(from);
        s.enter_hints(sample(), Instant::now());
        assert!(s.cancel_hints());
        assert_eq!(s.mode(), &back);
    }
}

#[test]
fn cancel_outside_hints_mode_changes_nothing() {
    let mut s = state();
    s.set_mode(InputMode::Normal);
    assert!(!s.cancel_hints());
    assert!(matches!(s.mode(), InputMode::Normal));
    assert!(!s.cancel_hints_in_tab(7));
}

#[test]
fn cancel_in_another_tab_leaves_the_active_one_alone() {
    let mut s = in_hints();
    s.add_empty_tab(); // tab 1 is now active, tab 0 keeps its hints
    assert!(matches!(s.mode(), InputMode::Insert));
    assert!(matches!(s.tabs[0].mode, InputMode::Hints { .. }));
    assert!(s.cancel_hints_in_tab(0));
    assert!(matches!(s.tabs[0].mode, InputMode::Insert));
}

// ── keys ─────────────────────────────────────────────────────────────────────

#[test]
fn a_url_label_opens_the_url_and_leaves_the_mode() {
    let mut s = in_hints();
    let effects = s.apply_hint_key(&char_key("a"), false);
    assert!(matches!(
        &effects[..],
        [AppEffect::OpenUrl(u), AppEffect::Redraw] if u == "https://example.com"
    ));
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn an_uppercase_url_label_copies_the_url() {
    let mut s = in_hints();
    let effects = s.apply_hint_key(&char_key("A"), false);
    assert!(matches!(
        &effects[..],
        [AppEffect::CopyText(t), AppEffect::Redraw] if t == "https://example.com"
    ));
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn a_path_label_copies_in_either_case() {
    for key in ["s", "S"] {
        let mut s = in_hints();
        let effects = s.apply_hint_key(&char_key(key), false);
        assert!(matches!(
            &effects[..],
            [AppEffect::CopyText(t), AppEffect::Redraw] if t == "/tmp/x"
        ));
    }
}

#[test]
fn a_two_letter_label_needs_both_letters() {
    let mut s = in_hints();
    let effects = s.apply_hint_key(&char_key("m"), false);
    assert!(matches!(effects[..], [AppEffect::Redraw]));
    assert_eq!(typed(&s), "m");
    let effects = s.apply_hint_key(&char_key("a"), false);
    assert!(matches!(
        &effects[..],
        [AppEffect::CopyText(t), AppEffect::Redraw] if t == "abc1234"
    ));
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn shift_on_the_first_letter_of_a_two_letter_label_copies_a_url() {
    let mut s = in_hints();
    s.apply_hint_key(&char_key("M"), false);
    // Shift released and pressed again between the letters.
    assert!(
        s.apply_hint_key(&Key::Named(NamedKey::Shift), false)
            .is_empty()
    );
    assert_eq!(typed(&s), "M");
    let effects = s.apply_hint_key(&char_key("s"), false);
    assert!(matches!(
        &effects[..],
        [AppEffect::CopyText(t), AppEffect::Redraw] if t == "https://example.org"
    ));
}

#[test]
fn backspace_takes_a_letter_back_then_cancels() {
    let mut s = in_hints();
    s.apply_hint_key(&char_key("m"), false);
    s.apply_hint_key(&Key::Named(NamedKey::Backspace), false);
    assert_eq!(typed(&s), "");
    s.apply_hint_key(&Key::Named(NamedKey::Backspace), false);
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn escape_and_keys_that_start_no_label_cancel_without_acting() {
    for key in [
        Key::Named(NamedKey::Escape),
        Key::Named(NamedKey::Enter),
        char_key("z"),
        char_key("3"),
    ] {
        let mut s = in_hints();
        let effects = s.apply_hint_key(&key, false);
        assert!(matches!(effects[..], [AppEffect::Redraw]), "{key:?}");
        assert!(matches!(s.mode(), InputMode::Insert), "{key:?}");
    }
}

#[test]
fn a_wrong_second_letter_cancels() {
    let mut s = in_hints();
    s.apply_hint_key(&char_key("m"), false);
    let effects = s.apply_hint_key(&char_key("z"), false);
    assert!(matches!(effects[..], [AppEffect::Redraw]));
    assert!(matches!(s.mode(), InputMode::Insert));
}

#[test]
fn a_label_typed_with_ctrl_alt_or_cmd_cancels_without_acting() {
    for key in ["a", "A", "m"] {
        let mut s = in_hints();
        let effects = s.apply_hint_key(&char_key(key), true);
        assert!(matches!(effects[..], [AppEffect::Redraw]), "{key}");
        assert!(matches!(s.mode(), InputMode::Insert));
    }
}

#[test]
fn modifier_keys_alone_keep_the_mode() {
    for named in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
    ] {
        for chord in [false, true] {
            let mut s = in_hints();
            assert!(s.apply_hint_key(&Key::Named(named), chord).is_empty());
            assert!(matches!(s.mode(), InputMode::Hints { .. }));
        }
    }
}

#[test]
fn leaving_by_key_returns_to_normal_when_entered_from_normal() {
    for key in [char_key("s"), Key::Named(NamedKey::Escape)] {
        let mut s = state();
        s.set_mode(InputMode::Normal);
        s.enter_hints(sample(), Instant::now());
        s.apply_hint_key(&key, false);
        assert!(matches!(s.mode(), InputMode::Normal));
    }
}

#[test]
fn hint_keys_do_nothing_in_every_other_mode() {
    let modes = [
        InputMode::Insert,
        InputMode::Normal,
        visual(),
        InputMode::RenameTab { buf: "x".into() },
        InputMode::Search {
            query: "q".into(),
            history_pos: None,
        },
        InputMode::CommandPalette {
            query: String::new(),
            selected: 0,
        },
        InputMode::QuitSave,
        InputMode::Screenshot {
            cx: 1,
            cy: 1,
            half_w: 1,
            half_h: 1,
        },
        InputMode::ScreenshotName {
            cx: 1,
            cy: 1,
            half_w: 1,
            half_h: 1,
            name: String::new(),
        },
    ];
    for mode in modes {
        let mut s = state();
        s.set_mode(mode.clone());
        assert!(s.apply_hint_key(&char_key("a"), false).is_empty());
        assert!(
            s.apply_hint_key(&Key::Named(NamedKey::Escape), false)
                .is_empty()
        );
        assert_eq!(s.mode(), &mode);
    }
}

#[test]
fn hints_mode_blocks_the_tab_bar_mouse() {
    let s = in_hints();
    assert!(s.tab_bar_mouse_blocked());
}
