use crate::app_state::AppState;
use crate::config::Config;
use crate::theme::default_theme;

fn make_state() -> AppState {
    AppState::new(Config::default(), default_theme())
}

#[test]
fn push_search_history_ignores_empty_query() {
    let mut s = make_state();
    s.push_search_history(String::new());
    assert!(s.search_history.is_empty());
}

#[test]
fn push_search_history_appends_in_order() {
    let mut s = make_state();
    s.push_search_history("foo".into());
    s.push_search_history("bar".into());
    assert_eq!(s.search_history, vec!["foo".to_string(), "bar".to_string()]);
}

#[test]
fn push_search_history_dedupes_moving_existing_to_end() {
    let mut s = make_state();
    s.push_search_history("foo".into());
    s.push_search_history("bar".into());
    s.push_search_history("foo".into());
    // "foo" must not appear twice; the re-search moves it to the most-recent slot.
    assert_eq!(s.search_history, vec!["bar".to_string(), "foo".to_string()]);
}

#[test]
fn push_search_history_caps_at_50_entries_dropping_oldest() {
    let mut s = make_state();
    for i in 0..60 {
        s.push_search_history(format!("q{i}"));
    }
    assert_eq!(
        s.search_history.len(),
        50,
        "history is capped at 50 entries"
    );
    // The 10 oldest (q0..q9) were dropped; q10 is now the oldest, q59 the newest.
    assert_eq!(s.search_history.first().unwrap(), "q10");
    assert_eq!(s.search_history.last().unwrap(), "q59");
}

#[test]
fn push_search_history_clears_pending_before_buffer() {
    let mut s = make_state();
    s.search_before_history = "draft".into();
    s.push_search_history("committed".into());
    assert!(
        s.search_before_history.is_empty(),
        "committing a search must clear the saved in-progress query"
    );
}

#[test]
fn click_is_forwarded_when_application_enabled_mouse_reporting() {
    assert!(super::forward_click_to_pty(1000, 0, false));
    assert!(super::forward_click_to_pty(1002, 1, false));
    assert!(super::forward_click_to_pty(1006, 2, false));
}

#[test]
fn click_is_handled_locally_without_mouse_reporting() {
    assert!(!super::forward_click_to_pty(0, 0, false));
}

#[test]
fn shift_click_bypasses_mouse_reporting() {
    // Shift must reach the terminal's own selection / link handling even while
    // a full-screen application (Claude Code, vim, tmux) grabs the mouse.
    assert!(!super::forward_click_to_pty(1000, 0, true));
    assert!(!super::forward_click_to_pty(1002, 1, true));
    assert!(!super::forward_click_to_pty(1006, 2, true));
}

#[test]
fn buttons_beyond_right_are_never_forwarded() {
    assert!(!super::forward_click_to_pty(1000, 3, false));
    assert!(!super::forward_click_to_pty(1000, 3, true));
}

// ── rename_chord ──────────────────────────────────────────────────────────

fn ch(s: &str) -> winit::keyboard::Key {
    winit::keyboard::Key::Character(s.into())
}

#[test]
fn rename_ctrl_or_cmd_v_pastes() {
    assert_eq!(
        super::rename_chord(&ch("v"), true),
        super::RenameChord::Paste
    );
    // Ctrl+Shift+V reports an uppercase letter.
    assert_eq!(
        super::rename_chord(&ch("V"), true),
        super::RenameChord::Paste
    );
}

#[test]
fn rename_other_ctrl_or_cmd_chords_type_nothing() {
    for key in ["a", "c", "w", "1"] {
        assert_eq!(
            super::rename_chord(&ch(key), true),
            super::RenameChord::Ignore
        );
    }
}

#[test]
fn rename_plain_keys_edit_the_name() {
    use winit::keyboard::{Key, NamedKey};
    assert_eq!(
        super::rename_chord(&ch("v"), false),
        super::RenameChord::Edit
    );
    assert_eq!(
        super::rename_chord(&ch("a"), false),
        super::RenameChord::Edit
    );
    // Named keys keep working with a modifier held (e.g. Ctrl+Enter commits).
    for named in [NamedKey::Enter, NamedKey::Escape, NamedKey::Backspace] {
        assert_eq!(
            super::rename_chord(&Key::Named(named), true),
            super::RenameChord::Edit
        );
    }
}

// ── search_case_toggle ────────────────────────────────────────────────────

#[test]
fn alt_c_toggles_search_case() {
    assert!(super::search_case_toggle(true, &ch("c"), &ch("c")));
    assert!(super::search_case_toggle(true, &ch("C"), &ch("c")));
}

#[test]
fn option_c_on_macos_arrives_composed_and_still_toggles() {
    // Option+C types "ç"; the key without modifiers is still "c".
    assert!(super::search_case_toggle(true, &ch("ç"), &ch("c")));
}

#[test]
fn plain_c_and_other_alt_keys_do_not_toggle_search_case() {
    assert!(!super::search_case_toggle(false, &ch("c"), &ch("c")));
    assert!(!super::search_case_toggle(true, &ch("x"), &ch("x")));
    assert!(!super::search_case_toggle(
        true,
        &winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter),
        &winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter)
    ));
}

// ── palette_typed_text ────────────────────────────────────────────────────

#[test]
fn the_space_bar_types_a_space_in_the_command_palette() {
    let space = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Space);
    assert_eq!(super::palette_typed_text(&space), Some(" "));
}

#[test]
fn a_character_key_types_itself_in_the_command_palette() {
    assert_eq!(super::palette_typed_text(&ch("t")), Some("t"));
}

#[test]
fn other_named_keys_type_nothing_in_the_command_palette() {
    let tab = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Tab);
    assert_eq!(super::palette_typed_text(&tab), None);
}
