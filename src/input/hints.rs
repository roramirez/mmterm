//! Keyboard hints: find the URLs, file paths and commit hashes on the rows a
//! pane is showing, give each a short label, and resolve the keys typed
//! against those labels. Everything here is pure; the mode itself lives in
//! `InputMode::Hints` and is driven from `src/hint_ops.rs`.

use std::sync::Arc;

use winit::keyboard::{Key, NamedKey};

use crate::terminal::grid::{Grid, url_span_at};

/// Letters used for labels, home row first.
pub const HINT_ALPHABET: &str = "asdfghjklqwertyuiopzxcvbnm";

/// Shortest and longest run of hex digits taken for a commit hash.
const HASH_MIN: usize = 7;
const HASH_MAX: usize = 40;

/// What a hint points at; decides what choosing it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    /// Opened with the system opener (copied when chosen with Shift).
    Url,
    /// Copied to the clipboard.
    Path,
    /// Copied to the clipboard.
    Hash,
}

/// One labelled match on the visible rows of a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// Viewport row (0 = top row shown).
    pub row: usize,
    /// Cell column where the match starts; the label is drawn from here.
    pub col: usize,
    /// What choosing the hint opens or copies.
    pub text: String,
    pub kind: HintKind,
    /// Lowercase label, one or two letters of `HINT_ALPHABET`.
    pub label: String,
}

/// One cell of a visible row, reduced to what matching needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintCell {
    pub c: char,
    /// Link carried by the cell: an OSC 8 hyperlink or a detected URL.
    pub url: Option<Arc<String>>,
    /// Right half of a two-column character; holds no text of its own.
    pub wide_cont: bool,
}

/// The rows `grid` shows at `scroll_offset`, top to bottom.
pub fn visible_rows(grid: &Grid, scroll_offset: usize) -> Vec<Vec<HintCell>> {
    (0..grid.rows)
        .map(|row| {
            (0..grid.cols)
                .filter_map(|col| crate::geometry::scrollback_cell(grid, scroll_offset, col, row))
                .map(|cell| HintCell {
                    c: cell.c,
                    url: cell.url.clone(),
                    wide_cont: cell.wide_cont,
                })
                .collect()
        })
        .collect()
}

/// A match before it gets its label: a half-open range of character indices
/// into the row's text.
struct Found {
    start: usize,
    end: usize,
    text: String,
    kind: HintKind,
}

/// The text of a row with the cell column of every character. Continuation
/// cells of wide characters are dropped, so a character index is not a column.
struct RowText {
    chars: Vec<char>,
    cols: Vec<usize>,
    urls: Vec<Option<Arc<String>>>,
}

impl RowText {
    fn new(cells: &[HintCell]) -> Self {
        let mut text = RowText {
            chars: Vec::new(),
            cols: Vec::new(),
            urls: Vec::new(),
        };
        for (col, cell) in cells.iter().enumerate() {
            if cell.wide_cont {
                continue;
            }
            text.chars.push(cell.c);
            text.cols.push(col);
            text.urls.push(cell.url.clone());
        }
        text
    }
}

fn overlaps(found: &[Found], start: usize, end: usize) -> bool {
    found.iter().any(|f| start < f.end && f.start < end)
}

/// Runs of cells that carry the same link: OSC 8 hyperlinks and the URLs the
/// grid already detected. The hint's text is the link target, not the text
/// shown on screen.
fn linked_runs(text: &RowText, found: &mut Vec<Found>) {
    let mut i = 0;
    while i < text.chars.len() {
        let Some(url) = &text.urls[i] else {
            i += 1;
            continue;
        };
        let mut end = i + 1;
        while end < text.chars.len() && text.urls[end].as_deref() == Some(url.as_ref()) {
            end += 1;
        }
        found.push(Found {
            start: i,
            end,
            text: url.as_ref().clone(),
            kind: HintKind::Url,
        });
        i = end;
    }
}

