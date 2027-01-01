//! Drawing of the in-progress input-method composition (preedit).

use unicode_width::UnicodeWidthChar;

use super::draw_fns::{color_u32, fill_rect};
use super::{FontMetrics, PaneView, Renderer};
use crate::input::ime::{self, Preedit};
use crate::theme::ResolvedTheme;

/// Where the composition of the active pane goes: the pixel rectangle from
/// `ime::cell_area` plus that pane's metrics. `text_cols` is the width of the
/// preedit in cells (0 for the bare cursor cell reported to the input method).
pub(crate) fn preedit_area<'a>(
    panes: &[PaneView<'a>],
    insert_mode: bool,
    padding: u32,
    text_cols: usize,
) -> Option<([u32; 4], &'a FontMetrics)> {
    let pane = panes.iter().find(|p| p.is_active)?;
    let grid = pane.grid;
    let anchor = ime::preedit_anchor(
        insert_mode && pane.scroll_offset == 0,
        (grid.cursor_col, grid.cursor_row),
        grid.cols,
        grid.rows,
    );
    let m = pane.metrics;
    let rect = ime::cell_area(
        pane.rect,
        padding,
        m.cell_width,
        m.cell_height,
        anchor,
        text_cols,
    )?;
    Some((rect, m))
}

/// The tail of `text` that fits in `max_cols` cells (the end is where the
/// user is typing), and how many cells were dropped from the front.
fn visible_tail(text: &str, max_cols: usize) -> (&str, usize) {
    let mut used = 0;
    let mut start = text.len();
    for (i, c) in text.char_indices().rev() {
        let w = c.width().unwrap_or(0);
        if used + w > max_cols {
            break;
        }
        used += w;
        start = i;
    }
    (&text[start..], ime::text_cols(&text[..start]))
}

impl Renderer {
    /// Draw the composition inside `rect` (from `preedit_area`): opaque
    /// background, the text, an underline along the bottom and a caret at the
    /// input method's cursor.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_preedit(
        &mut self,
        buf: &mut [u32],
        bw: u32,
        bh: u32,
        rect: [u32; 4],
        preedit: &Preedit,
        m: &FontMetrics,
        theme: &ResolvedTheme,
    ) {
        let [x, y, w, h] = rect;
        if x >= bw || y >= bh || m.cell_width == 0 {
            return;
        }
        // Clip to the buffer so a row never wraps onto the next one.
        let (w, h) = (w.min(bw - x), h.min(bh - y));
        if w == 0 || h == 0 {
            return;
        }
        let fg = color_u32(theme.foreground);
        fill_rect(buf, bw, x, y, w, h, color_u32(theme.background));

        let max_cols = (w / m.cell_width) as usize;
        let (text, skipped) = visible_tail(&preedit.text, max_cols);
        let cap = self.glyphs.metrics('M', m.font_px, false).height as u32;
        let text_y = y + m.baseline.saturating_sub(cap);
        self.draw_str(buf, bw, bh, x, text_y, text, m.font_px, false, fg);

        let line = (h / 12).max(1);
        fill_rect(buf, bw, x, y + h - line, w, line, fg);

        if let Some(cols) = ime::cursor_cols(preedit)
            && cols >= skipped
        {
            let cx = x + ((cols - skipped) as u32).saturating_mul(m.cell_width);
            if cx < x + w {
                fill_rect(buf, bw, cx, y, line, h, color_u32(theme.cursor));
            }
        }
    }
}

#[cfg(test)]
#[path = "preedit_test.rs"]
mod tests;
