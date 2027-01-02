//! Programming ligatures (`font.ligatures = true`): which cells of a row may
//! join, and what the font's `calt` / `liga` substitutions turn them into.
//!
//! Everything here is pure. `split_runs` groups a row's cells into candidate
//! runs; `shape` applies the font's GSUB lookups to one run and reports, cell
//! by cell, which glyph to draw instead of the plain one. The cell grid never
//! changes: a substituted glyph is drawn at the cell it belongs to and may
//! reach over the other cells of its run.

use ttf_parser::gsub::{LigatureSubstitution, SingleSubstitution, SubstitutionSubtable};
use ttf_parser::opentype_layout::{
    ChainedContextLookup, ContextLookup, LayoutTable, Lookup, SequenceLookupRecord,
};
use ttf_parser::{Face, GlyphId, LazyArray16, Tag};

/// Longest run that is shaped. Longer runs (rulers such as a line of `=`)
/// are drawn plain.
pub(super) const MAX_RUN: usize = 32;

/// Nested lookups a contextual rule may trigger, one inside the other.
const MAX_NESTING: u8 = 4;

/// Only runs of these characters are shaped: the operators and punctuation
/// programming ligatures are made of.
pub(super) fn is_ligature_char(c: char) -> bool {
    c.is_ascii_punctuation()
}

/// Groups a row into runs that may be shaped together, as `(start, len)`.
///
/// `cells` yields one item per column: `None` for a cell that can never take
/// part (not an operator, wide, under the cursor, hidden…), `Some(style)`
/// otherwise. A run is a maximal stretch of neighbours with equal styles, so
/// it never crosses a change of color, attribute or selection state. Runs of
/// one cell or of more than `MAX_RUN` cells are dropped.
pub(super) fn split_runs<S: PartialEq>(
    cells: impl Iterator<Item = Option<S>>,
) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut current: Option<(usize, S)> = None;
    let mut end = 0;
    let mut close = |start: usize, end: usize| {
        let len = end - start;
        if (2..=MAX_RUN).contains(&len) {
            runs.push((start, len));
        }
    };
    for (col, item) in cells.enumerate() {
        end = col + 1;
        let joins = matches!((&current, &item), (Some((_, style)), Some(next)) if style == next);
        if joins {
            continue;
        }
        if let Some((start, _)) = current.take() {
            close(start, col);
        }
        current = item.map(|style| (col, style));
    }
    if let Some((start, _)) = current {
        close(start, end);
    }
    runs
}

/// What to draw in one cell of a shaped run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellGlyph {
    /// The plain glyph of the cell's character: nothing to redraw.
    Keep,
    /// Nothing: the cell's character was merged into a neighbour's glyph.
    Blank,
    /// This glyph of the font, by index, anchored at the cell.
    Glyph(u16),
}

#[derive(Clone, Copy)]
struct Shaped {
    id: u16,
    /// Cell of the run the glyph is anchored at.
    cell: usize,
}

/// Applies the font's `calt` and `liga` substitutions to `text`, one entry
/// per character. `None` when the font leaves the run as it is, lacks one of
/// the characters or has no such features.
pub(super) fn shape(face: &Face, text: &[char]) -> Option<Vec<CellGlyph>> {
    let gsub = face.tables().gsub?;
    let plain = text
        .iter()
        .map(|&c| face.glyph_index(c).map(|g| g.0))
        .collect::<Option<Vec<u16>>>()?;
    substitute(&gsub, &plain)
}

/// `shape` on glyph indices: `plain` holds the run's plain glyphs, one per cell.
pub(super) fn substitute(gsub: &LayoutTable, plain: &[u16]) -> Option<Vec<CellGlyph>> {
    let mut buf: Vec<Shaped> = plain
        .iter()
        .enumerate()
        .map(|(cell, &id)| Shaped { id, cell })
        .collect();

    for index in feature_lookups(gsub) {
        let Some(lookup) = gsub.lookups.get(index) else {
            continue;
        };
        let mut pos = 0;
        while pos < buf.len() {
            pos = apply_lookup(gsub, &lookup, &mut buf, pos, 0).unwrap_or(pos + 1);
        }
    }

    let mut cells = vec![CellGlyph::Blank; plain.len()];
    for glyph in &buf {
        cells[glyph.cell] = if plain[glyph.cell] == glyph.id {
            CellGlyph::Keep
        } else {
            CellGlyph::Glyph(glyph.id)
        };
    }
    cells.iter().any(|c| *c != CellGlyph::Keep).then_some(cells)
}

