//! Kitty keyboard protocol ("disambiguate escape codes") through the full key
//! dispatch: what reaches the PTY, and which mmterm shortcuts must not change.

use winit::keyboard::{Key, NamedKey, SmolStr};

use super::*;
use crate::input::mode::InputMode;

const NONE: KeyMods = KeyMods {
    shift: false,
    alt: false,
    ctrl: false,
};
const SHIFT: KeyMods = KeyMods {
    shift: true,
    ..NONE
};
const ALT: KeyMods = KeyMods { alt: true, ..NONE };
const CTRL: KeyMods = KeyMods { ctrl: true, ..NONE };
const CTRL_SHIFT: KeyMods = KeyMods {
    shift: true,
    ..CTRL
};

const LEGACY: KeyEncoding = KeyEncoding {
    application_cursor_keys: false,
    kitty_flags: 0,
};
const KITTY: KeyEncoding = KeyEncoding {
    application_cursor_keys: false,
    kitty_flags: DISAMBIGUATE,
};

fn ch(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

fn visual(anchored: bool) -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored,
        linewise: false,
    }
}

fn press_in(key: &Key, mods: KeyMods, mode: &InputMode, encoding: KeyEncoding) -> Action {
    handle_key_encoded(key, None, mods, false, mode, (80, 24), encoding)
}

fn press(key: &Key, mods: KeyMods, encoding: KeyEncoding) -> Action {
    press_in(key, mods, &InputMode::Insert, encoding)
}

fn press_cmd(key: &Key, mods: KeyMods, encoding: KeyEncoding) -> Action {
    handle_key_encoded(
        key,
        None,
        mods,
        true,
        &InputMode::Insert,
        (80, 24),
        encoding,
    )
}

/// What an action does, as text: the PTY bytes (ESC spelled out) or a tag.
fn show(action: Action) -> String {
    match action {
        Action::SendToPty(b) => String::from_utf8_lossy(&b).replace('\x1b', "ESC"),
        Action::None => "<none>".into(),
        Action::CtrlWPrefix => "<ctrl-w>".into(),
        Action::Paste => "<paste>".into(),
        Action::Copy => "<copy>".into(),
        Action::LastTab => "<last-tab>".into(),
        Action::NextTab => "<next-tab>".into(),
        Action::PrevTab => "<prev-tab>".into(),
        Action::NewTab => "<new-tab>".into(),
        Action::CloseTab => "<close-tab>".into(),
        Action::GoToTab(i) => format!("<tab {i}>"),
        Action::ToggleFullscreen => "<fullscreen>".into(),
        Action::TogglePassthrough => "<passthrough>".into(),
        Action::Quit => "<quit>".into(),
        Action::OpenConfig => "<config>".into(),
        Action::ScrollUp(n) => format!("<scroll-up {n}>"),
        Action::ScrollToTop => "<scroll-top>".into(),
        Action::ResizePaneUp => "<resize-up>".into(),
        Action::ClearScrollback => "<clear-scrollback>".into(),
        Action::IncreaseFontSize => "<font+>".into(),
        Action::SetMode(InputMode::Normal) => "<mode normal>".into(),
        Action::SetMode(InputMode::Insert) => "<mode insert>".into(),
        Action::SetMode(_) => "<mode other>".into(),
        _ => "<other>".into(),
    }
}

// ── flag off: nothing changes ────────────────────────────────────────────────

#[test]
fn legacy_encoding_is_unchanged_when_the_flag_is_off() {
    let cases = [
        (named(NamedKey::Enter), NONE, "\r"),
        (named(NamedKey::Enter), SHIFT, "\r"),
        (named(NamedKey::Enter), ALT, "ESC\r"),
        (named(NamedKey::Tab), NONE, "\t"),
        (named(NamedKey::Tab), SHIFT, "ESC[Z"),
        (named(NamedKey::Escape), NONE, "ESC"),
        (named(NamedKey::Backspace), NONE, "\x7f"),
        (named(NamedKey::Backspace), ALT, "ESC\x7f"),
        (ch("i"), CTRL, "\t"),
        (ch("m"), CTRL, "\r"),
        (ch("c"), CTRL, "\x03"),
        (ch("a"), ALT, "ESCa"),
        (ch("A"), CTRL_SHIFT, "\x01"),
        (named(NamedKey::ArrowUp), NONE, "ESC[A"),
        (named(NamedKey::ArrowUp), SHIFT, "ESC[A"),
        (named(NamedKey::Home), NONE, "ESC[1~"),
        (named(NamedKey::F5), SHIFT, "ESC[15~"),
    ];
    for (key, mods, expected) in cases {
        assert_eq!(
            show(press(&key, mods, LEGACY)),
            expected,
            "{key:?} {mods:?}"
        );
    }
}

