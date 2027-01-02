use super::*;

const REGULAR: &[u8] = include_bytes!("../../assets/JetBrainsMono-Regular.ttf");
const FACES: [&[u8]; 4] = [
    REGULAR,
    include_bytes!("../../assets/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../assets/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../assets/JetBrainsMono-BoldItalic.ttf"),
];

fn shape_str(data: &[u8], text: &str) -> Option<Vec<CellGlyph>> {
    let face = Face::parse(data, 0).expect("bundled font parses");
    let chars: Vec<char> = text.chars().collect();
    shape(&face, &chars)
}

fn plain_glyph(c: char) -> u16 {
    let face = Face::parse(REGULAR, 0).expect("bundled font parses");
    face.glyph_index(c).expect("glyph in bundled font").0
}

// ── is_ligature_char ─────────────────────────────────────────────────────────

#[test]
fn operators_and_punctuation_are_ligature_chars() {
    for c in "-=><!|&:./*+~#_".chars() {
        assert!(is_ligature_char(c), "{c:?}");
    }
}

#[test]
fn letters_digits_space_and_non_ascii_are_not_ligature_chars() {
    for c in ['a', 'Z', '0', ' ', '\t', 'é', '→', '中', '≠'] {
        assert!(!is_ligature_char(c), "{c:?}");
    }
}

// ── split_runs ───────────────────────────────────────────────────────────────

fn runs(cells: &[Option<u8>]) -> Vec<(usize, usize)> {
    split_runs(cells.iter().copied())
}

#[test]
fn empty_row_has_no_runs() {
    assert!(runs(&[]).is_empty());
    assert!(runs(&[None, None, None]).is_empty());
}

#[test]
fn single_candidate_cell_is_not_a_run() {
    assert!(runs(&[None, Some(1), None]).is_empty());
    assert!(runs(&[Some(1)]).is_empty());
}

#[test]
fn neighbours_with_equal_style_form_a_run() {
    assert_eq!(runs(&[None, Some(1), Some(1), None]), vec![(1, 2)]);
}

#[test]
fn run_reaches_the_row_edges() {
    assert_eq!(runs(&[Some(1), Some(1), Some(1)]), vec![(0, 3)]);
    assert_eq!(runs(&[None, Some(1), Some(1)]), vec![(1, 2)]);
}

#[test]
fn style_change_ends_a_run() {
    // `==` in one color directly followed by `==` in another: two runs.
    assert_eq!(
        runs(&[Some(1), Some(1), Some(2), Some(2)]),
        vec![(0, 2), (2, 2)]
    );
    // A lone cell of another style between two cells joins neither.
    assert!(runs(&[Some(1), Some(2), Some(1)]).is_empty());
}

#[test]
fn excluded_cell_splits_a_run() {
    // What the cursor cell or a wide character does in the middle of `====`.
    assert_eq!(
        runs(&[Some(1), Some(1), None, Some(1), Some(1)]),
        vec![(0, 2), (3, 2)]
    );
    // In the middle of `->` nothing is left to join.
    assert!(runs(&[Some(1), None, Some(1)]).is_empty());
}

#[test]
fn several_runs_are_reported_in_order() {
    assert_eq!(
        runs(&[Some(1), Some(1), None, None, Some(3), Some(3), Some(3)]),
        vec![(0, 2), (4, 3)]
    );
}

#[test]
fn run_of_max_length_is_kept_and_longer_is_dropped() {
    assert_eq!(runs(&vec![Some(1); MAX_RUN]), vec![(0, MAX_RUN)]);
    assert!(runs(&vec![Some(1); MAX_RUN + 1]).is_empty());
    // A too-long run does not hide the next one.
    let mut cells = vec![Some(1); MAX_RUN + 1];
    cells.extend([None, Some(1), Some(1)]);
    assert_eq!(runs(&cells), vec![(MAX_RUN + 2, 2)]);
}

// ── shape: bundled font ──────────────────────────────────────────────────────

#[test]
fn common_operators_are_substituted() {
    for text in ["->", "=>", "!=", ">=", "==", "<=", "::", "&&", "||", "//"] {
        let cells = shape_str(REGULAR, text).unwrap_or_else(|| panic!("{text} not shaped"));
        assert_eq!(cells.len(), text.chars().count(), "{text}");
        assert!(
            cells.iter().all(|c| matches!(c, CellGlyph::Glyph(_))),
            "{text}: {cells:?}"
        );
    }
}

