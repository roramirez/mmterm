use super::*;

const ACUTE: char = '\u{0301}';
const DIAERESIS: char = '\u{0308}';
const DOT_BELOW: char = '\u{0323}';
const VS16: char = '\u{FE0F}';
const ZWJ: char = '\u{200D}';

fn overlay(base: char, marks: &str) -> (char, String) {
    let (c, rest) = compose(base, marks);
    (c, rest.collect())
}

#[test]
fn intern_returns_the_same_id_for_the_same_text() {
    let a = intern("\u{0301}\u{0308}");
    let b = intern("\u{0301}\u{0308}");
    assert!(a.is_some());
    assert_eq!(a, b);
    assert_ne!(a, intern("\u{0308}\u{0301}"));
}

#[test]
fn intern_of_empty_text_is_none() {
    assert_eq!(intern(""), None);
}

#[test]
fn text_round_trips_through_the_id() {
    let id = intern("\u{0303}\u{0323}").expect("interned");
    assert_eq!(text(id), "\u{0303}\u{0323}");
}

#[test]
fn append_builds_the_sequence_in_order() {
    let one = append(None, ACUTE);
    let two = append(one, DIAERESIS);
    assert_eq!(one.map(text), Some("\u{0301}"));
    assert_eq!(two.map(text), Some("\u{0301}\u{0308}"));
}

#[test]
fn append_stops_at_the_per_cell_limit() {
    let mut id = None;
    for _ in 0..MAX_MARKS_PER_CELL + 5 {
        id = append(id, DOT_BELOW);
    }
    assert_eq!(
        id.map(|i| text(i).chars().count()),
        Some(MAX_MARKS_PER_CELL)
    );
}

#[test]
fn option_mark_id_is_two_bytes() {
    assert_eq!(std::mem::size_of::<Option<MarkId>>(), 2);
}

#[test]
fn compose_folds_a_mark_with_a_precomposed_form() {
    assert_eq!(overlay('e', "\u{0301}"), ('é', String::new()));
    assert_eq!(overlay('o', "\u{0301}"), ('ó', String::new()));
    assert_eq!(overlay('n', "\u{0303}"), ('ñ', String::new()));
}

#[test]
fn compose_folds_several_marks_when_each_step_composes() {
    // u + diaeresis → ü, ü + acute → ǘ
    assert_eq!(overlay('u', "\u{0308}\u{0301}"), ('ǘ', String::new()));
}

#[test]
fn compose_leaves_marks_without_a_precomposed_form_for_overlay() {
    assert_eq!(overlay('x', "\u{0301}"), ('x', "\u{0301}".to_string()));
    // q has no precomposed acute; the diaeresis after it stays separate too.
    assert_eq!(
        overlay('q', "\u{0301}\u{0308}"),
        ('q', "\u{0301}\u{0308}".to_string())
    );
}

#[test]
fn compose_does_not_fold_a_mark_past_one_that_stays_separate() {
    // x + acute does not compose, so the later mark is not tried against x.
    let (c, rest) = overlay('e', "\u{0327}\u{0301}");
    // e + cedilla → ȩ, ȩ + acute has no precomposed form.
    assert_eq!(c, 'ȩ');
    assert_eq!(rest, "\u{0301}");
}

#[test]
fn compose_skips_invisible_marks() {
    let marks: String = [VS16, ZWJ].iter().collect();
    assert_eq!(overlay('❤', &marks), ('❤', String::new()));
}

#[test]
fn display_char_is_the_base_without_marks() {
    assert_eq!(display_char('e', None), 'e');
}

#[test]
fn display_char_is_the_precomposed_form_when_there_is_one() {
    assert_eq!(display_char('e', append(None, ACUTE)), 'é');
    assert_eq!(display_char('x', append(None, ACUTE)), 'x');
}
