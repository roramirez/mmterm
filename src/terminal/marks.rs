//! Combining (zero-width) characters attached to a grid cell.
//!
//! A cell holds one base `char`. Marks that follow it — combining accents,
//! variation selectors, ZWJ — are kept in a process-wide intern table and the
//! cell only stores a two-byte [`MarkId`]. That keeps `Cell` the same size and
//! as cheap to clone as before: almost no cell has marks, and scrolling moves
//! and clones every cell.
//!
//! The table only grows. It is bounded by `MAX_SEQUENCES` distinct sequences
//! of at most `MAX_MARKS_PER_CELL` characters each; once full, new sequences
//! are dropped (the base character is still shown).

use std::collections::HashMap;
use std::num::NonZeroU16;
use std::sync::{LazyLock, RwLock};

/// Most marks kept on one cell. Further marks are dropped, which bounds the
/// memory a stream of combining characters can pin on a single cell.
pub const MAX_MARKS_PER_CELL: usize = 8;

/// Most distinct mark sequences the table holds (ids are `NonZeroU16`).
const MAX_SEQUENCES: usize = u16::MAX as usize;

/// Handle to an interned sequence of marks. `Option<MarkId>` is two bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarkId(NonZeroU16);

#[derive(Default)]
struct Interner {
    by_text: HashMap<&'static str, MarkId>,
    texts: Vec<&'static str>,
}

static INTERNER: LazyLock<RwLock<Interner>> = LazyLock::new(|| RwLock::new(Interner::default()));

/// Intern `text`, returning `None` when it is empty or the table is full.
pub fn intern(text: &str) -> Option<MarkId> {
    if text.is_empty() {
        return None;
    }
    {
        let table = INTERNER.read().unwrap_or_else(|e| e.into_inner());
        if let Some(&id) = table.by_text.get(text) {
            return Some(id);
        }
    }
    let mut table = INTERNER.write().unwrap_or_else(|e| e.into_inner());
    if let Some(&id) = table.by_text.get(text) {
        return Some(id);
    }
    if table.texts.len() >= MAX_SEQUENCES {
        return None;
    }
    let id = MarkId(NonZeroU16::new(table.texts.len() as u16 + 1)?);
    let leaked: &'static str = Box::leak(text.to_owned().into_boxed_str());
    table.texts.push(leaked);
    table.by_text.insert(leaked, id);
    Some(id)
}

/// The marks behind `id`, in the order they were written.
pub fn text(id: MarkId) -> &'static str {
    let table = INTERNER.read().unwrap_or_else(|e| e.into_inner());
    table
        .texts
        .get(id.0.get() as usize - 1)
        .copied()
        .unwrap_or("")
}

/// `existing` with `mark` added at the end. Returns `existing` unchanged when
/// the cell already has `MAX_MARKS_PER_CELL` marks or the table is full.
pub fn append(existing: Option<MarkId>, mark: char) -> Option<MarkId> {
    let Some(id) = existing else {
        let mut buf = [0u8; 4];
        return intern(mark.encode_utf8(&mut buf));
    };
    let old = text(id);
    if old.chars().count() >= MAX_MARKS_PER_CELL {
        return existing;
    }
    let mut joined = String::with_capacity(old.len() + mark.len_utf8());
    joined.push_str(old);
    joined.push(mark);
    intern(&joined).or(existing)
}

/// How to draw a base character with its marks: the character to draw in the
/// cell, plus the marks that must be drawn over it.
///
/// Each mark is folded into the base when Unicode has a precomposed form
/// (`e` + U+0301 → `é`), so the common accented letters use the font's own
/// glyph. Marks with no precomposed form are returned for overlay when they
/// are visible combining marks; invisible ones (ZWJ, variation selectors) are
/// skipped.
pub fn compose(base: char, marks: &str) -> (char, impl Iterator<Item = char> + '_) {
    use unicode_normalization::char::compose as compose_pair;
    let mut composed = base;
    let mut folded = 0usize;
    // Fold the leading run of marks that compose; stop at the first that does
    // not, so a later mark never jumps over one that stays separate.
    for mark in marks.chars() {
        match compose_pair(composed, mark) {
            Some(c) => {
                composed = c;
                folded += mark.len_utf8();
            }
            None => break,
        }
    }
    let rest = marks[folded..].chars().filter(|&c| is_visible_mark(c));
    (composed, rest)
}

/// Whether a zero-width character has a glyph worth drawing over its base.
/// Variation selectors are combining marks by category but draw nothing.
fn is_visible_mark(c: char) -> bool {
    let variation_selector = matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}');
    !variation_selector && unicode_normalization::char::is_combining_mark(c)
}

/// The single character that stands for a cell in column-indexed text (search):
/// the precomposed form when base + marks fold into one character, else the base.
pub fn display_char(base: char, marks: Option<MarkId>) -> char {
    match marks {
        None => base,
        Some(id) => compose(base, text(id)).0,
    }
}

#[cfg(test)]
#[path = "marks_test.rs"]
mod tests;
