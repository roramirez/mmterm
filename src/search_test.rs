use super::*;
use crate::terminal::grid::{Color, Grid, GridColors};

fn make_grid(cols: usize, rows: usize) -> Grid {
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
        1000,
    )
}

#[test]
fn empty_query_returns_empty() {
    let g = make_grid(10, 5);
    assert!(compute_search_matches(&g, "", SearchCase::Sensitive).is_empty());
}

#[test]
fn invalid_regex_returns_empty() {
    let g = make_grid(10, 5);
    assert!(compute_search_matches(&g, "[invalid", SearchCase::Sensitive).is_empty());
}

#[test]
fn finds_match_in_live_grid() {
    let mut g = make_grid(10, 3);
    for c in "hello".chars() {
        g.write_char(c);
    }
    let matches = compute_search_matches(&g, "hello", SearchCase::Sensitive);
    assert_eq!(matches.len(), 1);
    let sb_len = g.scrollback.len();
    assert_eq!(matches[0].0, sb_len); // first live row
    assert_eq!(matches[0].1, 0);
    assert_eq!(matches[0].2, 5);
}

#[test]
fn finds_match_in_scrollback() {
    // 10-col, 2-row grid: writing 21+ chars pushes the first row into scrollback.
    let mut g = make_grid(10, 2);
    for c in "hello     ".chars() {
        g.write_char(c);
    }
    // Fill the second row and trigger one scroll_up (21 chars total)
    for c in "           ".chars() {
        g.write_char(c);
    }
    assert!(!g.scrollback.is_empty());
    let matches = compute_search_matches(&g, "hello", SearchCase::Sensitive);
    assert!(!matches.is_empty());
    assert_eq!(matches[0].0, 0); // scrollback row 0
    assert_eq!(matches[0].1, 0);
}

#[test]
fn no_match_returns_empty() {
    let mut g = make_grid(10, 3);
    g.write_char('a');
    assert!(compute_search_matches(&g, "xyz", SearchCase::Sensitive).is_empty());
}

#[test]
fn multiple_matches_same_row() {
    let mut g = make_grid(20, 3);
    for c in "ab_ab_ab            ".chars() {
        g.write_char(c);
    }
    let matches = compute_search_matches(&g, "ab", SearchCase::Sensitive);
    assert_eq!(matches.len(), 3);
}

#[test]
fn regex_pattern_works() {
    let mut g = make_grid(20, 3);
    for c in "foo123bar           ".chars() {
        g.write_char(c);
    }
    let matches = compute_search_matches(&g, r"\d+", SearchCase::Sensitive);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].1, 3); // col 3
    assert_eq!(matches[0].2, 3); // len 3
}

#[test]
fn case_sensitive_misses_differing_case() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    // Case-sensitive: only the exact lowercase "hello" matches.
    assert_eq!(
        compute_search_matches(&g, "hello", SearchCase::Sensitive).len(),
        1
    );
}

#[test]
fn case_insensitive_matches_all_cases() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    // Case-insensitive: all three variants match.
    assert_eq!(
        compute_search_matches(&g, "hello", SearchCase::Insensitive).len(),
        3
    );
}

#[test]
fn smart_case_ignores_case_for_a_lowercase_query() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    assert_eq!(
        compute_search_matches(&g, "hello", SearchCase::Smart).len(),
        3
    );
}

#[test]
fn smart_case_matches_exactly_when_the_query_has_an_uppercase_letter() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    let matches = compute_search_matches(&g, "Hello", SearchCase::Smart);
    assert_eq!(matches, vec![(0, 0, 5)]);
    assert_eq!(
        compute_search_matches(&g, "HELLO", SearchCase::Smart).len(),
        1
    );
}

#[test]
fn smart_case_is_not_made_sensitive_by_an_uppercase_escape() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    // `\S` is a class, not a literal letter: the search still ignores case.
    assert_eq!(
        compute_search_matches(&g, r"\Shello", SearchCase::Smart).len(),
        0
    );
    assert_eq!(
        compute_search_matches(&g, r"\bhello\B", SearchCase::Smart).len(),
        0
    );
    assert_eq!(
        compute_search_matches(&g, r"\Sello", SearchCase::Smart).len(),
        3
    );
    assert_eq!(
        compute_search_matches(&g, r"\Sello", SearchCase::Sensitive).len(),
        2
    );
}

