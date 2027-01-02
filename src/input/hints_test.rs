use std::sync::Arc;

use unicode_width::UnicodeWidthChar;
use winit::keyboard::{Key, NamedKey, SmolStr};

use super::*;
use crate::terminal::grid::{Color, Grid, GridColors};

/// A row of cells for `s`; wide characters take two cells, as in the grid.
fn row(s: &str) -> Vec<HintCell> {
    let mut cells = Vec::new();
    for c in s.chars() {
        cells.push(HintCell {
            c,
            url: None,
            wide_cont: false,
        });
        if c.width() == Some(2) {
            cells.push(HintCell {
                c: ' ',
                url: None,
                wide_cont: true,
            });
        }
    }
    cells
}

/// `row(s)` with `url` stamped on the cells of `linked` (first occurrence).
fn row_with_link(s: &str, linked: &str, url: &str) -> Vec<HintCell> {
    let mut cells = row(s);
    let start = s.find(linked).expect("linked text is in the row");
    let url = Arc::new(url.to_string());
    for cell in &mut cells[start..start + linked.len()] {
        cell.url = Some(url.clone());
    }
    cells
}

fn texts(hints: &[Hint]) -> Vec<(&str, HintKind)> {
    hints.iter().map(|h| (h.text.as_str(), h.kind)).collect()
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

fn char_key(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

// ── matching ─────────────────────────────────────────────────────────────────

#[test]
fn no_matches_on_plain_text() {
    assert!(find_hints(&[row("nothing to see here"), row("")]).is_empty());
    assert!(find_hints(&[]).is_empty());
}

#[test]
fn finds_a_plain_url_and_drops_trailing_punctuation() {
    let hints = find_hints(&[row("see https://example.com/a?b=1, then")]);
    assert_eq!(
        texts(&hints),
        [("https://example.com/a?b=1", HintKind::Url)]
    );
    assert_eq!((hints[0].row, hints[0].col), (0, 4));
}

#[test]
fn a_linked_run_uses_the_link_target_not_the_text_shown() {
    let hints = find_hints(&[row_with_link(
        "read the docs now",
        "the docs",
        "https://example.com/docs",
    )]);
    assert_eq!(texts(&hints), [("https://example.com/docs", HintKind::Url)]);
    assert_eq!(hints[0].col, 5);
}

#[test]
fn adjacent_runs_with_different_links_are_separate_hints() {
    let mut cells = row_with_link("ab", "a", "https://one.example");
    cells[1].url = Some(Arc::new("https://two.example".to_string()));
    let hints = find_hints(&[cells]);
    assert_eq!(
        texts(&hints),
        [
            ("https://one.example", HintKind::Url),
            ("https://two.example", HintKind::Url)
        ]
    );
}

#[test]
fn a_detected_url_is_not_reported_twice() {
    let url = "https://example.com/x";
    let hints = find_hints(&[row_with_link("go https://example.com/x ok", url, url)]);
    assert_eq!(texts(&hints), [(url, HintKind::Url)]);
}

#[test]
fn finds_absolute_home_and_relative_paths() {
    let hints = find_hints(&[row("/usr/local/bin ~/notes.txt ./run.sh ../up src/main.rs")]);
    assert_eq!(
        texts(&hints),
        [
            ("/usr/local/bin", HintKind::Path),
            ("~/notes.txt", HintKind::Path),
            ("./run.sh", HintKind::Path),
            ("../up", HintKind::Path),
            ("src/main.rs", HintKind::Path),
        ]
    );
}

#[test]
fn a_path_keeps_its_line_and_column_but_not_the_trailing_colon() {
    let hints = find_hints(&[row("error at src/input/hints.rs:12:5: oops")]);
    assert_eq!(texts(&hints), [("src/input/hints.rs:12:5", HintKind::Path)]);
}

#[test]
fn a_path_is_cut_at_quotes_brackets_and_equals() {
    let hints = find_hints(&[row("(\"/tmp/a b\") --out=/var/log/x.log [./c]")]);
    assert_eq!(
        texts(&hints),
        [
            ("/tmp/a", HintKind::Path),
            ("/var/log/x.log", HintKind::Path),
            ("./c", HintKind::Path),
        ]
    );
}

#[test]
fn prose_with_a_slash_is_not_a_path() {
    for s in [
        "and/or",
        "1/2",
        "2026/05/16",
        "km/h",
        "origin/main",
        "//",
        "/",
        "./",
    ] {
        assert!(find_hints(&[row(s)]).is_empty(), "{s}");
    }
}

#[test]
fn is_path_rules() {
    let p = |s: &str| is_path(&s.chars().collect::<Vec<_>>());
    assert!(p("/etc"));
    assert!(p("a/b/c"));
    assert!(p("docs/SPEC.md"));
    assert!(!p("README.md"));
    assert!(!p("ftp://host/file"));
    assert!(!p("a/b"));
}

#[test]
fn finds_short_and_full_hashes() {
    let full = "0123456789abcdef0123456789abcdef01234567";
    let hints = find_hints(&[row(&format!("commit {full} (abc1234)"))]);
    assert_eq!(
        texts(&hints),
        [(full, HintKind::Hash), ("abc1234", HintKind::Hash)]
    );
}

#[test]
fn both_ends_of_a_hash_range_are_found() {
    let hints = find_hints(&[row("abc1234..def5678")]);
    assert_eq!(
        texts(&hints),
        [("abc1234", HintKind::Hash), ("def5678", HintKind::Hash)]
    );
}

#[test]
fn hash_length_and_content_limits() {
    let h = |s: &str| is_hash(&s.chars().collect::<Vec<_>>());
    assert!(h("abc1234"));
    assert!(h("ABC1234"));
    assert!(!h("abc123"), "6 digits is too short");
    assert!(h(&"a1".repeat(20)), "40 digits");
    assert!(
        !h(&format!("{}a", "a1".repeat(20))),
        "41 digits is too long"
    );
    assert!(!h("1234567"), "a plain number");
    assert!(!h("defaced"), "a plain word");
    assert!(!h("abc123g"), "not hex");
}

#[test]
fn a_hash_inside_a_longer_word_is_not_a_match() {
    assert!(find_hints(&[row("xabc1234 abc1234_1 abc1234z")]).is_empty());
}

// ── overlaps ─────────────────────────────────────────────────────────────────

#[test]
fn a_url_wins_over_the_path_and_hash_inside_it() {
    let url = "https://example.com/src/main.rs/abc1234";
    let hints = find_hints(&[row(url)]);
    assert_eq!(texts(&hints), [(url, HintKind::Url)]);
}

#[test]
fn a_path_wins_over_the_hash_inside_it() {
    let hints = find_hints(&[row(".git/objects/abc1234 abc1234")]);
    assert_eq!(
        texts(&hints),
        [
            (".git/objects/abc1234", HintKind::Path),
            ("abc1234", HintKind::Hash)
        ]
    );
}

#[test]
fn a_link_wins_over_the_path_it_partly_covers() {
    // The link covers only "main.rs"; the path around it overlaps and is dropped.
    let hints = find_hints(&[row_with_link(
        "src/main.rs",
        "main.rs",
        "https://example.com/main.rs",
    )]);
    assert_eq!(
        texts(&hints),
        [("https://example.com/main.rs", HintKind::Url)]
    );
    assert_eq!(hints[0].col, 4);
}

// ── wide characters ──────────────────────────────────────────────────────────

#[test]
fn columns_count_cells_after_wide_characters() {
    // "日本" takes four cells, the space one: the path starts at column 5.
    let hints = find_hints(&[row("日本 /tmp/x")]);
    assert_eq!(texts(&hints), [("/tmp/x", HintKind::Path)]);
    assert_eq!(hints[0].col, 5);
}

#[test]
fn a_path_with_wide_characters_is_copied_without_filler() {
    let hints = find_hints(&[row("~/文書/a.txt abc1234")]);
    assert_eq!(
        texts(&hints),
        [
            ("~/文書/a.txt", HintKind::Path),
            ("abc1234", HintKind::Hash)
        ]
    );
    // 2 + 4 (two wide) + 6 cells, then a space.
    assert_eq!(hints[1].col, 13);
}

// ── order and labels ─────────────────────────────────────────────────────────

#[test]
fn hints_are_labelled_in_reading_order() {
    let hints = find_hints(&[
        row("abc1234 then /tmp/a"),
        row(""),
        row("https://example.com"),
    ]);
    let got: Vec<(usize, usize, &str)> = hints
        .iter()
        .map(|h| (h.row, h.col, h.label.as_str()))
        .collect();
    assert_eq!(got, [(0, 0, "a"), (0, 13, "s"), (2, 0, "d")]);
}

#[test]
fn labels_are_single_letters_while_they_last() {
    assert!(labels(0).is_empty());
    assert_eq!(labels(4), ["a", "s", "d", "f"]);
    let all = labels(26);
    assert_eq!(all.len(), 26);
    assert!(all.iter().all(|l| l.len() == 1));
}

#[test]
fn one_more_than_the_alphabet_needs_a_two_letter_prefix() {
    let l = labels(27);
    assert_eq!(l.len(), 27);
    // The last letter becomes a prefix: 25 single labels, then "ma", "ms".
    assert_eq!(l[24], "n");
    assert_eq!(l[25], "ma");
    assert_eq!(l[26], "ms");
}

#[test]
fn labels_are_unique_and_never_a_prefix_of_another() {
    for n in [1, 26, 27, 51, 52, 100, 300, 676] {
        let l = labels(n);
        assert_eq!(l.len(), n, "n = {n}");
        for (i, a) in l.iter().enumerate() {
            assert!((1..=2).contains(&a.len()));
            for (j, b) in l.iter().enumerate() {
                assert!(i == j || !b.starts_with(a.as_str()), "{a} prefixes {b}");
            }
        }
    }
}

#[test]
fn labels_stop_at_the_square_of_the_alphabet() {
    assert_eq!(labels(677).len(), 676);
    assert_eq!(labels(10_000).len(), 676);
}

#[test]
fn more_matches_than_single_letters_all_get_a_label() {
    let rows: Vec<Vec<HintCell>> = (0..40).map(|i| row(&format!("/tmp/file{i}"))).collect();
    let hints = find_hints(&rows);
    assert_eq!(hints.len(), 40);
    assert_eq!(hints[0].label, "a");
    assert_eq!(hints[39].label.len(), 2);
    assert_eq!(hints[39].text, "/tmp/file39");
}

#[test]
fn matches_beyond_the_labels_are_dropped() {
    let rows: Vec<Vec<HintCell>> = (0..700).map(|i| row(&format!("/tmp/f{i}"))).collect();
    assert_eq!(find_hints(&rows).len(), 676);
}

// ── keys ─────────────────────────────────────────────────────────────────────

fn two_hints() -> Vec<Hint> {
    vec![
        hint("a", HintKind::Url, "https://example.com"),
        hint("s", HintKind::Path, "/tmp/x"),
    ]
}

fn long_hints() -> Vec<Hint> {
    vec![
        hint("a", HintKind::Url, "https://example.com"),
        hint("ma", HintKind::Hash, "abc1234"),
        hint("ms", HintKind::Path, "/tmp/x"),
    ]
}

#[test]
fn a_label_letter_chooses_its_hint() {
    assert_eq!(
        hint_key(&two_hints(), "", &char_key("s"), false),
        HintKey::Chosen {
            index: 1,
            copy: false
        }
    );
}

#[test]
fn an_uppercase_letter_chooses_and_asks_for_a_copy() {
    assert_eq!(
        hint_key(&two_hints(), "", &char_key("A"), false),
        HintKey::Chosen {
            index: 0,
            copy: true
        }
    );
}

#[test]
fn the_first_letter_of_a_two_letter_label_is_pending() {
    assert_eq!(
        hint_key(&long_hints(), "", &char_key("m"), false),
        HintKey::Pending("m".into())
    );
    assert_eq!(
        hint_key(&long_hints(), "m", &char_key("s"), false),
        HintKey::Chosen {
            index: 2,
            copy: false
        }
    );
}

#[test]
fn uppercase_on_either_letter_of_a_two_letter_label_copies() {
    assert_eq!(
        hint_key(&long_hints(), "", &char_key("M"), false),
        HintKey::Pending("M".into())
    );
    for (typed, key) in [("M", "a"), ("m", "A"), ("M", "A")] {
        assert_eq!(
            hint_key(&long_hints(), typed, &char_key(key), false),
            HintKey::Chosen {
                index: 1,
                copy: true
            },
            "{typed}{key}"
        );
    }
}

#[test]
fn a_letter_that_starts_no_label_cancels() {
    assert_eq!(
        hint_key(&two_hints(), "", &char_key("z"), false),
        HintKey::Cancel
    );
    assert_eq!(
        hint_key(&long_hints(), "m", &char_key("z"), false),
        HintKey::Cancel
    );
}

#[test]
fn escape_and_other_keys_cancel() {
    for key in [
        Key::Named(NamedKey::Escape),
        Key::Named(NamedKey::Enter),
        Key::Named(NamedKey::Space),
        Key::Named(NamedKey::Tab),
        Key::Named(NamedKey::ArrowUp),
        Key::Named(NamedKey::Backspace),
        char_key("1"),
        char_key("/"),
        char_key("ñ"),
        char_key("as"),
    ] {
        assert_eq!(
            hint_key(&two_hints(), "", &key, false),
            HintKey::Cancel,
            "{key:?}"
        );
    }
}

#[test]
fn backspace_takes_back_a_typed_letter() {
    assert_eq!(
        hint_key(&long_hints(), "m", &Key::Named(NamedKey::Backspace), false),
        HintKey::Pending(String::new())
    );
}

#[test]
fn a_modifier_pressed_on_its_own_changes_nothing() {
    for named in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
        NamedKey::CapsLock,
    ] {
        for chord in [false, true] {
            assert_eq!(
                hint_key(&two_hints(), "", &Key::Named(named), chord),
                HintKey::Ignore,
                "{named:?}"
            );
        }
    }
}

#[test]
fn a_label_letter_with_ctrl_alt_or_cmd_cancels() {
    for key in ["a", "A", "s"] {
        assert_eq!(
            hint_key(&two_hints(), "", &char_key(key), true),
            HintKey::Cancel
        );
    }
    assert_eq!(
        hint_key(&long_hints(), "m", &Key::Named(NamedKey::Backspace), true),
        HintKey::Cancel
    );
}

#[test]
fn label_matches_ignores_the_case_of_what_was_typed() {
    assert!(label_matches("ma", ""));
    assert!(label_matches("ma", "m"));
    assert!(label_matches("ma", "M"));
    assert!(!label_matches("ma", "a"));
    assert!(!label_matches("a", "m"));
}

// ── what a chosen hint does ──────────────────────────────────────────────────

#[test]
fn a_url_opens_and_everything_else_is_copied() {
    let url = hint("a", HintKind::Url, "https://example.com");
    let path = hint("s", HintKind::Path, "/tmp/x");
    let hash = hint("d", HintKind::Hash, "abc1234");
    assert_eq!(
        hint_command(&url, false),
        HintCommand::Open("https://example.com".into())
    );
    assert_eq!(
        hint_command(&url, true),
        HintCommand::Copy("https://example.com".into())
    );
    for copy in [false, true] {
        assert_eq!(
            hint_command(&path, copy),
            HintCommand::Copy("/tmp/x".into())
        );
        assert_eq!(
            hint_command(&hash, copy),
            HintCommand::Copy("abc1234".into())
        );
    }
}

// ── reading the grid ─────────────────────────────────────────────────────────

fn grid(cols: usize, rows: usize) -> Grid {
    Grid::with_colors(
        cols,
        rows,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::WHITE,
            selection: Color::WHITE,
            palette: [Color::BLACK; 16],
        },
        100,
    )
}

