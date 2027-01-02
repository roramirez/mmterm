use std::path::Path;

use super::{DropTarget, drop_target, drop_text, quote_path, shell_quote_bytes};
use crate::input::{InputMode, VisualKind};

fn shell_quote(s: &str) -> String {
    shell_quote_bytes(s.as_bytes())
}

// ── shell_quote ──────────────────────────────────────────────────────────────

#[test]
fn plain_path_is_unchanged() {
    assert_eq!(
        shell_quote("/Users/me/code/file.txt"),
        "/Users/me/code/file.txt"
    );
}

#[test]
fn every_safe_character_is_unchanged() {
    let s = "AZaz09_./-+,:@%=";
    assert_eq!(shell_quote(s), s);
}

#[test]
fn spaces_are_single_quoted() {
    assert_eq!(
        shell_quote("/tmp/My File (1).txt"),
        "'/tmp/My File (1).txt'"
    );
}

#[test]
fn single_quote_is_escaped() {
    assert_eq!(shell_quote("/tmp/it's.txt"), r"'/tmp/it'\''s.txt'");
}

#[test]
fn only_a_single_quote() {
    assert_eq!(shell_quote("'"), r"''\'''");
}

#[test]
fn dollar_is_quoted() {
    assert_eq!(shell_quote("/tmp/$HOME"), "'/tmp/$HOME'");
    assert_eq!(shell_quote("/tmp/$(reboot)"), "'/tmp/$(reboot)'");
}

#[test]
fn backticks_are_quoted() {
    assert_eq!(shell_quote("/tmp/`id`"), "'/tmp/`id`'");
}

#[test]
fn semicolon_and_ampersand_are_quoted() {
    assert_eq!(shell_quote("/tmp/a;b"), "'/tmp/a;b'");
    assert_eq!(shell_quote("/tmp/a&b"), "'/tmp/a&b'");
    assert_eq!(shell_quote("/tmp/a|b>c<d"), "'/tmp/a|b>c<d'");
}

#[test]
fn other_shell_metacharacters_are_quoted() {
    for s in ["~", "a*b", "a?b", "[x]", "{a,b}", "a#b", "a!b", "a\"b"] {
        assert_eq!(shell_quote(s), format!("'{s}'"), "{s}");
    }
}

#[test]
fn backslash_stays_literal_inside_single_quotes() {
    assert_eq!(shell_quote(r"/tmp/a\b"), r"'/tmp/a\b'");
}

#[test]
fn unicode_is_single_quoted_verbatim() {
    assert_eq!(shell_quote("/tmp/año/日本語 🎉"), "'/tmp/año/日本語 🎉'");
}

#[test]
fn empty_string_is_an_empty_word() {
    assert_eq!(shell_quote(""), "''");
}

#[test]
fn newline_uses_ansi_c_quoting_and_is_never_raw() {
    let q = shell_quote("/tmp/a\nrm -rf x");
    assert_eq!(q, r"$'/tmp/a\nrm -rf x'");
    assert!(!q.contains('\n'));
}

#[test]
fn control_characters_are_escaped() {
    assert_eq!(shell_quote("a\tb"), r"$'a\tb'");
    assert_eq!(shell_quote("a\rb"), r"$'a\rb'");
    assert_eq!(shell_quote("a\x1b[201~b"), r"$'a\x1B[201~b'");
    assert_eq!(shell_quote("a\x7fb"), r"$'a\x7Fb'");
    assert_eq!(shell_quote("a\0b"), r"$'a\x00b'");
    // C1 control (U+0085) is written as its UTF-8 bytes.
    assert_eq!(shell_quote("a\u{85}b"), r"$'a\xC2\x85b'");
}

#[test]
fn ansi_c_quoting_escapes_quote_and_backslash() {
    assert_eq!(shell_quote("it's\n\\"), r"$'it\'s\n\\'");
}