#[test]
fn inline_flags_override_the_mode() {
    let mut g = make_grid(20, 3);
    for c in "Hello hello HELLO   ".chars() {
        g.write_char(c);
    }
    // The uppercase letter makes smart case exact, then `(?i)` relaxes it.
    assert_eq!(
        compute_search_matches(&g, "(?i)Hello", SearchCase::Smart).len(),
        3
    );
    assert_eq!(
        compute_search_matches(&g, "(?i)hello", SearchCase::Sensitive).len(),
        3
    );
    // `(?-i)` forces an exact match even when the mode ignores case.
    assert_eq!(
        compute_search_matches(&g, "(?-i)hello", SearchCase::Smart).len(),
        1
    );
    assert_eq!(
        compute_search_matches(&g, "(?-i)hello", SearchCase::Insensitive).len(),
        1
    );
}

#[test]
fn smart_case_uses_unicode_case() {
    let mut g = make_grid(20, 3);
    for c in "Ñandú ñandú ÑANDÚ   ".chars() {
        g.write_char(c);
    }
    assert_eq!(
        compute_search_matches(&g, "ñandú", SearchCase::Smart).len(),
        3
    );
    assert_eq!(
        compute_search_matches(&g, "Ñandú", SearchCase::Smart).len(),
        1
    );
}

#[test]
fn uppercase_detection_on_plain_text() {
    assert!(!query_has_uppercase(""));
    assert!(!query_has_uppercase("foo"));
    assert!(!query_has_uppercase("foo bar 123 .*+?"));
    assert!(query_has_uppercase("Foo"));
    assert!(query_has_uppercase("fooBar"));
    assert!(query_has_uppercase("foO"));
}

#[test]
fn uppercase_detection_is_unicode_aware() {
    assert!(!query_has_uppercase("ñandú"));
    assert!(query_has_uppercase("Ñandú"));
    assert!(query_has_uppercase("straße Ä"));
    assert!(query_has_uppercase("Σ"));
    // Letters without case are not uppercase.
    assert!(!query_has_uppercase("日本語"));
}

#[test]
fn uppercase_detection_ignores_class_and_assertion_escapes() {
    for q in [
        r"\W+foo",
        r"\Wfoo\S",
        r"\D\d",
        r"foo\B",
        r"\Afoo\z",
        r"[\W\S]foo",
        r"foo\",
    ] {
        assert!(!query_has_uppercase(q), "{q}");
    }
}

#[test]
fn uppercase_detection_ignores_unicode_class_escapes() {
    for q in [
        r"\pL",
        r"\PL",
        r"\pLfoo",
        r"\p{Greek}",
        r"\P{Lu}foo",
        r"\p{Lu",
    ] {
        assert!(!query_has_uppercase(q), "{q}");
    }
    // The text after the class is still inspected.
    assert!(query_has_uppercase(r"\pLFoo"));
    assert!(query_has_uppercase(r"\p{Greek}Foo"));
}

#[test]
fn uppercase_detection_ignores_code_point_escapes() {
    for q in [
        r"\x41",
        r"\x4A",
        r"\x{4A}",
        r"\u00C9",
        r"\u{C9}",
        r"\U0000004A",
        r"\x4",
        r"\xAg",
    ] {
        assert!(!query_has_uppercase(q), "{q}");
    }
    // Only the hex digits belong to the escape.
    assert!(query_has_uppercase(r"\x41B"));
    assert!(query_has_uppercase(r"\x{41}B"));
    assert!(query_has_uppercase(r"\u0041G"));
}

#[test]
fn uppercase_detection_sees_a_letter_after_an_escaped_backslash() {
    // `\\` is a literal backslash, so the `F` that follows is literal text.
    assert!(query_has_uppercase(r"\\Foo"));
    assert!(!query_has_uppercase(r"\\foo"));
    // Three backslashes: a literal backslash, then the class `\W`.
    assert!(!query_has_uppercase(r"\\\Wfoo"));
    // Escaped punctuation does not hide what follows.
    assert!(query_has_uppercase(r"\.Foo"));
}

#[test]
fn uppercase_detection_counts_character_classes() {
    assert!(query_has_uppercase("[A-Z]"));
    assert!(query_has_uppercase("[a-zA-Z]+"));
    assert!(query_has_uppercase("[^X]"));
    assert!(!query_has_uppercase("[a-z]"));
    assert!(!query_has_uppercase("[[:upper:]]"));
    // Inside a class `(?` is literal, so the letter after it counts.
    assert!(query_has_uppercase("[(?A]"));
}

