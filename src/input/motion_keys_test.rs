use winit::keyboard::{Key, NamedKey, NativeKey, SmolStr};

use super::*;

fn ch(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

fn visual() -> InputMode {
    InputMode::Visual {
        start_col: 1,
        start_row: 2,
        cur_col: 3,
        cur_row: 4,
        anchored: true,
        linewise: true,
    }
}

fn other_modes() -> Vec<InputMode> {
    vec![
        InputMode::Insert,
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
            cx: 0,
            cy: 0,
            half_w: 1,
            half_h: 1,
        },
        InputMode::ScreenshotName {
            cx: 0,
            cy: 0,
            half_w: 1,
            half_h: 1,
            name: String::new(),
        },
    ]
}

/// Feed unmodified character keys; return the outcome of the last one.
fn type_keys(m: &mut MotionInput, keys: &[&str], mode: &InputMode) -> KeyOutcome {
    let mut last = KeyOutcome::Consumed;
    for k in keys {
        last = m.feed(&ch(k), false, mode);
    }
    last
}

fn is_pass(o: &KeyOutcome, n: usize) -> bool {
    matches!(o, KeyOutcome::Pass(x) if *x == n)
}

fn is_find(o: &KeyOutcome, kind: FindKind, c: char, count: usize, repeat: bool) -> bool {
    matches!(
        o,
        KeyOutcome::Act(Action::VisualFind { kind: k, ch, count: n, repeat: r })
            if *k == kind && *ch == c && *n == count && *r == repeat
    )
}

// ── plain keys ───────────────────────────────────────────────────────────────

#[test]
fn a_plain_key_passes_once() {
    for mode in [InputMode::Normal, visual()] {
        let mut m = MotionInput::default();
        for k in [
            "j", "k", "h", "l", "w", "y", "v", "V", "q", "/", "0", "$", "G", "^",
        ] {
            assert!(is_pass(&m.feed(&ch(k), false, &mode), 1), "{k}");
            assert!(!m.is_pending());
        }
    }
}

#[test]
fn nothing_is_taken_outside_normal_and_visual() {
    for mode in other_modes() {
        let mut m = MotionInput::default();
        for k in ["5", "g", "f", "t", "F", "T", ";", ",", "0"] {
            assert!(is_pass(&m.feed(&ch(k), false, &mode), 1), "{k} in {mode:?}");
            assert!(!m.is_pending(), "{k} in {mode:?}");
        }
    }
}

#[test]
fn leaving_the_mode_drops_an_unfinished_sequence() {
    for keys in [&["4"][..], &["g"], &["f"]] {
        let mut m = MotionInput::default();
        type_keys(&mut m, keys, &visual());
        assert!(m.is_pending());
        assert!(is_pass(&m.feed(&ch("g"), false, &InputMode::Insert), 1));
        assert!(!m.is_pending());
        // Back in Visual the old prefix is gone.
        assert!(is_pass(&m.feed(&ch("j"), false, &visual()), 1));
    }
}

// ── counts ───────────────────────────────────────────────────────────────────

#[test]
fn a_count_repeats_the_next_key() {
    for mode in [InputMode::Normal, visual()] {
        let mut m = MotionInput::default();
        assert!(matches!(
            m.feed(&ch("5"), false, &mode),
            KeyOutcome::Consumed
        ));
        assert!(m.is_pending());
        assert!(is_pass(&m.feed(&ch("j"), false, &mode), 5));
        assert!(!m.is_pending());
        // The count is used up.
        assert!(is_pass(&m.feed(&ch("j"), false, &mode), 1));
    }
}

#[test]
fn a_count_has_several_digits_and_zero_continues_it() {
    let mut m = MotionInput::default();
    assert!(is_pass(
        &type_keys(&mut m, &["1", "0", "5", "w"], &visual()),
        105
    ));
}

#[test]
fn zero_without_a_count_is_the_line_start_key() {
    let mut m = MotionInput::default();
    assert!(is_pass(&m.feed(&ch("0"), false, &visual()), 1));
    assert!(!m.is_pending());
}

