//! The tabs drawn as a sidebar on the left (`window.tab_position = "left"`).
//!
//! A list, not a row of badges: each tab is a full-width row with its number
//! in a fixed column and its name next to it. The active row is lifted off the
//! sidebar background and carries an accent bar on its left edge; a row under
//! the pointer is lifted a little less.

use crate::theme::ResolvedTheme;
use crate::ui::layout::{SIDE_TABS_W, STATUS_BAR_H};
use crate::ui::tabs::{TabBarLayout, TabTitle};

use super::tab_style::{MARK_DOT, TabColors, TabLook, fill_circle, fill_some};
use super::text::{Renderer, fill_rect};

/// Height of one tab row, in logical pixels.
pub(crate) const SIDE_TAB_ROW_H: u32 = 28;
/// Space above the first row and below the last, in logical pixels.
const LIST_PAD_Y: u32 = 6;
/// Space between the sidebar's edges and the text, in logical pixels.
const ROW_PAD_X: u32 = 10;
/// Width of the bar on the left edge of the active (or failed) row, in
/// logical pixels.
const ACCENT_W: u32 = 3;

/// Where things go inside a row, in physical pixels.
struct SideGeom {
    /// Width of a row: the sidebar minus the separator line.
    row_w: u32,
    row_h: u32,
    fp: f32,
    /// Pen advance per character.
    cw: u32,
    accent_w: u32,
    num_x: u32,
    /// Columns of the number column: as many as the highest tab number needs.
    num_cols: u32,
    name_x: u32,
    /// Columns a name may take before it is cut with `…`.
    name_cols: usize,
    dot: u32,
    dot_x: u32,
}

/// One row to draw.
struct SideRow<'a> {
    index: usize,
    y: u32,
    name: &'a str,
    look: TabLook,
}

impl Renderer {
    fn side_geom(&self, side_w: u32, tab_count: usize) -> SideGeom {
        let fp = self.status_font_px();
        let cw = self
            .str_advance(fp, false)
            .max(self.str_advance(fp, true))
            .max(1);
        let pad = self.scale.chrome(ROW_PAD_X);
        let dot = self.scale.chrome(MARK_DOT);
        let row_w = side_w.saturating_sub(1);
        let num_cols = tab_count.max(1).to_string().len() as u32;
        let num_x = pad;
        let name_x = num_x + (num_cols + 1) * cw;
        // The dot's place is always kept free, so a name does not jump when a
        // marker appears.
        let dot_x = row_w.saturating_sub(pad + dot);
        let name_cols = (dot_x.saturating_sub(name_x + cw / 2) / cw) as usize;
        SideGeom {
            row_w,
            row_h: self.scale.chrome(SIDE_TAB_ROW_H),
            fp,
            cw,
            accent_w: self.scale.chrome(ACCENT_W),
            num_x,
            num_cols,
            name_x,
            name_cols,
            dot,
            dot_x,
        }
    }

    /// Text drawn on the row at `y`, vertically centred and clipped to it.
    #[allow(clippy::too_many_arguments)]
    fn draw_side_text(
        &mut self,
        buf: &mut [u32],
        width: u32,
        g: &SideGeom,
        at: (u32, u32),
        s: &str,
        bold: bool,
        color: u32,
    ) {
        self.draw_str_centred(buf, width, at, g.row_h, s, g.fp, bold, color);
    }

    fn draw_side_row(
        &mut self,
        buf: &mut [u32],
        width: u32,
        g: &SideGeom,
        row: &SideRow,
        c: &TabColors,
    ) {
        let look = row.look;
        fill_some(buf, width, [0, row.y, g.row_w, g.row_h], look.background(c));
        let edge_w = g.accent_w.min(g.row_w);
        fill_some(buf, width, [0, row.y, edge_w, g.row_h], look.edge(c));

        // Output and bell: a dot on the right, centred on the row.
        let dot_y = row.y + g.row_h.saturating_sub(g.dot) / 2;
        let dot = row.look.dot(c).map_or(0, |_| g.dot);
        fill_circle(
            buf,
            width,
            g.dot_x,
            dot_y,
            dot,
            row.look.dot(c).unwrap_or(0),
        );

        // Number, right-aligned in its column, and the name next to it.
        let (num_color, name_color) = row.look.text(c);
        let number = (row.index + 1).to_string();
        let num_x = g.num_x + g.num_cols.saturating_sub(number.len() as u32) * g.cw;
        self.draw_side_text(buf, width, g, (num_x, row.y), &number, false, num_color);
        let name = crate::ui::tabs::truncate_end(row.name, g.name_cols);
        let at = (g.name_x, row.y);
        self.draw_side_text(buf, width, g, at, &name, row.look.is_active, name_color);
    }

    /// The tabs as a sidebar on the left: one row per tab, from the top of the
    /// window down to the status bar. Rows that do not fit scroll at whole-tab
    /// granularity, keeping the active tab on screen, with `↑` / `↓` rows
    /// standing in for the hidden ones.
    pub(super) fn draw_side_tabs(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        tabs: &[TabTitle],
        theme: &ResolvedTheme,
    ) {
        let side_w = self.scale.chrome(SIDE_TABS_W).min(width);
        let bar_h = height.saturating_sub(self.scale.chrome(STATUS_BAR_H));
        let c = TabColors::new(theme);
        let g = self.side_geom(side_w, tabs.len());

        // Background, and the line between the sidebar and the panes.
        fill_rect(buf, width, 0, 0, side_w, bar_h, c.bg);
        fill_rect(buf, width, g.row_w, 0, side_w - g.row_w, bar_h, c.separator);

        let mut layout = TabBarLayout::default();
        if tabs.is_empty() {
            self.tab_bar_layout = layout;
            return;
        }
        let active_idx = tabs.iter().position(|(_, a, _)| *a).unwrap_or(0);
        let pad_y = self.scale.chrome(LIST_PAD_Y);
        let heights = vec![g.row_h; tabs.len()];
        let avail = bar_h.saturating_sub(pad_y * 2);
        let window = crate::ui::tabs::visible_tab_window(&heights, active_idx, avail, g.row_h);

        let mut cursor_y = pad_y;
        if window.left_chevron {
            self.draw_side_text(buf, width, &g, (g.name_x, cursor_y), "↑", false, c.dim);
            layout.left_chevron = Some((cursor_y, cursor_y + g.row_h));
            cursor_y += g.row_h;
        }

        for (i, (label, is_active, mark)) in tabs
            .iter()
            .enumerate()
            .take(window.last + 1)
            .skip(window.first)
        {
            let row = SideRow {
                index: i,
                y: cursor_y,
                name: crate::ui::tabs::side_tab_name(i, label),
                look: TabLook {
                    is_active: *is_active,
                    hovered: self.hovered_tab == Some(i),
                    mark: *mark,
                },
            };
            self.draw_side_row(buf, width, &g, &row, &c);
            layout.tabs.push((i, cursor_y, cursor_y + g.row_h));
            cursor_y += g.row_h;
        }

        if window.right_chevron {
            let chevron_y = bar_h.saturating_sub(pad_y + g.row_h);
            layout.right_chevron = Some((chevron_y, chevron_y + g.row_h));
            self.draw_side_text(buf, width, &g, (g.name_x, chevron_y), "↓", false, c.dim);
        }
        self.tab_bar_layout = layout;
    }
}

#[cfg(test)]
#[path = "side_tabs_test.rs"]
mod tests;
