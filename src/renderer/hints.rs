//! Hint labels: the one or two letters drawn over the start of every match
//! while `InputMode::Hints` is active.

use super::draw_fns::{BLANK_CELL, cell_out_of_pane_bounds, color_u32, fill_rect};
use super::text::{FontMetrics, PaneView, Renderer};
use crate::input::hints::{Hint, label_matches};
use crate::terminal::Color;
use crate::terminal::grid::Cell;
use crate::theme::ResolvedTheme;
use crate::ui::layout::PANE_PADDING;

/// Dark text for the bright label background, as on the status bar badges.
const LABEL_FG: Color = Color::rgb(0x11, 0x11, 0x1d);

/// The labels to draw for what was typed so far: for every hint still in
/// play, its position and its label split into the letters already typed and
/// the ones left.
pub(super) fn visible_labels<'a>(
    hints: &'a [Hint],
    typed: &str,
) -> Vec<(usize, usize, &'a str, &'a str)> {
    let done = typed.chars().count();
    hints
        .iter()
        .filter(|h| label_matches(&h.label, typed))
        .map(|h| {
            let split = h
                .label
                .char_indices()
                .nth(done)
                .map_or(h.label.len(), |(i, _)| i);
            let (head, tail) = h.label.split_at(split);
            (h.row, h.col, head, tail)
        })
        .collect()
}

impl Renderer {
    /// Draw the labels of `hints` over `pane`. Letters still to type sit on
    /// `theme.palette[3]`; the ones already typed on `theme.palette[8]`.
    /// Labels that no longer match `typed` are not drawn.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_hints(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        pane: &PaneView,
        m: &FontMetrics,
        hints: &[Hint],
        typed: &str,
        theme: &ResolvedTheme,
    ) {
        let [rx, ry, rw, rh] = pane.rect;
        let pad = self.scale.chrome(PANE_PADDING);
        let pending_bg = color_u32(theme.palette[3]);
        let typed_bg = color_u32(theme.palette[8]);
        for (row, col, head, tail) in visible_labels(hints, typed) {
            let cell_y = ry + pad + row as u32 * m.cell_height;
            let letters = head
                .chars()
                .map(|c| (c, typed_bg))
                .chain(tail.chars().map(|c| (c, pending_bg)));
            for (i, (c, bg32)) in letters.enumerate() {
                let cell_x = rx + pad + (col + i) as u32 * m.cell_width;
                if cell_out_of_pane_bounds(
                    cell_x,
                    cell_y,
                    m.cell_width,
                    m.cell_height,
                    rx,
                    ry,
                    rw,
                    rh,
                    pad,
                ) {
                    continue;
                }
                fill_rect(
                    buf,
                    buf_width,
                    cell_x,
                    cell_y,
                    m.cell_width,
                    m.cell_height,
                    bg32,
                );
                let cell = Cell {
                    c,
                    bold: true,
                    ..BLANK_CELL.clone()
                };
                self.draw_glyph(
                    buf,
                    buf_width,
                    &cell,
                    cell_x,
                    cell_y,
                    m.cell_width,
                    LABEL_FG,
                    bg32,
                    true,
                    1.0,
                    m,
                    pane.rect,
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "hints_test.rs"]
mod tests;