fn write_line(g: &mut Grid, s: &str) {
    for c in s.chars() {
        g.write_char(c);
    }
    g.cursor_col = 0;
    if g.cursor_row + 1 < g.rows {
        g.cursor_row += 1;
    } else {
        g.scroll_up(1);
    }
}

#[test]
fn visible_rows_reads_the_live_screen() {
    let mut g = grid(30, 3);
    write_line(&mut g, "see /tmp/a");
    write_line(&mut g, "日本 abc1234");
    let rows = visible_rows(&g, 0);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].len(), 30);
    let hints = find_hints(&rows);
    assert_eq!(
        texts(&hints),
        [("/tmp/a", HintKind::Path), ("abc1234", HintKind::Hash)]
    );
    assert_eq!((hints[0].row, hints[0].col), (0, 4));
    assert_eq!((hints[1].row, hints[1].col), (1, 5));
}

#[test]
fn visible_rows_follows_the_scroll_offset() {
    let mut g = grid(30, 2);
    write_line(&mut g, "/tmp/old");
    write_line(&mut g, "/tmp/mid");
    write_line(&mut g, "/tmp/new");
    assert!(g.scrollback_len() >= 1);
    let live = find_hints(&visible_rows(&g, 0));
    assert!(texts(&live).iter().all(|(t, _)| *t != "/tmp/old"));
    let back = find_hints(&visible_rows(&g, g.scrollback_len()));
    assert_eq!(back[0].text, "/tmp/old");
    assert_eq!(back[0].row, 0);
}

#[test]
fn urls_stamped_by_the_grid_are_found_once() {
    let mut g = grid(40, 2);
    write_line(&mut g, "go https://example.com/x now");
    g.scan_urls();
    let hints = find_hints(&visible_rows(&g, 0));
    assert_eq!(texts(&hints), [("https://example.com/x", HintKind::Url)]);
    assert_eq!(hints[0].col, 3);
}