/// Lookup indices of the `calt` and `liga` features of the default script,
/// in the order they must be applied.
fn feature_lookups(gsub: &LayoutTable) -> Vec<u16> {
    let wanted = [Tag::from_bytes(b"calt"), Tag::from_bytes(b"liga")];
    let language = [b"DFLT", b"dflt", b"latn"]
        .into_iter()
        .filter_map(|tag| gsub.scripts.find(Tag::from_bytes(tag)))
        .find_map(|script| script.default_language);
    let Some(language) = language else {
        return Vec::new();
    };
    let mut lookups: Vec<u16> = language
        .feature_indices
        .into_iter()
        .filter_map(|index| gsub.features.get(index))
        .filter(|feature| wanted.contains(&feature.tag))
        .flat_map(|feature| feature.lookup_indices)
        .collect();
    lookups.sort_unstable();
    lookups.dedup();
    lookups
}

/// Tries the lookup's subtables at `pos`; the first that matches wins.
/// Returns the position to continue from, or `None` when nothing matched.
fn apply_lookup(
    gsub: &LayoutTable,
    lookup: &Lookup,
    buf: &mut Vec<Shaped>,
    pos: usize,
    depth: u8,
) -> Option<usize> {
    lookup
        .subtables
        .into_iter::<SubstitutionSubtable>()
        .find_map(|subtable| apply_subtable(gsub, &subtable, buf, pos, depth))
}

fn apply_subtable(
    gsub: &LayoutTable,
    subtable: &SubstitutionSubtable,
    buf: &mut Vec<Shaped>,
    pos: usize,
    depth: u8,
) -> Option<usize> {
    match subtable {
        SubstitutionSubtable::Single(single) => apply_single(single, buf, pos),
        SubstitutionSubtable::Ligature(ligature) => apply_ligature(ligature, buf, pos),
        SubstitutionSubtable::Context(context) => apply_context(gsub, context, buf, pos, depth),
        SubstitutionSubtable::ChainContext(chain) => apply_chain(gsub, chain, buf, pos, depth),
        // One-to-many, alternates and reverse chaining are not what operator
        // ligatures are built from.
        SubstitutionSubtable::Multiple(_)
        | SubstitutionSubtable::Alternate(_)
        | SubstitutionSubtable::ReverseChainSingle(_) => None,
    }
}

fn apply_single(single: &SingleSubstitution, buf: &mut [Shaped], pos: usize) -> Option<usize> {
    let glyph = buf.get(pos)?.id;
    let id = match single {
        SingleSubstitution::Format1 { coverage, delta } => {
            coverage.get(GlyphId(glyph))?;
            (i32::from(glyph) + i32::from(*delta)) as u16
        }
        SingleSubstitution::Format2 {
            coverage,
            substitutes,
        } => substitutes.get(coverage.get(GlyphId(glyph))?)?.0,
    };
    buf[pos].id = id;
    Some(pos + 1)
}

fn apply_ligature(
    ligature: &LigatureSubstitution,
    buf: &mut Vec<Shaped>,
    pos: usize,
) -> Option<usize> {
    let first = GlyphId(buf.get(pos)?.id);
    let set = ligature.ligature_sets.get(ligature.coverage.get(first)?)?;
    for i in 0..set.len() {
        let Some(candidate) = set.get(i) else {
            continue;
        };
        let rest = candidate.components;
        if matches_forward(buf, pos + 1, rest.len(), |i, g| {
            rest.get(i).is_some_and(|c| c.0 == g)
        }) {
            buf[pos].id = candidate.glyph.0;
            buf.drain(pos + 1..pos + 1 + usize::from(rest.len()));
            return Some(pos + 1);
        }
    }
    None
}

fn apply_context(
    gsub: &LayoutTable,
    context: &ContextLookup,
    buf: &mut Vec<Shaped>,
    pos: usize,
    depth: u8,
) -> Option<usize> {
    let first = GlyphId(buf.get(pos)?.id);
    match context {
        ContextLookup::Format1 { coverage, sets } => {
            let set = sets.get(coverage.get(first)?)?;
            (0..set.len()).filter_map(|i| set.get(i)).find_map(|rule| {
                let input = rule.input;
                matches_forward(buf, pos + 1, input.len(), |i, g| input.get(i) == Some(g))
                    .then(|| apply_records(gsub, buf, pos, input.len(), rule.lookups, depth))
            })
        }
        ContextLookup::Format2 {
            coverage,
            classes,
            sets,
        } => {
            coverage.get(first)?;
            let set = sets.get(classes.get(first))?;
            (0..set.len()).filter_map(|i| set.get(i)).find_map(|rule| {
                let input = rule.input;
                matches_forward(buf, pos + 1, input.len(), |i, g| {
                    input.get(i) == Some(classes.get(GlyphId(g)))
                })
                .then(|| apply_records(gsub, buf, pos, input.len(), rule.lookups, depth))
            })
        }
        ContextLookup::Format3 {
            coverage,
            coverages,
            lookups,
        } => {
            coverage.get(first)?;
            matches_forward(buf, pos + 1, coverages.len(), |i, g| {
                coverages.get(i).is_some_and(|c| c.contains(GlyphId(g)))
            })
            .then(|| apply_records(gsub, buf, pos, coverages.len(), *lookups, depth))
        }
    }
}