#[test]
fn unsupported_flag_bits_alone_keep_legacy_encoding() {
    // `Grid::kitty_keyboard.flags()` never reports these, but the dispatch
    // must not depend on that.
    for flags in [2u8, 4, 8, 16, 30] {
        let encoding = KeyEncoding {
            application_cursor_keys: false,
            kitty_flags: flags,
        };
        assert_eq!(
            show(press(&named(NamedKey::Enter), SHIFT, encoding)),
            "\r",
            "flags {flags}"
        );
        assert_eq!(show(press(&named(NamedKey::Escape), NONE, encoding)), "ESC");
    }
}

// ── flag on: keys bound for the PTY ──────────────────────────────────────────

#[test]
fn keys_sent_to_the_pty_are_disambiguated() {
    let cases = [
        (named(NamedKey::Enter), NONE, "\r"),
        (named(NamedKey::Enter), SHIFT, "ESC[13;2u"),
        (named(NamedKey::Enter), ALT, "ESC[13;3u"),
        (named(NamedKey::Enter), CTRL_SHIFT, "ESC[13;6u"),
        (named(NamedKey::Tab), NONE, "\t"),
        (named(NamedKey::Tab), SHIFT, "ESC[9;2u"),
        (named(NamedKey::Tab), CTRL_SHIFT, "ESC[9;6u"),
        (named(NamedKey::Escape), NONE, "ESC[27u"),
        (named(NamedKey::Backspace), NONE, "\x7f"),
        (named(NamedKey::Backspace), ALT, "ESC[127;3u"),
        (named(NamedKey::Backspace), CTRL, "ESC[127;5u"),
        (ch("i"), CTRL, "ESC[105;5u"),
        (ch("m"), CTRL, "ESC[109;5u"),
        (ch("["), CTRL, "ESC[91;5u"),
        (ch("c"), CTRL, "ESC[99;5u"),
        (ch("d"), CTRL, "ESC[100;5u"),
        (ch("a"), ALT, "ESC[97;3u"),
        (ch("A"), CTRL_SHIFT, "ESC[97;6u"),
        (ch("a"), NONE, "a"),
        (ch("A"), SHIFT, "A"),
        (named(NamedKey::Space), NONE, " "),
        (named(NamedKey::Space), CTRL, "ESC[32;5u"),
        (named(NamedKey::ArrowUp), NONE, "ESC[A"),
        (named(NamedKey::ArrowUp), SHIFT, "ESC[1;2A"),
        (named(NamedKey::ArrowLeft), CTRL, "ESC[1;5D"),
        (named(NamedKey::ArrowLeft), ALT, "ESC[1;3D"),
        (named(NamedKey::ArrowRight), ALT, "ESC[1;3C"),
        (named(NamedKey::Home), NONE, "ESC[H"),
        (named(NamedKey::End), SHIFT, "ESC[1;2F"),
        (named(NamedKey::Delete), CTRL, "ESC[3;5~"),
        (named(NamedKey::F1), NONE, "ESCOP"),
        (named(NamedKey::F5), SHIFT, "ESC[15;2~"),
    ];
    for (key, mods, expected) in cases {
        assert_eq!(show(press(&key, mods, KITTY)), expected, "{key:?} {mods:?}");
    }
}

#[test]
fn extra_stored_flag_bits_do_not_disable_disambiguation() {
    let encoding = KeyEncoding {
        application_cursor_keys: false,
        kitty_flags: 0b1_1111,
    };
    assert_eq!(
        show(press(&named(NamedKey::Enter), SHIFT, encoding)),
        "ESC[13;2u"
    );
}

