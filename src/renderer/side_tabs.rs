//! The tabs drawn as a sidebar on the left (`window.tab_position = "left"`).

use crate::theme::ResolvedTheme;
use crate::ui::layout::{SIDE_TABS_W, STATUS_BAR_H, TAB_BAR_H};

use super::text::{Renderer, TabBadge, color_u32, dim_color, fill_rect};

impl Renderer {
    /// The tabs as a sidebar on the left: one row per tab, from the top of the
    /// window down to the status bar. Rows that do not fit scroll at whole-tab
    /// granularity, keeping the active tab on screen, with `↑` / `↓` rows
    /// standing in for the hidden ones.
    pub(super) fn draw_side_tabs(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        tabs: &[crate::ui::tabs::TabTitle],
        theme: &ResolvedTheme,
    ) {
        const MARGIN: u32 = 4;
        let row_h = self.scale.chrome(TAB_BAR_H);
        let side_w = self.scale.chrome(SIDE_TABS_W).min(width);
        let bar_h = height.saturating_sub(self.scale.chrome(STATUS_BAR_H));
        let fp = self.status_font_px();
        let cw = self.str_advance(fp, false).max(self.str_advance(fp, true));

        // Background, and the line between the sidebar and the panes.
        let bar_bg = dim_color(color_u32(theme.background), 0.75);
        fill_rect(buf, width, 0, 0, side_w, bar_h, bar_bg);
        fill_rect(
            buf,
            width,
            side_w.saturating_sub(1),
            0,
            1,
            bar_h,
            color_u32(theme.separator),
        );

        let mut layout = crate::ui::tabs::TabBarLayout::default();
        if tabs.is_empty() {
            self.tab_bar_layout = layout;
            return;
        }
        let active_idx = tabs.iter().position(|(_, a, _)| *a).unwrap_or(0);
        let heights = vec![row_h; tabs.len()];
        let avail = bar_h.saturating_sub(MARGIN * 2);
        let window = crate::ui::tabs::visible_tab_window(&heights, active_idx, avail, row_h);

        let inactive_text = color_u32(theme.palette[8]);
        let badge_w = side_w.saturating_sub(MARGIN * 2 + 1);
        // Columns a label may take: the badge minus its 6 px text inset on
        // each side.
        let max_cols = (badge_w.saturating_sub(12) / cw.max(1)) as usize;

        let mut cursor_y = MARGIN;
        if window.left_chevron {
            self.draw_str(
                buf,
                width,
                cursor_y + row_h,
                MARGIN + 6,
                cursor_y + 2,
                "↑",
                fp,
                false,
                inactive_text,
            );
            layout.left_chevron = Some((cursor_y, cursor_y + row_h));
            cursor_y += row_h;
        }

        for (i, (label, is_active, mark)) in tabs
            .iter()
            .enumerate()
            .take(window.last + 1)
            .skip(window.first)
        {
            let label = crate::ui::tabs::truncate_end(label, max_cols);
            let badge = TabBadge {
                x: MARGIN,
                y: cursor_y,
                w: badge_w,
                bar_h: row_h,
                label: &label,
                is_active: *is_active,
                mark: *mark,
            };
            self.draw_tab_badge(buf, width, &badge, fp, theme);
            layout.tabs.push((i, cursor_y, cursor_y + row_h));
            cursor_y += row_h;
        }

        if window.right_chevron {
            let chevron_y = bar_h.saturating_sub(MARGIN + row_h);
            layout.right_chevron = Some((chevron_y, chevron_y + row_h));
            self.draw_str(
                buf,
                width,
                chevron_y + row_h,
                MARGIN + 6,
                chevron_y + 2,
                "↓",
                fp,
                false,
                inactive_text,
            );
        }
        self.tab_bar_layout = layout;
    }
}

#[cfg(test)]
#[path = "side_tabs_test.rs"]
mod tests;