fn apply_chain(
    gsub: &LayoutTable,
    chain: &ChainedContextLookup,
    buf: &mut Vec<Shaped>,
    pos: usize,
    depth: u8,
) -> Option<usize> {
    let first = GlyphId(buf.get(pos)?.id);
    match chain {
        ChainedContextLookup::Format1 { coverage, sets } => {
            let set = sets.get(coverage.get(first)?)?;
            (0..set.len()).filter_map(|i| set.get(i)).find_map(|rule| {
                let (back, input, ahead) = (rule.backtrack, rule.input, rule.lookahead);
                let after = pos + 1 + usize::from(input.len());
                (matches_forward(buf, pos + 1, input.len(), |i, g| input.get(i) == Some(g))
                    && matches_backward(buf, pos, back.len(), |i, g| back.get(i) == Some(g))
                    && matches_forward(buf, after, ahead.len(), |i, g| ahead.get(i) == Some(g)))
                .then(|| apply_records(gsub, buf, pos, input.len(), rule.lookups, depth))
            })
        }
        ChainedContextLookup::Format2 {
            coverage,
            backtrack_classes,
            input_classes,
            lookahead_classes,
            sets,
        } => {
            coverage.get(first)?;
            let set = sets.get(input_classes.get(first))?;
            (0..set.len()).filter_map(|i| set.get(i)).find_map(|rule| {
                let (back, input, ahead) = (rule.backtrack, rule.input, rule.lookahead);
                let after = pos + 1 + usize::from(input.len());
                (matches_forward(buf, pos + 1, input.len(), |i, g| {
                    input.get(i) == Some(input_classes.get(GlyphId(g)))
                }) && matches_backward(buf, pos, back.len(), |i, g| {
                    back.get(i) == Some(backtrack_classes.get(GlyphId(g)))
                }) && matches_forward(buf, after, ahead.len(), |i, g| {
                    ahead.get(i) == Some(lookahead_classes.get(GlyphId(g)))
                }))
                .then(|| apply_records(gsub, buf, pos, input.len(), rule.lookups, depth))
            })
        }
        ChainedContextLookup::Format3 {
            coverage,
            backtrack_coverages,
            input_coverages,
            lookahead_coverages,
            lookups,
        } => {
            coverage.get(first)?;
            let (back, input, ahead) = (backtrack_coverages, input_coverages, lookahead_coverages);
            let after = pos + 1 + usize::from(input.len());
            (matches_forward(buf, pos + 1, input.len(), |i, g| {
                input.get(i).is_some_and(|c| c.contains(GlyphId(g)))
            }) && matches_backward(buf, pos, back.len(), |i, g| {
                back.get(i).is_some_and(|c| c.contains(GlyphId(g)))
            }) && matches_forward(buf, after, ahead.len(), |i, g| {
                ahead.get(i).is_some_and(|c| c.contains(GlyphId(g)))
            }))
            .then(|| apply_records(gsub, buf, pos, input.len(), *lookups, depth))
        }
    }
}

/// True when the `count` glyphs from `start` on all satisfy `accepts(i, glyph)`.
fn matches_forward(
    buf: &[Shaped],
    start: usize,
    count: u16,
    accepts: impl Fn(u16, u16) -> bool,
) -> bool {
    (0..count).all(|i| {
        buf.get(start + usize::from(i))
            .is_some_and(|g| accepts(i, g.id))
    })
}

/// True when the `count` glyphs before `pos`, nearest first, all satisfy
/// `accepts(i, glyph)`.
fn matches_backward(
    buf: &[Shaped],
    pos: usize,
    count: u16,
    accepts: impl Fn(u16, u16) -> bool,
) -> bool {
    (0..count).all(|i| {
        pos.checked_sub(1 + usize::from(i))
            .and_then(|at| buf.get(at))
            .is_some_and(|g| accepts(i, g.id))
    })
}

/// Runs the nested lookups of a matched contextual rule whose input is the
/// glyph at `pos` plus `rest` more. Returns the position after the input.
fn apply_records(
    gsub: &LayoutTable,
    buf: &mut Vec<Shaped>,
    pos: usize,
    rest: u16,
    records: LazyArray16<SequenceLookupRecord>,
    depth: u8,
) -> usize {
    let mut end = pos + 1 + usize::from(rest);
    if depth >= MAX_NESTING {
        return end;
    }
    for record in records {
        let at = pos + usize::from(record.sequence_index);
        if at >= end {
            continue;
        }
        let Some(nested) = gsub.lookups.get(record.lookup_list_index) else {
            continue;
        };
        let before = buf.len();
        apply_lookup(gsub, &nested, buf, at, depth + 1);
        end -= before.saturating_sub(buf.len());
    }
    end.max(pos + 1)
}

#[cfg(test)]
#[path = "ligature_test.rs"]
mod tests;