/// `http(s)://` URLs in the text that no cell link covers (URL detection
/// turned off, or rows that scrolled away before they were scanned).
fn plain_urls(text: &RowText, found: &mut Vec<Found>) {
    let mut i = 0;
    while i < text.chars.len() {
        match url_span_at(&text.chars, i) {
            Some(span) => {
                if !overlaps(found, i, i + span) {
                    found.push(Found {
                        start: i,
                        end: i + span,
                        text: text.chars[i..i + span].iter().collect(),
                        kind: HintKind::Url,
                    });
                }
                i += span;
            }
            None => i += 1,
        }
    }
}

fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | '+' | '@' | '%' | ':')
}

/// Whether `token` (already trimmed) reads as a file path. A path either
/// starts like one (`/`, `~/`, `./`, `../`) or is a relative path that is
/// unlikely to be prose: two or more separators, or a file extension in its
/// last component. `and/or` and `1/2` are not paths.
pub(crate) fn is_path(token: &[char]) -> bool {
    let s: String = token.iter().collect();
    if !s.contains('/') || s.contains("://") || !s.chars().any(char::is_alphanumeric) {
        return false;
    }
    if ["/", "~/", "./", "../"].iter().any(|p| s.starts_with(p)) {
        return true;
    }
    if !s.chars().any(char::is_alphabetic) {
        return false; // a date or a fraction
    }
    let file = s.split(':').next().unwrap_or("");
    let last = file.rsplit('/').next().unwrap_or("");
    let has_extension = last
        .rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && !ext.is_empty());
    file.matches('/').count() >= 2 || has_extension
}

/// File paths: runs of path characters, with trailing punctuation dropped
/// (a `:line:col` suffix is kept).
fn paths(text: &RowText, found: &mut Vec<Found>) {
    let n = text.chars.len();
    let mut i = 0;
    while i < n {
        if !is_path_char(text.chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && is_path_char(text.chars[i]) {
            i += 1;
        }
        let mut end = i;
        while end > start && matches!(text.chars[end - 1], '.' | ':' | '-' | '+') {
            end -= 1;
        }
        if is_path(&text.chars[start..end]) && !overlaps(found, start, end) {
            found.push(Found {
                start,
                end,
                text: text.chars[start..end].iter().collect(),
                kind: HintKind::Path,
            });
        }
    }
}

/// Whether `word` reads as an abbreviated or full commit hash: 7 to 40 hex
/// digits with at least one letter and one digit, so that plain numbers and
/// words such as `defaced` are left alone.
pub(crate) fn is_hash(word: &[char]) -> bool {
    (HASH_MIN..=HASH_MAX).contains(&word.len())
        && word.iter().all(char::is_ascii_hexdigit)
        && word.iter().any(char::is_ascii_digit)
        && word.iter().any(char::is_ascii_alphabetic)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Commit hashes: whole words that are hex.
fn hashes(text: &RowText, found: &mut Vec<Found>) {
    let n = text.chars.len();
    let mut i = 0;
    while i < n {
        if !is_word_char(text.chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && is_word_char(text.chars[i]) {
            i += 1;
        }
        if is_hash(&text.chars[start..i]) && !overlaps(found, start, i) {
            found.push(Found {
                start,
                end: i,
                text: text.chars[start..i].iter().collect(),
                kind: HintKind::Hash,
            });
        }
    }
}

/// Labels for `n` matches: single letters while they are enough, otherwise
/// the fewest two-letter labels that make room. No label is a prefix of
/// another, so typing one is never ambiguous. At most
/// `HINT_ALPHABET.len()²` labels are returned.
pub fn labels(n: usize) -> Vec<String> {
    let alphabet: Vec<char> = HINT_ALPHABET.chars().collect();
    let a = alphabet.len();
    let n = n.min(a * a);
    // `prefixes` letters (taken from the end of the alphabet) start the
    // two-letter labels; the rest stay single.
    let mut prefixes = 0;
    while (a - prefixes) + prefixes * a < n {
        prefixes += 1;
    }
    let singles = alphabet[..a - prefixes].iter().map(|c| c.to_string());
    let doubles = alphabet[a - prefixes..]
        .iter()
        .flat_map(|p| alphabet.iter().map(move |c| format!("{p}{c}")));
    singles.chain(doubles).take(n).collect()
}

/// Find and label every match on `rows` (viewport rows, top to bottom), in
/// reading order. Where matches overlap, a link wins over a path and a path
/// over a hash. Matches beyond the number of available labels are dropped.
pub fn find_hints(rows: &[Vec<HintCell>]) -> Vec<Hint> {
    let mut all: Vec<(usize, usize, String, HintKind)> = Vec::new();
    for (row, cells) in rows.iter().enumerate() {
        let text = RowText::new(cells);
        let mut found = Vec::new();
        linked_runs(&text, &mut found);
        plain_urls(&text, &mut found);
        paths(&text, &mut found);
        hashes(&text, &mut found);
        found.sort_by_key(|f| f.start);
        all.extend(
            found
                .into_iter()
                .map(|f| (row, text.cols[f.start], f.text, f.kind)),
        );
    }
    let labels = labels(all.len());
    all.into_iter()
        .zip(labels)
        .map(|((row, col, text, kind), label)| Hint {
            row,
            col,
            text,
            kind,
            label,
        })
        .collect()
}

/// What a key press does while hints are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintKey {
    /// Leave the mode without acting.
    Cancel,
    /// Not a key of its own (a modifier being pressed): nothing changes.
    Ignore,
    /// The typed prefix changed and still matches at least one label.
    Pending(String),
    /// A label was completed: act on `hints[index]`. `copy` is true when an
    /// uppercase letter was typed, which copies whatever the hint is.
    Chosen { index: usize, copy: bool },
}

fn is_modifier_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            NamedKey::Shift
                | NamedKey::Control
                | NamedKey::Alt
                | NamedKey::AltGraph
                | NamedKey::Super
                | NamedKey::Meta
                | NamedKey::Hyper
                | NamedKey::CapsLock
                | NamedKey::NumLock
                | NamedKey::Fn
        )
    )
}