#[test]
fn application_cursor_keys_still_apply_to_unmodified_cursor_keys() {
    let encoding = KeyEncoding {
        application_cursor_keys: true,
        kitty_flags: DISAMBIGUATE,
    };
    assert_eq!(
        show(press(&named(NamedKey::ArrowUp), NONE, encoding)),
        "ESCOA"
    );
    assert_eq!(
        show(press(&named(NamedKey::ArrowUp), SHIFT, encoding)),
        "ESC[1;2A"
    );
}

#[test]
fn base_key_is_used_for_the_key_code() {
    let action = handle_key_encoded(
        &ch("!"),
        Some(&ch("1")),
        KeyMods { alt: true, ..SHIFT },
        false,
        &InputMode::Insert,
        (80, 24),
        KITTY,
    );
    assert_eq!(show(action), "ESC[49;4u");
}

// ── flag on: mmterm shortcuts are untouched ──────────────────────────────────

#[test]
fn mmterm_shortcuts_are_the_same_with_the_flag_on_and_off() {
    let cases = [
        (ch("w"), CTRL, "<ctrl-w>"),
        (ch("t"), CTRL, "<new-tab>"),
        (ch("q"), CTRL, "<quit>"),
        (ch(","), CTRL, "<config>"),
        (ch("b"), CTRL, "<passthrough>"),
        (ch("+"), CTRL, "<font+>"),
        (ch("."), CTRL, "<mode normal>"),
        (ch("\\"), CTRL, "<mode normal>"),
        (named(NamedKey::Tab), CTRL, "<last-tab>"),
        (named(NamedKey::Enter), CTRL, "<fullscreen>"),
        (named(NamedKey::PageDown), CTRL, "<next-tab>"),
        (named(NamedKey::PageUp), CTRL, "<prev-tab>"),
        (ch("V"), CTRL_SHIFT, "<paste>"),
        (ch("W"), CTRL_SHIFT, "<close-tab>"),
        (ch("K"), CTRL_SHIFT, "<clear-scrollback>"),
        (named(NamedKey::ArrowUp), CTRL_SHIFT, "<resize-up>"),
        (named(NamedKey::Home), CTRL_SHIFT, "<scroll-top>"),
        (named(NamedKey::PageUp), SHIFT, "<scroll-up 24>"),
        (ch("1"), ALT, "<tab 0>"),
        (ch("9"), ALT, "<tab 8>"),
        (named(NamedKey::Tab), ALT, "<none>"),
    ];
    for (key, mods, expected) in cases {
        for encoding in [LEGACY, KITTY] {
            assert_eq!(
                show(press(&key, mods, encoding)),
                expected,
                "{key:?} {mods:?} flags {}",
                encoding.kitty_flags
            );
        }
    }
}

#[test]
fn cmd_shortcuts_are_the_same_with_the_flag_on_and_off() {
    let cases = [
        (ch("v"), NONE, "<paste>"),
        (ch("1"), NONE, "<tab 0>"),
        (ch("k"), NONE, "<clear-scrollback>"),
        (ch("t"), NONE, "<new-tab>"),
        // macOS line-editing keys are fixed translations, not key reports.
        (named(NamedKey::ArrowLeft), NONE, "\x01"),
        (named(NamedKey::ArrowRight), NONE, "\x05"),
        (named(NamedKey::Backspace), NONE, "\x15"),
        // A Cmd+key with no shortcut is consumed, never reported.
        (ch("a"), NONE, "<none>"),
        (named(NamedKey::Enter), SHIFT, "<none>"),
        (named(NamedKey::Escape), NONE, "<none>"),
    ];
    for (key, mods, expected) in cases {
        for encoding in [LEGACY, KITTY] {
            assert_eq!(
                show(press_cmd(&key, mods, encoding)),
                expected,
                "cmd {key:?} {mods:?} flags {}",
                encoding.kitty_flags
            );
        }
    }
}