#[test]
fn no_quoted_form_contains_a_control_byte() {
    for b in (0u8..0x20).chain([0x7f]) {
        let s = format!("a{}b", b as char);
        let q = shell_quote(&s);
        assert!(!q.chars().any(char::is_control), "byte {b:#x}: {q:?}");
    }
}

#[test]
fn invalid_utf8_is_hex_escaped() {
    assert_eq!(shell_quote_bytes(b"/tmp/\xff\xfe x"), r"$'/tmp/\xFF\xFE x'");
    assert_eq!(shell_quote_bytes(b"caf\xc3\xa9\xff"), r"$'café\xFF'");
}

// ── quote_path / drop_text ───────────────────────────────────────────────────

#[test]
fn quote_path_quotes_like_shell_quote() {
    assert_eq!(
        quote_path(Path::new("/tmp/a b")).as_deref(),
        Some("'/tmp/a b'")
    );
    assert_eq!(quote_path(Path::new("/tmp/ab")).as_deref(), Some("/tmp/ab"));
}

#[test]
fn empty_path_is_skipped() {
    assert_eq!(quote_path(Path::new("")), None);
    assert_eq!(drop_text(Path::new("")), None);
}

#[cfg(unix)]
#[test]
fn non_utf8_path_keeps_its_bytes() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let p = Path::new(OsStr::from_bytes(b"/tmp/\xe9t\xe9"));
    assert_eq!(quote_path(p).as_deref(), Some(r"$'/tmp/\xE9t\xE9'"));
}

#[test]
fn drop_text_appends_one_space() {
    assert_eq!(drop_text(Path::new("/tmp/ab")).as_deref(), Some("/tmp/ab "));
    assert_eq!(
        drop_text(Path::new("/tmp/a b")).as_deref(),
        Some("'/tmp/a b' ")
    );
}

#[test]
fn several_drops_make_space_separated_words() {
    let typed: String = ["/tmp/one", "/tmp/two words", "/tmp/three"]
        .iter()
        .filter_map(|p| drop_text(Path::new(p)))
        .collect();
    assert_eq!(typed, "/tmp/one '/tmp/two words' /tmp/three ");
}

// ── drop_target ──────────────────────────────────────────────────────────────

fn visual() -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: true,
        kind: VisualKind::Char,
    }
}

#[test]
fn insert_mode_goes_to_the_active_pane_without_a_pointer() {
    assert_eq!(
        drop_target(false, &InputMode::Insert, false, None, 3),
        DropTarget::Pane {
            pane: 3,
            enter_insert: false
        }
    );
}

#[test]
fn pane_under_the_pointer_wins_over_the_active_pane() {
    assert_eq!(
        drop_target(false, &InputMode::Insert, false, Some(7), 3),
        DropTarget::Pane {
            pane: 7,
            enter_insert: false
        }
    );
}

#[test]
fn zoomed_tab_always_uses_the_active_pane() {
    assert_eq!(
        drop_target(false, &InputMode::Insert, true, Some(7), 3),
        DropTarget::Pane {
            pane: 3,
            enter_insert: false
        }
    );
}

#[test]
fn normal_and_visual_switch_to_insert() {
    for mode in [InputMode::Normal, visual()] {
        assert_eq!(
            drop_target(false, &mode, false, Some(2), 1),
            DropTarget::Pane {
                pane: 2,
                enter_insert: true
            },
            "{mode:?}"
        );
    }
}

#[test]
fn blocked_is_ignored_in_every_mode() {
    for mode in [InputMode::Insert, InputMode::Normal, visual()] {
        assert_eq!(
            drop_target(true, &mode, false, Some(2), 1),
            DropTarget::Ignore,
            "{mode:?}"
        );
    }
}

#[test]
fn prompt_and_dialog_modes_are_ignored_even_when_not_blocked() {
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
    ];
    for mode in modes {
        assert_eq!(
            drop_target(false, &mode, false, Some(2), 1),
            DropTarget::Ignore,
            "{mode:?}"
        );
    }
}