/// Resolve a key press against the labels. `typed` is what was typed so far
/// (case kept, so an earlier uppercase letter is remembered); `chord` is true
/// when Ctrl, Alt or Cmd is held, which never types a label.
pub fn hint_key(hints: &[Hint], typed: &str, key: &Key, chord: bool) -> HintKey {
    if is_modifier_key(key) {
        return HintKey::Ignore;
    }
    if chord {
        return HintKey::Cancel;
    }
    match key {
        Key::Named(NamedKey::Backspace) if !typed.is_empty() => {
            let mut shorter = typed.to_string();
            shorter.pop();
            HintKey::Pending(shorter)
        }
        Key::Character(s) => {
            let mut chars = s.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return HintKey::Cancel;
            };
            if !c.is_ascii_alphabetic() {
                return HintKey::Cancel;
            }
            let mut next = typed.to_string();
            next.push(c);
            let lower = next.to_ascii_lowercase();
            if let Some(index) = hints.iter().position(|h| h.label == lower) {
                let copy = next.chars().any(|c| c.is_ascii_uppercase());
                HintKey::Chosen { index, copy }
            } else if hints.iter().any(|h| h.label.starts_with(&lower)) {
                HintKey::Pending(next)
            } else {
                HintKey::Cancel
            }
        }
        _ => HintKey::Cancel,
    }
}

/// Whether a hint's label is still in play for what was typed so far.
pub fn label_matches(label: &str, typed: &str) -> bool {
    label.starts_with(&typed.to_ascii_lowercase())
}

/// What choosing a hint does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintCommand {
    Open(String),
    Copy(String),
}

/// A URL opens unless `copy` was asked for; everything else is copied.
pub fn hint_command(hint: &Hint, copy: bool) -> HintCommand {
    if hint.kind == HintKind::Url && !copy {
        HintCommand::Open(hint.text.clone())
    } else {
        HintCommand::Copy(hint.text.clone())
    }
}

#[cfg(test)]
#[path = "hints_test.rs"]
mod tests;