#[test]
fn mode_keys_are_the_same_with_the_flag_on_and_off() {
    let normal = InputMode::Normal;
    let search = InputMode::Search {
        query: String::new(),
        history_pos: None,
    };
    let cases = [
        (named(NamedKey::Escape), NONE, &normal, "<mode insert>"),
        (ch("i"), NONE, &normal, "<mode insert>"),
        (ch("v"), NONE, &normal, "<mode other>"),
        (named(NamedKey::Enter), SHIFT, &normal, "<none>"),
        (named(NamedKey::Enter), NONE, &normal, "<none>"),
        (ch("a"), ALT, &normal, "<none>"),
        (ch("."), CTRL, &normal, "<mode other>"),
        (named(NamedKey::Escape), NONE, &search, "<none>"),
        (named(NamedKey::Enter), SHIFT, &search, "<none>"),
        (
            named(NamedKey::Escape),
            NONE,
            &InputMode::QuitSave,
            "<mode insert>",
        ),
    ];
    for (key, mods, mode, expected) in cases {
        for encoding in [LEGACY, KITTY] {
            assert_eq!(
                show(press_in(&key, mods, mode, encoding)),
                expected,
                "{key:?} {mods:?} flags {}",
                encoding.kitty_flags
            );
        }
    }
}

#[test]
fn visual_mode_keys_are_the_same_with_the_flag_on_and_off() {
    for encoding in [LEGACY, KITTY] {
        assert_eq!(
            show(press_in(
                &named(NamedKey::Escape),
                NONE,
                &visual(false),
                encoding
            )),
            "<mode insert>"
        );
        assert_eq!(
            show(press_in(&ch("y"), NONE, &visual(true), encoding)),
            "<copy>"
        );
        assert_eq!(
            show(press_in(&ch("c"), CTRL, &visual(true), encoding)),
            "<copy>"
        );
        assert_eq!(
            show(press_in(
                &named(NamedKey::ArrowDown),
                SHIFT,
                &visual(false),
                encoding
            )),
            "<mode other>"
        );
    }
}

#[test]
fn ctrl_c_outside_insert_mode_reports_the_key_when_the_flag_is_on() {
    // Ctrl+C with no selection is forwarded to the program from every mode;
    // with the flag on it is forwarded as a key report like in Insert mode.
    for mode in [InputMode::Normal, visual(false)] {
        assert_eq!(show(press_in(&ch("c"), CTRL, &mode, LEGACY)), "\x03");
        assert_eq!(show(press_in(&ch("c"), CTRL, &mode, KITTY)), "ESC[99;5u");
    }
}

// ── passthrough ──────────────────────────────────────────────────────────────

#[test]
fn passthrough_reports_keys_mmterm_otherwise_keeps() {
    let cases = [
        (named(NamedKey::Enter), CTRL, "\n", "ESC[13;5u"),
        (named(NamedKey::Tab), CTRL, "\t", "ESC[9;5u"),
        (ch("w"), CTRL, "\x17", "ESC[119;5u"),
        (ch("t"), CTRL, "\x14", "ESC[116;5u"),
        (named(NamedKey::Enter), SHIFT, "\r", "ESC[13;2u"),
        (named(NamedKey::Tab), ALT, "ESC\t", "ESC[9;3u"),
        (named(NamedKey::Escape), NONE, "ESC", "ESC[27u"),
        (named(NamedKey::PageUp), SHIFT, "ESC[5~", "ESC[5;2~"),
        (ch("x"), NONE, "x", "x"),
    ];
    for (key, mods, legacy, kitty) in cases {
        assert_eq!(
            show(passthrough_action(&key, None, mods, LEGACY)),
            legacy,
            "legacy {key:?} {mods:?}"
        );
        assert_eq!(
            show(passthrough_action(&key, None, mods, KITTY)),
            kitty,
            "kitty {key:?} {mods:?}"
        );
    }
}

#[test]
fn keys_with_no_legacy_bytes_stay_unsent() {
    for encoding in [LEGACY, KITTY] {
        assert_eq!(
            show(passthrough_action(
                &named(NamedKey::Shift),
                None,
                SHIFT,
                encoding
            )),
            "<none>"
        );
        assert_eq!(
            show(press(&named(NamedKey::CapsLock), NONE, encoding)),
            "<none>"
        );
    }
}