#[test]
fn a_count_stops_growing_at_the_limit() {
    let mut m = MotionInput::default();
    let out = type_keys(
        &mut m,
        &["9", "9", "9", "9", "9", "9", "j"],
        &InputMode::Normal,
    );
    assert!(is_pass(&out, MAX_COUNT));
}

#[test]
fn a_count_applies_to_named_keys_and_shortcuts() {
    let mut m = MotionInput::default();
    m.feed(&ch("3"), false, &visual());
    assert!(is_pass(
        &m.feed(&named(NamedKey::ArrowDown), false, &visual()),
        3
    ));
    m.feed(&ch("4"), false, &InputMode::Normal);
    // Ctrl+D
    assert!(is_pass(&m.feed(&ch("d"), true, &InputMode::Normal), 4));
    assert!(!m.is_pending());
}

#[test]
fn a_modified_digit_is_not_a_count() {
    // Alt+2 / Cmd+2 jump to a tab, Ctrl+0 resets the font size.
    for mode in [InputMode::Normal, visual()] {
        let mut m = MotionInput::default();
        for k in ["2", "0", "9"] {
            assert!(is_pass(&m.feed(&ch(k), true, &mode), 1));
            assert!(!m.is_pending());
        }
    }
}

#[test]
fn escape_cancels_a_count_without_leaving_the_mode() {
    let mut m = MotionInput::default();
    m.feed(&ch("7"), false, &visual());
    assert!(matches!(
        m.feed(&named(NamedKey::Escape), false, &visual()),
        KeyOutcome::Consumed
    ));
    assert!(!m.is_pending());
    // With nothing pending Escape is the mode's own key again.
    assert!(is_pass(
        &m.feed(&named(NamedKey::Escape), false, &visual()),
        1
    ));
    assert!(is_pass(&m.feed(&ch("j"), false, &visual()), 1));
}

// ── gg ───────────────────────────────────────────────────────────────────────

#[test]
fn gg_goes_to_the_top_of_the_scrollback() {
    let mut m = MotionInput::default();
    assert!(matches!(
        m.feed(&ch("g"), false, &InputMode::Normal),
        KeyOutcome::Consumed
    ));
    assert!(matches!(
        m.feed(&ch("g"), false, &InputMode::Normal),
        KeyOutcome::Act(Action::ScrollToTop)
    ));
    assert!(!m.is_pending());

    assert!(matches!(
        type_keys(&mut m, &["g", "g"], &visual()),
        KeyOutcome::Act(Action::VisualTop)
    ));
    assert!(!m.is_pending());
}

#[test]
fn g_followed_by_another_key_runs_that_key_alone() {
    let mut m = MotionInput::default();
    assert!(is_pass(&type_keys(&mut m, &["g", "j"], &visual()), 1));
    assert!(!m.is_pending());
    // g then a search key starts the search.
    assert!(matches!(
        type_keys(&mut m, &["g", "f"], &visual()),
        KeyOutcome::Consumed
    ));
    assert!(is_find(
        &m.feed(&ch("x"), false, &visual()),
        FindKind::Forward,
        'x',
        1,
        false
    ));
}

#[test]
fn a_count_before_gg_is_ignored() {
    let mut m = MotionInput::default();
    assert!(matches!(
        type_keys(&mut m, &["5", "g", "g"], &visual()),
        KeyOutcome::Act(Action::VisualTop)
    ));
    assert!(is_pass(&m.feed(&ch("j"), false, &visual()), 1));
    // …and is dropped when the g is abandoned.
    assert!(is_pass(&type_keys(&mut m, &["5", "g", "j"], &visual()), 1));
}