#[test]
fn uppercase_detection_ignores_flags_and_group_names() {
    for q in [
        "(?i)foo",
        "(?U)foo",
        "(?sU:foo)",
        "(?-U)foo",
        "(?P<Name>foo)",
        "(?<Name>foo)",
        "(?:foo)",
        "(?",
    ] {
        assert!(!query_has_uppercase(q), "{q}");
    }
    // The body of the group is still inspected.
    assert!(query_has_uppercase("(?i)Foo"));
    assert!(query_has_uppercase("(?P<name>Foo)"));
    assert!(query_has_uppercase("(?:Foo)"));
    assert!(query_has_uppercase("(Foo)"));
}

#[test]
fn smart_is_the_default_case_mode() {
    assert_eq!(SearchCase::default(), SearchCase::Smart);
}

#[test]
fn case_mode_cycles_smart_sensitive_insensitive() {
    assert_eq!(SearchCase::Smart.next(), SearchCase::Sensitive);
    assert_eq!(SearchCase::Sensitive.next(), SearchCase::Insensitive);
    assert_eq!(SearchCase::Insensitive.next(), SearchCase::Smart);
}

#[test]
fn ignores_case_per_mode() {
    assert!(SearchCase::Smart.ignores_case("foo"));
    assert!(!SearchCase::Smart.ignores_case("Foo"));
    assert!(SearchCase::Smart.ignores_case(r"\Wfoo"));
    assert!(!SearchCase::Sensitive.ignores_case("foo"));
    assert!(!SearchCase::Sensitive.ignores_case("Foo"));
    assert!(SearchCase::Insensitive.ignores_case("foo"));
    assert!(SearchCase::Insensitive.ignores_case("Foo"));
}

#[test]
fn only_non_default_modes_show_an_indicator() {
    assert_eq!(SearchCase::Smart.indicator(), "");
    assert_eq!(SearchCase::Sensitive.indicator(), "[Aa]");
    assert_eq!(SearchCase::Insensitive.indicator(), "[i]");
}

#[test]
fn scroll_offset_live_row_returns_zero() {
    assert_eq!(compute_scroll_offset(10, 10, 24), 0);
    assert_eq!(compute_scroll_offset(15, 10, 24), 0);
}

#[test]
fn scroll_offset_top_of_scrollback_clamps_to_sb_len() {
    // abs_row=0, sb_len=100, grid_rows=24 → (100+12-0).min(100) = 100
    let offset = compute_scroll_offset(0, 100, 24);
    assert_eq!(offset, 100);
}

#[test]
fn scroll_offset_does_not_exceed_sb_len() {
    let offset = compute_scroll_offset(0, 5, 24);
    assert!(offset <= 5);
}

#[test]
fn scroll_offset_mid_scrollback() {
    // abs_row=50, sb_len=100, grid_rows=24 → (100+12-50).min(100) = 62
    let offset = compute_scroll_offset(50, 100, 24);
    assert_eq!(offset, 62);
}

#[test]
fn scroll_offset_exact_boundary() {
    // abs_row == sb_len → live row → 0
    assert_eq!(compute_scroll_offset(50, 50, 24), 0);
}

// ── extract_match_text ────────────────────────────────────────────────────────

#[test]
fn extract_from_live_grid() {
    let mut g = make_grid(10, 3);
    for c in "hello".chars() {
        g.write_char(c);
    }
    let sb_len = g.scrollback.len();
    // abs_row = sb_len → live row 0; col=0, len=5
    assert_eq!(extract_match_text(&g, sb_len, 0, 5), "hello");
}

#[test]
fn extract_from_scrollback() {
    let mut g = make_grid(10, 2);
    for c in "hello     ".chars() {
        g.write_char(c);
    }
    // push hello into scrollback
    for c in "           ".chars() {
        g.write_char(c);
    }
    assert!(!g.scrollback.is_empty());
    let text = extract_match_text(&g, 0, 0, 5);
    assert_eq!(text, "hello");
}

#[test]
fn extract_partial_match() {
    let mut g = make_grid(10, 3);
    for c in "foobar".chars() {
        g.write_char(c);
    }
    let sb_len = g.scrollback.len();
    assert_eq!(extract_match_text(&g, sb_len, 3, 3), "bar");
}

#[test]
fn extract_clamps_to_grid_cols() {
    let mut g = make_grid(5, 3);
    for c in "abcde".chars() {
        g.write_char(c);
    }
    let sb_len = g.scrollback.len();
    // len goes beyond cols — should clamp
    let text = extract_match_text(&g, sb_len, 3, 10);
    assert_eq!(text.len(), 2); // cols 3 and 4
}
