//! Draws a row's ligatures over the plain row (`font.ligatures = true`).
//!
//! `render_row` has already drawn every cell with its own character. This
//! pass finds the runs of operators the font joins, repaints the background
//! of the cells whose glyph changes and draws the substituted glyphs. It is
//! only called when the option is on, so the plain path is the same either way.

use super::blit::blit_gray_glyph_span;
use super::ligature::{CellGlyph, is_ligature_char, split_runs};
use super::text::*;
use crate::input::InputMode;
use crate::terminal::Color;
use crate::theme::ResolvedTheme;

/// Everything that must be equal for two neighbouring cells to join.
#[derive(Clone, PartialEq)]
pub(super) struct RunStyle<'a> {
    bg32: u32,
    fg: Color,
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    overline: bool,
    blink: bool,
    selected: bool,
    in_match: bool,
    current_match: bool,
    url: Option<&'a str>,
}

/// The cell a cursor may be drawn in, whatever its blink phase. A ligature
/// never covers it, so text does not change shape as the cursor blinks.
pub(super) fn cursor_cell(
    pane_is_active: bool,
    scroll_offset: usize,
    mode: &InputMode,
    grid_cursor: (usize, usize),
) -> Option<(usize, usize)> {
    if !pane_is_active {
        return None;
    }
    match mode {
        InputMode::Visual {
            cur_col, cur_row, ..
        } => Some((*cur_col, *cur_row)),
        _ => (scroll_offset == 0).then_some(grid_cursor),
    }
}

impl Renderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_row_ligatures(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        pane: &PaneView,
        mode: &InputMode,
        m: &FontMetrics,
        dim_factor: f32,
        theme: &ResolvedTheme,
        sb_len: usize,
        selection_range: Option<(usize, usize, usize, usize)>,
        row: usize,
        bg_alpha: BgAlpha,
    ) {
        let [rx, ry, rw, rh] = pane.rect;
        let grid = pane.grid;
        let abs_row = sb_len.saturating_sub(pane.scroll_offset) + row;
        let row_match_lo = pane
            .search_matches
            .partition_point(|&(r, _, _)| r < abs_row);
        let pad = self.scale.chrome(crate::ui::layout::PANE_PADDING);
        let cell_y = ry + pad + row as u32 * m.cell_height;
        let base_x = rx + pad;
        let cursor = cursor_cell(
            pane.is_active,
            pane.scroll_offset,
            mode,
            (grid.cursor_col, grid.cursor_row),
        );

        let style_at = |col: usize| -> Option<RunStyle> {
            let cell = get_cell(grid, pane.scroll_offset, row, col);
            if !is_ligature_char(cell.c)
                || cell.wide
                || cell.wide_cont
                || !should_draw_glyph(cell, pane.blink_visible)
                || cursor == Some((col, row))
            {
                return None;
            }
            let cell_x = base_x + col as u32 * m.cell_width;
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
                return None;
            }
            let selected = is_cell_selected(selection_range, col, row);
            let (in_match, current_match) = search_highlight(
                pane.search_matches,
                pane.search_current,
                abs_row,
                col,
                row_match_lo,
            );
            let (bg32, fg) = resolve_cell_colors(
                cell,
                false,
                selected,
                in_match,
                current_match,
                pane.cursor_shape,
                grid.cursor_color,
                grid.selection_color,
                theme,
                bg_alpha,
            );
            Some(RunStyle {
                bg32,
                fg,
                bold: cell.bold,
                italic: cell.italic,
                underline: cell.underline,
                strikethrough: cell.strikethrough,
                overline: cell.overline,
                blink: cell.blink,
                selected,
                in_match,
                current_match,
                url: cell.url.as_ref().map(|u| u.as_str()),
            })
        };

        let runs = split_runs((0..grid.cols).map(&style_at));
        let mut text = String::new();
        for (start, len) in runs {
            let Some(style) = style_at(start) else {
                continue;
            };
            text.clear();
            text.extend(
                (start..start + len).map(|col| get_cell(grid, pane.scroll_offset, row, col).c),
            );
            let Some(glyphs) = self.glyphs.ligature(&text, style.bold, style.italic) else {
                continue;
            };

            let cell_x = |i: usize| base_x + (start + i) as u32 * m.cell_width;
            let changed = |i: &usize| glyphs.get(*i).is_some_and(|g| *g != CellGlyph::Keep);
            for i in (0..len).filter(changed) {
                let (x, w, h) = (cell_x(i), m.cell_width, m.cell_height);
                fill_rect(buf, buf_width, x, cell_y, w, h, style.bg32);
            }

            let fg32 = if pane.is_active {
                color_u32(style.fg)
            } else {
                dim_color(color_u32(style.fg), dim_factor)
            };
            // A glyph may reach over its run's other cells, never past them.
            let span = [cell_x(0), cell_x(len), ry + rh];
            for (i, glyph) in glyphs.iter().enumerate().take(len) {
                let CellGlyph::Glyph(id) = *glyph else {
                    continue;
                };
                let glyph = self
                    .glyphs
                    .get_indexed(id, m.font_px, style.bold, style.italic);
                let info = &glyph.info;
                let top = m.baseline as i32 - (info.height as i32 + info.ymin);
                blit_gray_glyph_span(
                    buf,
                    buf_width,
                    &info.bitmap,
                    info.width,
                    info.height,
                    cell_x(i) as i32 + glyph.xmin,
                    cell_y + top.max(0) as u32,
                    style.bg32,
                    fg32,
                    span,
                );
            }

            for i in (0..len).filter(changed) {
                draw_cell_decorations(
                    buf,
                    buf_width,
                    get_cell(grid, pane.scroll_offset, row, start + i),
                    cell_x(i),
                    cell_y,
                    m.cell_width,
                    style.fg,
                    m,
                    pane.rect,
                    theme,
                    pane.is_active,
                    dim_factor,
                    pane.hovered_url,
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "ligature_draw_test.rs"]
mod tests;
