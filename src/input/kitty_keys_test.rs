use winit::keyboard::{Key, NamedKey, SmolStr};

use super::*;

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
const ALT_SHIFT: KeyMods = KeyMods { shift: true, ..ALT };
const CTRL_ALT: KeyMods = KeyMods { alt: true, ..CTRL };
const CTRL_ALT_SHIFT: KeyMods = KeyMods {
    shift: true,
    ..CTRL_ALT
};

fn ch(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

/// Encode with no base key and normal cursor keys, as readable text.
fn enc(key: &Key, mods: KeyMods) -> String {
    show(encode(key, None, mods, false))
}

fn show(bytes: Option<Vec<u8>>) -> String {
    match bytes {
        Some(b) => String::from_utf8_lossy(&b).replace('\x1b', "ESC"),
        None => "<none>".to_string(),
    }
}

fn check(cases: &[(Key, KeyMods, &str)]) {
    for (key, mods, expected) in cases {
        assert_eq!(enc(key, *mods), *expected, "key {key:?} with {mods:?}");
    }
}

#[test]
fn modifier_parameter_is_one_plus_bitmask() {
    let cases = [
        (NONE, 1),
        (SHIFT, 2),
        (ALT, 3),
        (ALT_SHIFT, 4),
        (CTRL, 5),
        (CTRL_SHIFT, 6),
        (CTRL_ALT, 7),
        (CTRL_ALT_SHIFT, 8),
    ];
    for (mods, expected) in cases {
        assert_eq!(mods.param(), expected, "{mods:?}");
    }
}

#[test]
fn enter_alone_is_legacy_and_modified_is_csi_u() {
    let enter = named(NamedKey::Enter);
    check(&[
        (enter.clone(), NONE, "\r"),
        (enter.clone(), SHIFT, "ESC[13;2u"),
        (enter.clone(), ALT, "ESC[13;3u"),
        (enter.clone(), ALT_SHIFT, "ESC[13;4u"),
        (enter.clone(), CTRL, "ESC[13;5u"),
        (enter.clone(), CTRL_SHIFT, "ESC[13;6u"),
        (enter.clone(), CTRL_ALT, "ESC[13;7u"),
        (enter, CTRL_ALT_SHIFT, "ESC[13;8u"),
    ]);
}

#[test]
fn tab_alone_is_legacy_and_modified_is_csi_u() {
    let tab = named(NamedKey::Tab);
    check(&[
        (tab.clone(), NONE, "\t"),
        (tab.clone(), SHIFT, "ESC[9;2u"),
        (tab.clone(), ALT, "ESC[9;3u"),
        (tab.clone(), CTRL, "ESC[9;5u"),
        (tab, CTRL_SHIFT, "ESC[9;6u"),
    ]);
}

#[test]
fn ctrl_i_and_ctrl_m_differ_from_tab_and_enter() {
    check(&[
        (ch("i"), CTRL, "ESC[105;5u"),
        (ch("m"), CTRL, "ESC[109;5u"),
        (ch("I"), CTRL_SHIFT, "ESC[105;6u"),
    ]);
    assert_ne!(enc(&ch("i"), CTRL), enc(&named(NamedKey::Tab), NONE));
    assert_ne!(enc(&ch("m"), CTRL), enc(&named(NamedKey::Enter), NONE));
}

#[test]
fn backspace_alone_is_legacy_and_modified_is_csi_u() {
    let bs = named(NamedKey::Backspace);
    check(&[
        (bs.clone(), NONE, "\x7f"),
        (bs.clone(), SHIFT, "ESC[127;2u"),
        (bs.clone(), ALT, "ESC[127;3u"),
        (bs.clone(), CTRL, "ESC[127;5u"),
        (bs, CTRL_ALT, "ESC[127;7u"),
    ]);
}

#[test]
fn escape_is_never_a_bare_esc_byte() {
    let esc = named(NamedKey::Escape);
    check(&[
        (esc.clone(), NONE, "ESC[27u"),
        (esc.clone(), SHIFT, "ESC[27;2u"),
        (esc.clone(), ALT, "ESC[27;3u"),
        (esc, CTRL, "ESC[27;5u"),
    ]);
}

#[test]
fn ctrl_bracket_differs_from_escape() {
    check(&[(ch("["), CTRL, "ESC[91;5u")]);
    assert_ne!(enc(&ch("["), CTRL), enc(&named(NamedKey::Escape), NONE));
}

#[test]
fn plain_and_shifted_text_is_sent_as_text() {
    check(&[
        (ch("a"), NONE, "a"),
        (ch("A"), SHIFT, "A"),
        (ch("1"), NONE, "1"),
        (ch("!"), SHIFT, "!"),
        (ch("ñ"), NONE, "ñ"),
        (ch("€"), NONE, "€"),
        (named(NamedKey::Space), NONE, " "),
        (named(NamedKey::Space), SHIFT, " "),
    ]);
}

#[test]
fn ctrl_letters_use_the_lowercase_key_code() {
    check(&[
        (ch("a"), CTRL, "ESC[97;5u"),
        (ch("c"), CTRL, "ESC[99;5u"),
        (ch("d"), CTRL, "ESC[100;5u"),
        (ch("z"), CTRL, "ESC[122;5u"),
        (ch("A"), CTRL_SHIFT, "ESC[97;6u"),
        (ch("Z"), CTRL_SHIFT, "ESC[122;6u"),
        (ch("a"), CTRL_ALT, "ESC[97;7u"),
        (ch("A"), CTRL_ALT_SHIFT, "ESC[97;8u"),
    ]);
}

#[test]
fn alt_letters_use_the_lowercase_key_code() {
    check(&[
        (ch("a"), ALT, "ESC[97;3u"),
        (ch("b"), ALT, "ESC[98;3u"),
        (ch("f"), ALT, "ESC[102;3u"),
        (ch("A"), ALT_SHIFT, "ESC[97;4u"),
        (ch("ñ"), ALT, "ESC[241;3u"),
        (ch("Ñ"), ALT_SHIFT, "ESC[241;4u"),
    ]);
}

#[test]
fn ctrl_and_alt_with_digits_punctuation_and_space() {
    check(&[
        (ch("1"), CTRL, "ESC[49;5u"),
        (ch("/"), CTRL, "ESC[47;5u"),
        (ch("]"), CTRL, "ESC[93;5u"),
        (ch("."), ALT, "ESC[46;3u"),
        (named(NamedKey::Space), CTRL, "ESC[32;5u"),
        (named(NamedKey::Space), ALT, "ESC[32;3u"),
        (named(NamedKey::Space), CTRL_SHIFT, "ESC[32;6u"),
    ]);
}

#[test]
fn control_characters_reported_by_the_platform_map_back_to_their_key() {
    check(&[
        (ch("\x01"), CTRL, "ESC[97;5u"),
        (ch("\x09"), CTRL, "ESC[105;5u"),
        (ch("\x0d"), CTRL, "ESC[109;5u"),
        (ch("\x1a"), CTRL, "ESC[122;5u"),
        (ch("\x1b"), CTRL, "ESC[91;5u"),
        (ch("\x1c"), CTRL, "ESC[92;5u"),
        (ch("\x1f"), CTRL, "ESC[95;5u"),
        (ch("\x00"), CTRL, "ESC[32;5u"),
        (ch("\x01"), CTRL_SHIFT, "ESC[97;6u"),
    ]);
}

#[test]
fn control_character_without_ctrl_has_no_key_code() {
    assert_eq!(enc(&ch("\x01"), ALT), "<none>");
    assert_eq!(enc(&ch("\x7f"), CTRL), "<none>");
}

#[test]
fn base_key_gives_the_unshifted_key_code() {
    let cases = [
        (ch("!"), ch("1"), CTRL_SHIFT, "ESC[49;6u"),
        (ch("?"), ch("/"), ALT_SHIFT, "ESC[47;4u"),
        (ch("A"), ch("a"), CTRL_SHIFT, "ESC[97;6u"),
        // Ctrl reported as a control character, base key as the letter.
        (ch("\x03"), ch("c"), CTRL, "ESC[99;5u"),
        (ch(" "), named(NamedKey::Space), CTRL, "ESC[32;5u"),
    ];
    for (key, base, mods, expected) in cases {
        assert_eq!(
            show(encode(&key, Some(&base), mods, false)),
            expected,
            "key {key:?} base {base:?}"
        );
    }
}

#[test]
fn base_key_is_ignored_for_plain_text() {
    assert_eq!(show(encode(&ch("!"), Some(&ch("1")), SHIFT, false)), "!");
}

#[test]
fn unusable_base_key_falls_back_to_the_typed_character() {
    let dead = Key::Dead(None);
    assert_eq!(
        show(encode(&ch("a"), Some(&dead), CTRL, false)),
        "ESC[97;5u"
    );
    assert_eq!(
        show(encode(&ch("a"), Some(&ch("ab")), CTRL, false)),
        "ESC[97;5u"
    );
}

#[test]
fn composed_multi_character_text_with_modifiers_is_not_encoded() {
    assert_eq!(enc(&ch("ab"), CTRL), "<none>");
    assert_eq!(enc(&ch("ab"), ALT), "<none>");
    assert_eq!(enc(&ch("ab"), NONE), "ab");
}

#[test]
fn arrows_home_end_plain_are_legacy() {
    check(&[
        (named(NamedKey::ArrowUp), NONE, "ESC[A"),
        (named(NamedKey::ArrowDown), NONE, "ESC[B"),
        (named(NamedKey::ArrowRight), NONE, "ESC[C"),
        (named(NamedKey::ArrowLeft), NONE, "ESC[D"),
        (named(NamedKey::Home), NONE, "ESC[H"),
        (named(NamedKey::End), NONE, "ESC[F"),
    ]);
}

#[test]
fn arrows_home_end_plain_use_ss3_with_application_cursor_keys() {
    let cases = [
        (NamedKey::ArrowUp, "ESCOA"),
        (NamedKey::ArrowDown, "ESCOB"),
        (NamedKey::ArrowRight, "ESCOC"),
        (NamedKey::ArrowLeft, "ESCOD"),
        (NamedKey::Home, "ESCOH"),
        (NamedKey::End, "ESCOF"),
    ];
    for (key, expected) in cases {
        assert_eq!(
            show(encode(&named(key), None, NONE, true)),
            expected,
            "{key:?}"
        );
    }
}

#[test]
fn arrows_home_end_with_modifiers_use_csi_1_form() {
    check(&[
        (named(NamedKey::ArrowUp), SHIFT, "ESC[1;2A"),
        (named(NamedKey::ArrowDown), ALT, "ESC[1;3B"),
        (named(NamedKey::ArrowRight), ALT_SHIFT, "ESC[1;4C"),
        (named(NamedKey::ArrowLeft), CTRL, "ESC[1;5D"),
        (named(NamedKey::ArrowLeft), ALT, "ESC[1;3D"),
        (named(NamedKey::ArrowUp), CTRL_SHIFT, "ESC[1;6A"),
        (named(NamedKey::ArrowUp), CTRL_ALT, "ESC[1;7A"),
        (named(NamedKey::ArrowUp), CTRL_ALT_SHIFT, "ESC[1;8A"),
        (named(NamedKey::Home), SHIFT, "ESC[1;2H"),
        (named(NamedKey::End), CTRL, "ESC[1;5F"),
    ]);
}

#[test]
fn modified_cursor_keys_ignore_application_cursor_keys() {
    assert_eq!(
        show(encode(&named(NamedKey::ArrowLeft), None, CTRL, true)),
        "ESC[1;5D"
    );
    assert_eq!(
        show(encode(&named(NamedKey::Home), None, SHIFT, true)),
        "ESC[1;2H"
    );
}

#[test]
fn tilde_keys() {
    check(&[
        (named(NamedKey::Insert), NONE, "ESC[2~"),
        (named(NamedKey::Delete), NONE, "ESC[3~"),
        (named(NamedKey::PageUp), NONE, "ESC[5~"),
        (named(NamedKey::PageDown), NONE, "ESC[6~"),
        (named(NamedKey::Insert), SHIFT, "ESC[2;2~"),
        (named(NamedKey::Delete), SHIFT, "ESC[3;2~"),
        (named(NamedKey::Delete), CTRL, "ESC[3;5~"),
        (named(NamedKey::Delete), ALT, "ESC[3;3~"),
        (named(NamedKey::PageUp), ALT, "ESC[5;3~"),
        (named(NamedKey::PageDown), CTRL_ALT, "ESC[6;7~"),
    ]);
}

#[test]
fn function_keys_plain_are_legacy() {
    check(&[
        (named(NamedKey::F1), NONE, "ESCOP"),
        (named(NamedKey::F2), NONE, "ESCOQ"),
        (named(NamedKey::F3), NONE, "ESCOR"),
        (named(NamedKey::F4), NONE, "ESCOS"),
        (named(NamedKey::F5), NONE, "ESC[15~"),
        (named(NamedKey::F6), NONE, "ESC[17~"),
        (named(NamedKey::F7), NONE, "ESC[18~"),
        (named(NamedKey::F8), NONE, "ESC[19~"),
        (named(NamedKey::F9), NONE, "ESC[20~"),
        (named(NamedKey::F10), NONE, "ESC[21~"),
        (named(NamedKey::F11), NONE, "ESC[23~"),
        (named(NamedKey::F12), NONE, "ESC[24~"),
    ]);
}

#[test]
fn function_keys_with_modifiers() {
    check(&[
        (named(NamedKey::F1), SHIFT, "ESC[1;2P"),
        (named(NamedKey::F2), ALT, "ESC[1;3Q"),
        // Never `CSI 1 ; mods R`: that is a cursor position report.
        (named(NamedKey::F3), SHIFT, "ESC[13;2~"),
        (named(NamedKey::F3), CTRL, "ESC[13;5~"),
        (named(NamedKey::F4), CTRL, "ESC[1;5S"),
        (named(NamedKey::F5), SHIFT, "ESC[15;2~"),
        (named(NamedKey::F5), CTRL, "ESC[15;5~"),
        (named(NamedKey::F12), CTRL_ALT_SHIFT, "ESC[24;8~"),
    ]);
}

#[test]
fn f1_to_f4_do_not_depend_on_application_cursor_keys() {
    for app in [false, true] {
        assert_eq!(show(encode(&named(NamedKey::F1), None, NONE, app)), "ESCOP");
        assert_eq!(show(encode(&named(NamedKey::F4), None, NONE, app)), "ESCOS");
    }
}

#[test]
fn unknown_keys_are_not_encoded() {
    assert_eq!(enc(&named(NamedKey::F13), NONE), "<none>");
    assert_eq!(enc(&named(NamedKey::CapsLock), NONE), "<none>");
    assert_eq!(enc(&named(NamedKey::Shift), SHIFT), "<none>");
    assert_eq!(enc(&named(NamedKey::Control), CTRL), "<none>");
    assert_eq!(enc(&Key::Dead(None), NONE), "<none>");
}