#[test]
fn substituted_glyphs_differ_from_the_plain_ones() {
    let cells = shape_str(REGULAR, "->").unwrap();
    assert_ne!(cells[0], CellGlyph::Glyph(plain_glyph('-')));
    assert_ne!(cells[1], CellGlyph::Glyph(plain_glyph('>')));
}

#[test]
fn three_character_operators_keep_one_entry_per_cell() {
    for text in ["===", "!==", "<=>", "-->", "->>"] {
        let cells = shape_str(REGULAR, text).unwrap_or_else(|| panic!("{text} not shaped"));
        assert_eq!(cells.len(), 3, "{text}");
        assert!(!cells.contains(&CellGlyph::Keep), "{text}: {cells:?}");
    }
}

#[test]
fn different_operators_get_different_glyphs() {
    assert_ne!(shape_str(REGULAR, "->"), shape_str(REGULAR, "=>"));
    assert_ne!(shape_str(REGULAR, "=="), shape_str(REGULAR, "!="));
}

#[test]
fn sequences_the_font_does_not_join_are_left_alone() {
    for text in ["();", "{}", "[]", "+-", ",.", "-", ""] {
        assert_eq!(shape_str(REGULAR, text), None, "{text}");
    }
}

#[test]
fn only_the_joined_part_of_a_run_changes() {
    // `(` and `)` keep their glyphs around the joined `->`.
    let cells = shape_str(REGULAR, "(->)").unwrap();
    assert_eq!(cells[0], CellGlyph::Keep);
    assert!(matches!(cells[1], CellGlyph::Glyph(_)));
    assert!(matches!(cells[2], CellGlyph::Glyph(_)));
    assert_eq!(cells[3], CellGlyph::Keep);
    // The joined part is the same as when it stands alone.
    assert_eq!(cells[1..3], shape_str(REGULAR, "->").unwrap()[..]);
}

#[test]
fn run_with_a_character_the_font_lacks_is_left_alone() {
    assert_eq!(shape_str(REGULAR, "-\u{4e2d}>"), None);
}

#[test]
fn every_bundled_face_shapes_operators() {
    for (i, data) in FACES.iter().enumerate() {
        assert!(shape_str(data, "!=").is_some(), "face {i}");
    }
}

#[test]
fn shaping_is_deterministic() {
    assert_eq!(shape_str(REGULAR, "<=>"), shape_str(REGULAR, "<=>"));
}

#[test]
fn longest_run_is_shaped() {
    let text = "->".repeat(MAX_RUN / 2);
    let cells = shape_str(REGULAR, &text).expect("a row of arrows is joined");
    assert_eq!(cells.len(), MAX_RUN);
    assert!(!cells.contains(&CellGlyph::Keep));
}

#[test]
fn ruler_the_font_does_not_join_is_left_alone() {
    // The bundled font joins `==` and `===` but leaves longer rows of `=`.
    assert_eq!(shape_str(REGULAR, "===="), None);
    assert_eq!(shape_str(REGULAR, &"=".repeat(MAX_RUN)), None);
}

/// Glyph indices the bundled regular face produces for these sequences,
/// recorded from a full text-shaping engine run on the same file. The whole
/// set checked that way was every pair of ASCII punctuation, every triple of
/// 18 operator characters and 16 000 random runs of 4 to 12, on all four faces.
#[test]
fn shaped_glyphs_match_the_recorded_reference() {
    use CellGlyph::Glyph;
    let cases: [(&str, &[CellGlyph]); 4] = [
        ("->", &[Glyph(1751), Glyph(841)]),
        ("=>", &[Glyph(1751), Glyph(1006)]),
        ("<=>", &[Glyph(1751), Glyph(1751), Glyph(1043)]),
        ("-->", &[Glyph(1751), Glyph(1751), Glyph(839)]),
    ];
    for (text, expected) in cases {
        assert_eq!(
            shape_str(REGULAR, text).as_deref(),
            Some(expected),
            "{text}"
        );
    }
}

// ── substitute: hand-built GSUB tables ───────────────────────────────────────

fn be(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_be_bytes()).collect()
}

