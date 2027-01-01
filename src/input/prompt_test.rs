use winit::keyboard::{Key, NamedKey};

use super::{edited_text, typed_text};

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

// ── typed_text ────────────────────────────────────────────────────────────

#[test]
fn the_space_bar_types_a_space() {
    assert_eq!(typed_text(&named(NamedKey::Space)), Some(" "));
}

#[test]
fn a_character_key_types_itself() {
    assert_eq!(typed_text(&ch("t")), Some("t"));
    assert_eq!(typed_text(&ch("ñ")), Some("ñ"));
}

#[test]
fn a_character_key_carrying_a_space_types_it() {
    assert_eq!(typed_text(&ch(" ")), Some(" "));
}

#[test]
fn other_named_keys_type_nothing() {
    for k in [
        NamedKey::Tab,
        NamedKey::Enter,
        NamedKey::Escape,
        NamedKey::Backspace,
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::F1,
    ] {
        assert_eq!(typed_text(&named(k)), None, "{k:?}");
    }
}

// ── edited_text ───────────────────────────────────────────────────────────

#[test]
fn typing_appends_to_the_prompt() {
    assert_eq!(edited_text("fo", &ch("o")).as_deref(), Some("foo"));
}

#[test]
fn the_space_bar_appends_a_space_to_the_prompt() {
    assert_eq!(
        edited_text("foo", &named(NamedKey::Space)).as_deref(),
        Some("foo ")
    );
}

#[test]
fn a_query_with_a_space_can_be_typed_key_by_key() {
    let keys = [
        ch("f"),
        ch("o"),
        ch("o"),
        named(NamedKey::Space),
        ch("b"),
        ch("a"),
        ch("r"),
    ];
    let mut query = String::new();
    for key in &keys {
        query = edited_text(&query, key).expect("every key edits the query");
    }
    assert_eq!(query, "foo bar");
}

#[test]
fn backspace_removes_the_last_character() {
    assert_eq!(
        edited_text("foo ", &named(NamedKey::Backspace)).as_deref(),
        Some("foo")
    );
    assert_eq!(
        edited_text("añ", &named(NamedKey::Backspace)).as_deref(),
        Some("a")
    );
}

#[test]
fn backspace_on_an_empty_prompt_keeps_it_empty() {
    assert_eq!(
        edited_text("", &named(NamedKey::Backspace)).as_deref(),
        Some("")
    );
}

#[test]
fn keys_that_do_not_edit_leave_the_prompt_alone() {
    for k in [
        NamedKey::Tab,
        NamedKey::Enter,
        NamedKey::Escape,
        NamedKey::ArrowLeft,
    ] {
        assert_eq!(edited_text("foo", &named(k)), None, "{k:?}");
    }
}