#[test]
fn g_is_cancelled_by_escape_a_shortcut_or_a_named_key() {
    let mut m = MotionInput::default();
    m.feed(&ch("g"), false, &visual());
    assert!(matches!(
        m.feed(&named(NamedKey::Escape), false, &visual()),
        KeyOutcome::Consumed
    ));
    assert!(matches!(
        m.feed(&ch("g"), false, &visual()),
        KeyOutcome::Consumed
    ));

    m.reset();
    m.feed(&ch("g"), false, &visual());
    // Ctrl+G is not the second g.
    assert!(is_pass(&m.feed(&ch("g"), true, &visual()), 1));
    assert!(!m.is_pending());

    m.feed(&ch("g"), false, &visual());
    assert!(is_pass(
        &m.feed(&named(NamedKey::ArrowUp), false, &visual()),
        1
    ));
    assert!(!m.is_pending());
}

#[test]
fn capital_g_is_not_a_prefix() {
    for mode in [InputMode::Normal, visual()] {
        let mut m = MotionInput::default();
        assert!(is_pass(&m.feed(&ch("G"), false, &mode), 1));
        assert!(!m.is_pending());
    }
}

// ── f / t / F / T ────────────────────────────────────────────────────────────

#[test]
fn each_search_key_waits_for_its_character() {
    for (key, kind) in [
        ("f", FindKind::Forward),
        ("t", FindKind::ForwardTill),
        ("F", FindKind::Backward),
        ("T", FindKind::BackwardTill),
    ] {
        let mut m = MotionInput::default();
        assert!(matches!(
            m.feed(&ch(key), false, &visual()),
            KeyOutcome::Consumed
        ));
        assert!(m.is_pending());
        assert!(is_find(
            &m.feed(&ch("/"), false, &visual()),
            kind,
            '/',
            1,
            false
        ));
        assert!(!m.is_pending());
    }
}

#[test]
fn the_target_can_be_any_key_that_has_a_meaning_elsewhere() {
    for target in ["q", "y", "g", "f", ";", ",", "5", "0", "G", "é", "日"] {
        let mut m = MotionInput::default();
        m.feed(&ch("f"), false, &visual());
        let c = target.chars().next().unwrap_or(' ');
        assert!(
            is_find(
                &m.feed(&ch(target), false, &visual()),
                FindKind::Forward,
                c,
                1,
                false
            ),
            "{target}"
        );
    }
}

#[test]
fn space_is_a_valid_target() {
    let mut m = MotionInput::default();
    m.feed(&ch("t"), false, &visual());
    assert!(is_find(
        &m.feed(&named(NamedKey::Space), false, &visual()),
        FindKind::ForwardTill,
        ' ',
        1,
        false
    ));
}

#[test]
fn a_modifier_key_press_does_not_end_the_search() {
    // f, then Shift goes down, then X.
    let mut m = MotionInput::default();
    m.feed(&ch("f"), false, &visual());
    for k in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
        NamedKey::CapsLock,
    ] {
        assert!(is_pass(&m.feed(&named(k), false, &visual()), 1));
        assert!(is_pass(&m.feed(&named(k), true, &visual()), 1));
        assert!(m.is_pending());
    }
    assert!(is_pass(&m.feed(&Key::Dead(Some('´')), false, &visual()), 1));
    assert!(is_pass(
        &m.feed(
            &Key::Unidentified(NativeKey::Unidentified),
            false,
            &visual()
        ),
        1
    ));
    assert!(m.is_pending());
    assert!(is_find(
        &m.feed(&ch("X"), false, &visual()),
        FindKind::Forward,
        'X',
        1,
        false
    ));
}

#[test]
fn a_count_before_a_search_is_passed_to_it() {
    let mut m = MotionInput::default();
    let out = type_keys(&mut m, &["3", "f", "."], &visual());
    assert!(is_find(&out, FindKind::Forward, '.', 3, false));
    assert!(!m.is_pending());
}

