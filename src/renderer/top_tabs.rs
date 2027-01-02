//! The tabs drawn as a bar along the top of the window (the default,
//! `window.tab_position = "top"`).
//!
//! Same look as the sidebar (`side_tabs.rs`), laid out in a row: tabs are
//! text on the bar, the active one is lifted and underlined with the accent,
//! and the one under the pointer is lifted a little less.

use crate::theme::ResolvedTheme;
use crate::ui::layout::TAB_BAR_H;
use crate::ui::tabs::{TabBarLayout, TabTitle};

use super::tab_style::{MARK_DOT, TabColors, TabLook, fill_circle, fill_some};
use super::text::{Renderer, fill_rect};

/// Space between a tab's edges and its label, in logical pixels.
const TAB_PAD_X: u32 = 8;
/// Space between two tabs, in logical pixels.
const TAB_GAP: u32 = 2;
/// Space between the bar's ends and the first and last tab, in logical pixels.
const BAR_MARGIN: u32 = 4;
/// Thickness of the line under the active (or failed) tab, in logical pixels.
pub(super) const TAB_LINE: u32 = 2;
/// Space between the activity / bell dot and the tab's right edge, in logical
/// pixels.
const DOT_INSET: u32 = 4;

/// Sizes shared by every tab of the bar, in physical pixels.
struct TopGeom {
    bar_h: u32,
    fp: f32,
    /// Pen advance per character.
    cw: u32,
    pad: u32,
    line: u32,
    dot: u32,
    dot_inset: u32,
}

/// One tab to draw.
struct TopTab<'a> {
    index: usize,
    x: u32,
    w: u32,
    label: &'a str,
    look: TabLook,
}

impl Renderer {
    fn top_geom(&self) -> TopGeom {
        let fp = self.status_font_px();
        TopGeom {
            bar_h: self.scale.chrome(TAB_BAR_H),
            fp,
            // The same value `draw_str` steps by. The glyph bitmap is narrower
            // than the advance, so sizing tabs with it would let the label run
            // past the tab's right edge.
            cw: self.str_advance(fp, false).max(self.str_advance(fp, true)),
            pad: self.scale.chrome(TAB_PAD_X),
            line: self.scale.chrome(TAB_LINE),
            dot: self.scale.chrome(MARK_DOT),
            dot_inset: self.scale.chrome(DOT_INSET),
        }
    }

    fn draw_top_tab(
        &mut self,
        buf: &mut [u32],
        width: u32,
        g: &TopGeom,
        tab: &TopTab,
        c: &TabColors,
    ) {
        // The lifted background stops above the bar's bottom line; the accent
        // (or failed) line replaces it under this tab.
        let look = tab.look;
        let body_h = g.bar_h.saturating_sub(1);
        fill_some(buf, width, [tab.x, 0, tab.w, body_h], look.background(c));
        let line_y = g.bar_h.saturating_sub(g.line);
        fill_some(buf, width, [tab.x, line_y, tab.w, g.line], look.edge(c));

        // Output and bell: a dot right of the label, centred on the bar. It
        // sits in the label's trailing space, so the tab keeps its width.
        let dot_x = tab.x + tab.w.saturating_sub(g.dot + g.dot_inset);
        let dot_y = g.bar_h.saturating_sub(g.dot) / 2;
        let dot = look.dot(c).map_or(0, |_| g.dot);
        fill_circle(buf, width, dot_x, dot_y, dot, look.dot(c).unwrap_or(0));

        // The number in its own color, then the name.
        let (num_color, name_color) = look.text(c);
        let (head, tail) = crate::ui::tabs::split_tab_label(tab.index, tab.label);
        let x = tab.x + g.pad;
        self.draw_str_centred(buf, width, (x, 0), g.bar_h, head, g.fp, false, num_color);
        let x = x + crate::ui::tabs::display_cols(head) as u32 * self.str_advance(g.fp, false);
        let bold = look.is_active;
        self.draw_str_centred(buf, width, (x, 0), g.bar_h, tail, g.fp, bold, name_color);
    }

    /// The tabs as a bar along the top. Tabs that do not fit scroll at
    /// whole-tab granularity, keeping the active tab on screen, with `‹` / `›`
    /// standing in for the hidden ones.
    pub(super) fn draw_tab_bar(
        &mut self,
        buf: &mut [u32],
        width: u32,
        tabs: &[TabTitle],
        theme: &ResolvedTheme,
    ) {
        let c = TabColors::new(theme);
        let g = self.top_geom();

        // Background, and the line between the bar and the panes.
        fill_rect(buf, width, 0, 0, width, g.bar_h, c.bg);
        fill_rect(buf, width, 0, g.bar_h - 1, width, 1, c.separator);

        let mut layout = TabBarLayout::default();
        if tabs.is_empty() {
            self.tab_bar_layout = layout;
            return;
        }
        let widths: Vec<u32> = tabs
            .iter()
            .map(|(label, _, _)| crate::ui::tabs::display_cols(label) as u32 * g.cw + g.pad * 2)
            .collect();
        let active_idx = tabs.iter().position(|(_, a, _)| *a).unwrap_or(0);

        // The same margin on both ends, so the rightmost tab or chevron is
        // not flush against the edge.
        let margin = self.scale.chrome(BAR_MARGIN);
        let gap = self.scale.chrome(TAB_GAP);
        let chevron_w = g.cw + 6;
        let avail = width.saturating_sub(margin * 2);
        let window = crate::ui::tabs::visible_tab_window(&widths, active_idx, avail, chevron_w);

        let mut cursor_x = margin;
        if window.left_chevron {
            self.draw_str_centred(buf, width, (cursor_x, 0), g.bar_h, "‹", g.fp, false, c.dim);
            layout.left_chevron = Some((cursor_x, cursor_x + chevron_w));
            cursor_x += chevron_w;
        }

        for (i, (label, is_active, mark)) in tabs
            .iter()
            .enumerate()
            .take(window.last + 1)
            .skip(window.first)
        {
            let tab = TopTab {
                index: i,
                x: cursor_x,
                w: widths[i],
                label,
                look: TabLook {
                    is_active: *is_active,
                    hovered: self.hovered_tab == Some(i),
                    mark: *mark,
                },
            };
            self.draw_top_tab(buf, width, &g, &tab, &c);
            layout.tabs.push((i, cursor_x, cursor_x + widths[i]));
            cursor_x += widths[i] + gap;
        }

        if window.right_chevron {
            let x = width.saturating_sub(margin + chevron_w);
            layout.right_chevron = Some((x, x + chevron_w));
            self.draw_str_centred(buf, width, (x, 0), g.bar_h, "›", g.fp, false, c.dim);
        }
        self.tab_bar_layout = layout;
    }
}

#[cfg(test)]
#[path = "top_tabs_test.rs"]
mod tests;