/// A GSUB table with one script (`DFLT`), one feature `feature` and one
/// lookup of type `kind` holding `subtable`.
fn gsub_table(feature: &[u8; 4], kind: u16, subtable: &[u8]) -> Vec<u8> {
    let mut t = be(&[1, 0, 10, 30, 44]);
    // ScriptList at 10: one record, script table at +8, default language at +4.
    t.extend(be(&[1]));
    t.extend(b"DFLT");
    t.extend(be(&[8, 4, 0, 0, 0xFFFF, 1, 0]));
    // FeatureList at 30: one record, feature table at +8.
    t.extend(be(&[1]));
    t.extend(feature);
    t.extend(be(&[8, 0, 1, 0]));
    // LookupList at 44: one lookup at +4 with one subtable at +8.
    t.extend(be(&[1, 4, kind, 0, 1, 8]));
    t.extend(subtable);
    t
}

/// Ligature substitution (type 4): glyphs `10 11` become the single glyph `99`.
fn ligature_subtable() -> Vec<u8> {
    be(&[
        1, 8, 1, 14, // format, coverage at 8, one ligature set at 14
        1, 1, 10, // coverage: format 1, one glyph, glyph 10
        1, 4, // ligature set: one ligature at +4
        99, 2, 11, // ligature glyph, two components, second is 11
    ])
}

/// Single substitution (type 1, format 1): glyph `10` becomes `10 + 5`.
fn single_subtable() -> Vec<u8> {
    be(&[1, 6, 5, 1, 1, 10])
}

fn substitute_with(table: &[u8], plain: &[u16]) -> Option<Vec<CellGlyph>> {
    // The smallest font around the table: the three mandatory tables, empty
    // but for the units per em and the glyph count.
    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let hhea = [0u8; 36];
    let maxp = [0, 0, 0x50, 0, 0, 100];
    let face = Face::from_raw_tables(ttf_parser::RawFaceTables {
        head: &head,
        hhea: &hhea,
        maxp: &maxp,
        gsub: Some(table),
        ..Default::default()
    })
    .expect("test font parses");
    let gsub = face.tables().gsub.expect("test table parses");
    substitute(&gsub, plain)
}

#[test]
fn merged_ligature_blanks_the_cells_it_consumed() {
    let table = gsub_table(b"liga", 4, &ligature_subtable());
    assert_eq!(
        substitute_with(&table, &[10, 11]),
        Some(vec![CellGlyph::Glyph(99), CellGlyph::Blank])
    );
}

#[test]
fn merged_ligature_keeps_later_glyphs_in_their_cells() {
    let table = gsub_table(b"liga", 4, &ligature_subtable());
    assert_eq!(
        substitute_with(&table, &[7, 10, 11, 7, 10, 11]),
        Some(vec![
            CellGlyph::Keep,
            CellGlyph::Glyph(99),
            CellGlyph::Blank,
            CellGlyph::Keep,
            CellGlyph::Glyph(99),
            CellGlyph::Blank,
        ])
    );
}

#[test]
fn incomplete_ligature_is_not_applied() {
    let table = gsub_table(b"liga", 4, &ligature_subtable());
    assert_eq!(substitute_with(&table, &[10]), None);
    assert_eq!(substitute_with(&table, &[10, 12]), None);
    assert_eq!(substitute_with(&table, &[11, 10]), None);
}

#[test]
fn single_substitution_in_calt_replaces_the_glyph() {
    let table = gsub_table(b"calt", 1, &single_subtable());
    assert_eq!(
        substitute_with(&table, &[10, 3]),
        Some(vec![CellGlyph::Glyph(15), CellGlyph::Keep])
    );
}

#[test]
fn features_other_than_calt_and_liga_are_ignored() {
    // Stylistic sets, discretionary ligatures… are not switched on.
    for feature in [b"ss01", b"dlig", b"salt", b"zero"] {
        let table = gsub_table(feature, 4, &ligature_subtable());
        assert_eq!(substitute_with(&table, &[10, 11]), None);
    }
}

#[test]
fn unsupported_lookup_type_changes_nothing() {
    // Type 2 (one-to-many) would change the number of cells: never applied.
    let table = gsub_table(b"liga", 2, &be(&[1, 6, 0, 1, 1, 10]));
    assert_eq!(substitute_with(&table, &[10, 11]), None);
}

#[test]
fn font_without_gsub_shapes_nothing() {
    // A table with no scripts has no features to apply.
    let table = be(&[1, 0, 10, 12, 14, 0, 0, 0]);
    assert_eq!(substitute_with(&table, &[10, 11]), None);
}
