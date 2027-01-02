//! The tabs drawn as a sidebar on the left (`window.tab_position = "left"`).
//!
//! A list, not a row of badges: each tab is a full-width row with its number
//! in a fixed column and its name next to it. The active row is lifted off the
//! sidebar background and carries an accent bar on its left edge; a row under
//! the pointer is lifted a little less.

use crate::theme::ResolvedTheme;
use crate::ui::layout::{SIDE_TABS_W, STATUS_BAR_H};
use crate::ui::tabs::{TabBarLayout, TabMark, TabTitle};

use super::text::{Renderer, color_u32, fill_rect};

/// Height of one tab row, in logical pixels.
pub(crate) const SIDE_TAB_ROW_H: u32 = 28;
/// Space above the first row and below the last, in logical pixels.
const LIST_PAD_Y: u32 = 6;
/// Space between the sidebar's edges and the text, in logical pixels.
const ROW_PAD_X: u32 = 10;
/// Width of the bar on the left edge of the active (or failed) row, in
/// logical pixels.
const ACCENT_W: u32 = 3;
/// Diameter of the activity / bell dot, in logical pixels.
const MARK_DOT: u32 = 7;

/// Mixes `a` towards `b` by `pct` percent, channel by channel. Unlike `blend`
/// it is symmetric, so a light theme is shaded as much as a dark one is lit.
pub(super) fn mix(a: u32, b: u32, pct: u32) -> u32 {
    let pct = pct.min(100);
    let ch = |shift: u32| {
        let (x, y) = ((a >> shift) & 0xFF, (b >> shift) & 0xFF);
        ((x * (100 - pct) + y * pct + 50) / 100) << shift
    };
    0xFF00_0000 | ch(16) | ch(8) | ch(0)
}

/// A filled circle of diameter `d` with its bounding box at `(x, y)`.
fn fill_circle(buf: &mut [u32], bw: u32, x: u32, y: u32, d: u32, color: u32) {
    let d = d as i64;
    for row in 0..d {
        // Pixel centres of this row that fall inside the circle: a span
        // centred on the row.
        let dy = 2 * row + 1 - d;
        let span = (0..d)
            .filter(|col| (2 * col + 1 - d).pow(2) + dy * dy <= d * d)
            .count() as u32;
        let first = (d as u32 - span) / 2;
        fill_rect(buf, bw, x + first, y + row as u32, span, 1, color);
    }
}

/// The sidebar's colors, all derived from the theme.
struct SideColors {
    bg: u32,
    row_hover: u32,
    row_active: u32,
    accent: u32,
    separator: u32,
    /// Tab numbers and the overflow arrows.
    dim: u32,
    name: u32,
    name_active: u32,
    failed: u32,
    bell: u32,
}

impl SideColors {
    fn new(theme: &ResolvedTheme) -> Self {
        let (bg, fg) = (color_u32(theme.background), color_u32(theme.foreground));
        Self {
            bg: mix(bg, fg, 6),
            row_hover: mix(bg, fg, 12),
            row_active: mix(bg, fg, 18),
            accent: color_u32(theme.badge),
            separator: color_u32(theme.separator),
            dim: mix(bg, fg, 42),
            name: mix(bg, fg, 68),
            name_active: fg,
            failed: color_u32(theme.palette[1]),
            bell: color_u32(theme.palette[3]),
        }
    }
}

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
    is_active: bool,
    hovered: bool,
    mark: TabMark,
}

impl SideRow<'_> {
    /// Background lifted off the sidebar: the active row, or the one under
    /// the pointer.
    fn background(&self, c: &SideColors) -> Option<u32> {
        match (self.is_active, self.hovered) {
            (true, _) => Some(c.row_active),
            (false, true) => Some(c.row_hover),
            (false, false) => None,
        }
    }

    /// Bar on the left edge: the accent on the active row, red where a
    /// command failed.
    fn edge(&self, c: &SideColors) -> Option<u32> {
        match (self.is_active, self.mark) {
            (true, _) => Some(c.accent),
            (false, TabMark::Failed) => Some(c.failed),
            _ => None,
        }
    }

    /// Dot on the right: output or bell in a tab that is not in front.
    fn dot(&self, c: &SideColors) -> Option<u32> {
        match self.mark {
            TabMark::Activity => Some(c.failed),
            TabMark::Bell => Some(c.bell),
            TabMark::None | TabMark::Failed => None,
        }
    }

    /// Colors of the number and of the name.
    fn text(&self, c: &SideColors) -> (u32, u32) {
        match self.is_active {
            true => (c.accent, c.name_active),
            false => (c.dim, c.name),
        }
    }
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

    /// Text drawn on the row at `y`, vertically centred on its cap height and
    /// clipped to the row.
    #[allow(clippy::too_many_arguments)]
    fn draw_side_text(
        &mut self,
        buf: &mut [u32],
        width: u32,
        g: &SideGeom,
        (x, y): (u32, u32),
        s: &str,
        bold: bool,
        color: u32,
    ) {
        let cap_h = self.glyphs.metrics('M', g.fp, bold).height as u32;
        let text_y = y + g.row_h.saturating_sub(cap_h) / 2;
        self.draw_str(buf, width, y + g.row_h, x, text_y, s, g.fp, bold, color);
    }

    fn draw_side_row(
        &mut self,
        buf: &mut [u32],
        width: u32,
        g: &SideGeom,
        row: &SideRow,
        c: &SideColors,
    ) {
        // A `None` color is a zero-width fill: nothing is drawn.
        let mut fill = |x: u32, y: u32, w: u32, h: u32, color: Option<u32>| {
            let w = color.map_or(0, |_| w);
            fill_rect(buf, width, x, y, w, h, color.unwrap_or(0));
        };
        fill(0, row.y, g.row_w, g.row_h, row.background(c));
        let edge_w = g.accent_w.min(g.row_w);
        fill(0, row.y, edge_w, g.row_h, row.edge(c));

        // Output and bell: a dot on the right, centred on the row.
        let dot_y = row.y + g.row_h.saturating_sub(g.dot) / 2;
        let dot = row.dot(c).map_or(0, |_| g.dot);
        fill_circle(buf, width, g.dot_x, dot_y, dot, row.dot(c).unwrap_or(0));

        // Number, right-aligned in its column, and the name next to it.
        let (num_color, name_color) = row.text(c);
        let number = (row.index + 1).to_string();
        let num_x = g.num_x + g.num_cols.saturating_sub(number.len() as u32) * g.cw;
        self.draw_side_text(buf, width, g, (num_x, row.y), &number, false, num_color);
        let name = crate::ui::tabs::truncate_end(row.name, g.name_cols);
        let at = (g.name_x, row.y);
        self.draw_side_text(buf, width, g, at, &name, row.is_active, name_color);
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
        let c = SideColors::new(theme);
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
                is_active: *is_active,
                hovered: self.hovered_tab == Some(i),
                mark: *mark,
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