#[test]
fn a_pending_search_is_cancelled_by_escape_a_shortcut_or_a_named_key() {
    let mut m = MotionInput::default();
    m.feed(&ch("f"), false, &visual());
    assert!(matches!(
        m.feed(&named(NamedKey::Escape), false, &visual()),
        KeyOutcome::Consumed
    ));
    assert!(is_pass(&m.feed(&ch("j"), false, &visual()), 1));

    m.feed(&ch("t"), false, &visual());
    // Ctrl+C is not a target.
    assert!(is_pass(&m.feed(&ch("c"), true, &visual()), 1));
    assert!(is_pass(&m.feed(&ch("j"), false, &visual()), 1));

    m.feed(&ch("F"), false, &visual());
    assert!(is_pass(
        &m.feed(&named(NamedKey::Enter), false, &visual()),
        1
    ));
    assert!(!m.is_pending());
}

#[test]
fn a_key_that_types_several_characters_is_not_a_target() {
    let mut m = MotionInput::default();
    m.feed(&ch("f"), false, &visual());
    assert!(is_pass(&m.feed(&ch("ab"), false, &visual()), 1));
    assert!(!m.is_pending());
}

#[test]
fn search_keys_are_plain_keys_in_normal_mode() {
    let mut m = MotionInput::default();
    for k in ["f", "t", "F", "T", ";", ","] {
        assert!(
            is_pass(&m.feed(&ch(k), false, &InputMode::Normal), 1),
            "{k}"
        );
        assert!(!m.is_pending());
    }
}

// ── ; and , ──────────────────────────────────────────────────────────────────

#[test]
fn semicolon_repeats_and_comma_reverses_the_last_search() {
    for (key, kind) in [
        ("f", FindKind::Forward),
        ("t", FindKind::ForwardTill),
        ("F", FindKind::Backward),
        ("T", FindKind::BackwardTill),
    ] {
        let mut m = MotionInput::default();
        type_keys(&mut m, &[key, "x"], &visual());
        assert!(is_find(
            &m.feed(&ch(";"), false, &visual()),
            kind,
            'x',
            1,
            true
        ));
        assert!(is_find(
            &m.feed(&ch(","), false, &visual()),
            kind.reversed(),
            'x',
            1,
            true
        ));
        // The comma did not turn the remembered search around.
        assert!(is_find(
            &m.feed(&ch(";"), false, &visual()),
            kind,
            'x',
            1,
            true
        ));
    }
}

#[test]
fn repeats_take_a_count() {
    let mut m = MotionInput::default();
    type_keys(&mut m, &["f", "x"], &visual());
    assert!(is_find(
        &type_keys(&mut m, &["2", ";"], &visual()),
        FindKind::Forward,
        'x',
        2,
        true
    ));
    assert!(is_find(
        &type_keys(&mut m, &["4", ","], &visual()),
        FindKind::Backward,
        'x',
        4,
        true
    ));
}

#[test]
fn repeating_with_no_earlier_search_does_nothing() {
    let mut m = MotionInput::default();
    assert!(matches!(
        m.feed(&ch(";"), false, &visual()),
        KeyOutcome::Consumed
    ));
    assert!(matches!(
        m.feed(&ch(","), false, &visual()),
        KeyOutcome::Consumed
    ));
    // A count in front of it is used up too.
    assert!(matches!(
        type_keys(&mut m, &["3", ";"], &visual()),
        KeyOutcome::Consumed
    ));
    assert!(!m.is_pending());
}

#[test]
fn the_last_search_survives_other_keys_a_reset_and_a_mode_change() {
    let mut m = MotionInput::default();
    type_keys(&mut m, &["t", "x"], &visual());
    m.feed(&ch("j"), false, &visual());
    m.feed(&named(NamedKey::Escape), false, &visual());
    m.feed(&ch("a"), false, &InputMode::Insert);
    m.reset();
    assert!(is_find(
        &m.feed(&ch(";"), false, &visual()),
        FindKind::ForwardTill,
        'x',
        1,
        true
    ));
}

#[test]
fn modified_repeat_keys_are_shortcuts() {
    // Ctrl+, opens the settings.
    let mut m = MotionInput::default();
    type_keys(&mut m, &["f", "x"], &visual());
    assert!(is_pass(&m.feed(&ch(","), true, &visual()), 1));
    assert!(is_pass(&m.feed(&ch(";"), true, &visual()), 1));
}
