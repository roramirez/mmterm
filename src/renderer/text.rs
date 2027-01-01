use super::blit::{blit_color_glyph, blit_glyph_pixels, blit_gray_glyph};
pub(super) use super::draw_fns::*;
use super::glyph::GlyphCache;
use crate::dpi::Physical;
use crate::input::InputMode;
use crate::terminal::grid::{Cell, CursorShape, ShellState};
use crate::terminal::marks;
use crate::terminal::sixel::SixelImage;
use crate::terminal::{Color, Grid};
use crate::theme::ResolvedTheme;
use crate::ui::layout::{PANE_PADDING, STATUS_BAR_H, TAB_BAR_H};
use unicode_width::UnicodeWidthChar;

/// Second logical UI-chrome font; physical = STATUS_FONT_LOGICAL × scale,
/// scaled like the terminal font (spec §5.4).
pub(crate) const STATUS_FONT_LOGICAL: f32 = 13.0;
const BADGE_PAD_X: u32 = 8;
// Dark color for text rendered on bright-colored badges (readable on any saturated hue).
const BADGE_FG: u32 = 0xff_11_11_1d;

/// What the status bar should show about updates (passed in by the app each frame).
pub enum UpdateBadge {
    /// A newer version is available (clickable on macOS). e.g. Available("0.7.0").
    Available(String),
    /// An update was applied; prompt to restart (Linux). e.g. Applied("0.7.0").
    Applied(String),
}

pub struct PaneView<'a> {
    pub grid: &'a Grid,
    pub rect: [u32; 4],
    pub scroll_offset: usize,
    pub is_active: bool,
    pub show_cursor: bool,
    /// When false, cells with `cell.blink` have their glyph hidden (off phase).
    pub blink_visible: bool,
    /// Match positions (abs_row, start_col, len) sorted by abs_row. abs_row = scrollback_len + grid_row.
    pub search_matches: &'a [(usize, usize, usize)],
    pub search_current: Option<usize>,
    /// URL currently hovered by the mouse; only cells with this URL get an underline.
    pub hovered_url: Option<&'a str>,
    /// Cursor shape requested by the running program via DECSCUSR.
    pub cursor_shape: CursorShape,
    /// Per-pane cell metrics (font size is per-pane, not per-tab).
    pub metrics: &'a FontMetrics,
}

/// Cell layout metrics derived from a specific font size.
/// Stored per-tab so each tab can have its own font size without
/// affecting the global config or other tabs.
#[derive(Clone, Debug)]
pub struct FontMetrics {
    pub font_px: f32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub baseline: u32,
}

/// Cell height and baseline for a font's natural line extent: the row is the
/// extent rounded up, with the leftover fraction split above and below.
pub(super) fn natural_cell(ascent: f32, descent: f32) -> (u32, u32) {
    let extent = ascent + descent;
    let cell_height = extent.ceil().max(1.0);
    let baseline = (ascent + (cell_height - extent) / 2.0).round();
    (cell_height as u32, baseline.max(0.0) as u32)
}

impl FontMetrics {
    /// Compute cell metrics for a PHYSICAL pixel size. Always pass scale.px(logical) — never a raw logical value.
    pub fn compute(glyphs: &mut GlyphCache, font_px: Physical) -> Self {
        let m = glyphs.metrics('M', font_px.0, false);
        let cell_width = m.advance_width.ceil() as u32;
        let ascender = m.height as u32;
        let g = glyphs.metrics('g', font_px.0, false);
        let descender = ((-g.ymin).max(0)) as u32;
        let (cell_height, baseline) = match glyphs.natural_line_extent(font_px.0) {
            Some((ascent, descent)) => natural_cell(ascent, descent),
            None => (ascender + descender + 2, ascender + 1),
        };
        log::info!(
            "FontMetrics at {}px: cell={}x{} baseline={}",
            font_px.0,
            cell_width,
            cell_height,
            baseline
        );
        Self {
            font_px: font_px.0,
            cell_width: cell_width.max(1),
            cell_height: cell_height.max(1),
            baseline,
        }
    }

    pub fn grid_size_for(&self, w: u32, h: u32) -> (usize, usize) {
        (
            (w / self.cell_width).max(1) as usize,
            (h / self.cell_height).max(1) as usize,
        )
    }
}

/// Side of the square tab marker (activity, bell), in logical pixels.
pub(super) const TAB_MARK_DOT: u32 = 7;
/// Thickness of the failed-command line under a tab, in logical pixels.
pub(super) const TAB_MARK_LINE: u32 = 3;

/// One tab's geometry and content, passed to `draw_tab_badge`.
struct TabBadge<'a> {
    x: u32,
    w: u32,
    bar_h: u32,
    label: &'a str,
    is_active: bool,
    mark: crate::ui::tabs::TabMark,
}

pub struct Renderer {
    #[allow(dead_code)] // config-default reference; not used for layout (see doc/LLMs.md)
    pub font_px: f32, // default from config (reference only)
    pub glyphs: GlyphCache,
    /// Pixel rect [x, y, w, h] of the update badge drawn last frame, or None.
    /// Set by draw_status_bar; read by the app for click hit-testing.
    pub update_badge_rect: Option<[u32; 4]>,
    /// Where the tab bar drew its tabs and chevrons last frame. Set by
    /// draw_tab_bar; read by the app for click hit-testing.
    pub tab_bar_layout: crate::ui::tabs::TabBarLayout,
    /// Current display scale. Set by render_ops::redraw() and handle_scale_changed()
    /// before any draw so all chrome math derives physical px from this value.
    pub scale: crate::dpi::Scale,
}

fn apply_bell_flash(
    buf: &mut [u32],
    buf_width: u32,
    buf_height: u32,
    color: u32,
    intensity: f32,
    tab_h: u32,
    status_h: u32,
) {
    let alpha = (intensity * 55.0).round().clamp(0.0, 255.0) as u8;
    let content_top = tab_h;
    let content_bot = buf_height.saturating_sub(status_h);
    for y in content_top..content_bot {
        for x in 0..buf_width {
            let idx = (y * buf_width + x) as usize;
            if idx < buf.len() {
                buf[idx] = blend(buf[idx], color, alpha);
            }
        }
    }
}

impl Renderer {
    pub fn new(font_family: &str, font_px: f32) -> Self {
        let glyphs = GlyphCache::new(font_family);
        Self {
            font_px,
            glyphs,
            update_badge_rect: None,
            tab_bar_layout: Default::default(),
            scale: crate::dpi::Scale::new(1.0),
        }
    }

    /// Physical chrome font size for the current frame (scaled like the terminal font).
    pub(crate) fn status_font_px(&self) -> f32 {
        self.scale.px(crate::dpi::Logical(STATUS_FONT_LOGICAL)).0
    }

    /// Callers pass scale.px(logical_font_size) — never a raw config value.
    pub fn make_metrics(&mut self, px: Physical) -> FontMetrics {
        FontMetrics::compute(&mut self.glyphs, px)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        buf_height: u32,
        panes: &[PaneView],
        separators: &[[u32; 4]],
        mode: &InputMode,
        passthrough: bool,
        tab_titles: &[crate::ui::tabs::TabTitle],
        search_total: usize,
        search_current: usize,
        search_case_insensitive: bool,
        right_text: Option<&str>,
        pane_title: Option<&str>,
        inactive_dim: f32,
        bell_flash_intensity: Option<f32>,
        visual_bell: bool,
        is_logging: bool,
        shell_state: ShellState,
        last_exit_code: Option<i32>,
        theme: &ResolvedTheme,
        update_badge: Option<&UpdateBadge>,
        hovered_url: Option<&str>,
        opacity: f32,
    ) {
        let bg_alpha = (opacity.clamp(0.0, 1.0) * 255.0) as u8;
        let bg_fill = panes
            .first()
            .map(|p| p.grid.default_bg)
            .unwrap_or(theme.background);
        buf.fill(color_u32_with_alpha(bg_fill, bg_alpha));

        for pane in panes {
            self.draw_pane(
                buf,
                buf_width,
                pane,
                mode,
                pane.metrics,
                inactive_dim,
                theme,
                bg_alpha,
            );
        }

        // Draw separators
        let sep_color = color_u32(theme.separator);
        for &[sx, sy, sw, sh] in separators {
            fill_rect(buf, buf_width, sx, sy, sw, sh, sep_color);
        }

        if visual_bell && let Some(intensity) = bell_flash_intensity {
            apply_bell_flash(
                buf,
                buf_width,
                buf_height,
                color_u32(theme.foreground),
                intensity,
                self.scale.chrome(TAB_BAR_H),
                self.scale.chrome(STATUS_BAR_H),
            );
        }

        self.draw_tab_bar(buf, buf_width, tab_titles, theme);
        self.draw_status_bar(
            buf,
            buf_width,
            buf_height,
            mode,
            passthrough,
            search_total,
            search_current,
            search_case_insensitive,
            right_text,
            pane_title,
            bell_flash_intensity.is_some(),
            is_logging,
            shell_state,
            last_exit_code,
            theme,
            update_badge,
            hovered_url,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pane(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        pane: &PaneView,
        mode: &InputMode,
        m: &FontMetrics,
        dim_factor: f32,
        theme: &ResolvedTheme,
        bg_alpha: u8,
    ) {
        let grid = pane.grid;
        let bg_alpha = BgAlpha {
            alpha: bg_alpha,
            default_bg: grid.default_bg,
        };

        // Pre-fill gutter pixels so they match the pane background.
        fill_pane_background(
            buf,
            buf_width,
            pane.rect,
            color_u32_with_alpha(grid.default_bg, bg_alpha.alpha),
        );

        let selection_range = if pane.is_active {
            match mode {
                InputMode::Visual {
                    start_col,
                    start_row,
                    cur_col,
                    cur_row,
                    anchored: true,
                    linewise,
                } => {
                    if *linewise {
                        // Linewise: normalize to whole rows so the rest of the
                        // pipeline stays characterwise-only.
                        Some((0, *start_row, grid.cols.saturating_sub(1), *cur_row))
                    } else {
                        Some((*start_col, *start_row, *cur_col, *cur_row))
                    }
                }
                _ => None,
            }
        } else {
            None
        };

        let sb_len = grid.scrollback.len();

        for row in 0..grid.rows {
            self.render_row(
                buf,
                buf_width,
                pane,
                mode,
                m,
                dim_factor,
                theme,
                sb_len,
                selection_range,
                row,
                bg_alpha,
            );
        }

        draw_scrollbar(
            buf,
            buf_width,
            pane.rect,
            grid.rows,
            sb_len,
            pane.scroll_offset,
            theme,
            self.scale,
        );

        // Images are only shown at live view; col/row coords are meaningless when scrolled.
        if pane.scroll_offset == 0 {
            draw_images(
                buf,
                buf_width,
                pane.rect,
                &grid.images,
                m,
                self.scale.chrome(PANE_PADDING),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_glyph(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        cell: &Cell,
        cell_x: u32,
        cell_y: u32,
        draw_w: u32,
        fg: Color,
        bg32: u32,
        pane_is_active: bool,
        dim_factor: f32,
        m: &FontMetrics,
        clip: [u32; 4],
    ) {
        let Some(mark_id) = cell.marks else {
            self.draw_char_glyph(
                buf,
                buf_width,
                cell,
                cell.c,
                false,
                cell_x,
                cell_y,
                draw_w,
                fg,
                bg32,
                pane_is_active,
                dim_factor,
                m,
                clip,
            );
            return;
        };
        // Base with combining marks: draw the precomposed character when there
        // is one, then any mark left over on top of the same cell.
        let (base, overlay) = marks::compose(cell.c, marks::text(mark_id));
        if base != ' ' {
            self.draw_char_glyph(
                buf,
                buf_width,
                cell,
                base,
                false,
                cell_x,
                cell_y,
                draw_w,
                fg,
                bg32,
                pane_is_active,
                dim_factor,
                m,
                clip,
            );
        }
        for mark in overlay {
            // A mark no font has would draw a tofu box over the base.
            if !self.glyphs.has_glyph(mark) {
                continue;
            }
            self.draw_char_glyph(
                buf,
                buf_width,
                cell,
                mark,
                true,
                cell_x,
                cell_y,
                draw_w,
                fg,
                bg32,
                pane_is_active,
                dim_factor,
                m,
                clip,
            );
        }
    }

    /// Draw the glyph of `c` in the cell at (`cell_x`, `cell_y`) with the
    /// cell's bold/italic attributes. `centered` places the glyph in the
    /// middle of the cell instead of at its left edge; combining marks use it
    /// because their bitmap carries no horizontal offset of its own.
    #[allow(clippy::too_many_arguments)]
    fn draw_char_glyph(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        cell: &Cell,
        c: char,
        centered: bool,
        cell_x: u32,
        cell_y: u32,
        draw_w: u32,
        fg: Color,
        bg32: u32,
        pane_is_active: bool,
        dim_factor: f32,
        m: &FontMetrics,
        clip: [u32; 4],
    ) {
        let info = self.glyphs.get(c, m.font_px, cell.bold, cell.italic);
        let glyph_top = m.baseline as i32 - (info.height as i32 + info.ymin);
        let y_offset = glyph_top.max(0) as u32;
        let x_base = if (info.color || centered) && info.width < draw_w {
            cell_x + (draw_w - info.width) / 2
        } else {
            cell_x
        };
        if info.color {
            blit_color_glyph(
                buf,
                buf_width,
                &info.bitmap,
                info.width,
                info.height,
                x_base,
                cell_y,
                y_offset,
                bg32,
                pane_is_active,
                dim_factor,
                clip,
            );
        } else {
            let fg32 = if pane_is_active {
                color_u32(fg)
            } else {
                dim_color(color_u32(fg), dim_factor)
            };
            blit_gray_glyph(
                buf,
                buf_width,
                &info.bitmap,
                info.width,
                info.height,
                x_base,
                cell_y,
                y_offset,
                bg32,
                fg32,
                clip,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_row(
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
        // Precompute row-invariant values used in the tight cell loop.
        let pad = self.scale.chrome(PANE_PADDING);
        let cell_y = ry + pad + row as u32 * m.cell_height;
        let base_x = rx + pad;
        let cursor_color_u32 = color_u32(grid.cursor_color);

        let mut col = 0usize;
        while col < grid.cols {
            let cell = get_cell(grid, pane.scroll_offset, row, col);

            if cell.wide_cont {
                col += 1;
                continue;
            }

            let cell_cols = if cell.wide { 2u32 } else { 1u32 };
            let draw_w = cell_cols * m.cell_width;
            let cell_x = base_x + col as u32 * m.cell_width;

            if cell_out_of_pane_bounds(cell_x, cell_y, draw_w, m.cell_height, rx, ry, rw, rh, pad) {
                col += cell_cols as usize;
                continue;
            }

            let is_cursor = is_cell_cursor(pane, mode, col, row, grid);
            let is_selected = is_cell_selected(selection_range, col, row);

            let (in_match, is_current_match) = search_highlight(
                pane.search_matches,
                pane.search_current,
                abs_row,
                col,
                row_match_lo,
            );

            let (bg32, fg) = resolve_cell_colors(
                cell,
                is_cursor,
                is_selected,
                in_match,
                is_current_match,
                pane.cursor_shape,
                grid.cursor_color,
                grid.selection_color,
                theme,
                bg_alpha,
            );

            self.draw_cell(
                buf,
                buf_width,
                pane,
                cell,
                cell_x,
                cell_y,
                draw_w,
                is_cursor,
                bg32,
                fg,
                m,
                cursor_color_u32,
                dim_factor,
                theme,
            );

            col += cell_cols as usize;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cell(
        &mut self,
        buf: &mut [u32],
        buf_width: u32,
        pane: &PaneView,
        cell: &Cell,
        cell_x: u32,
        cell_y: u32,
        draw_w: u32,
        is_cursor: bool,
        bg32: u32,
        fg: Color,
        m: &FontMetrics,
        cursor_color: u32,
        dim_factor: f32,
        theme: &ResolvedTheme,
    ) {
        fill_rect(buf, buf_width, cell_x, cell_y, draw_w, m.cell_height, bg32);
        if should_draw_glyph(cell, pane.blink_visible) {
            self.draw_glyph(
                buf,
                buf_width,
                cell,
                cell_x,
                cell_y,
                draw_w,
                fg,
                bg32,
                pane.is_active,
                dim_factor,
                m,
                pane.rect,
            );
        }
        draw_cell_decorations(
            buf,
            buf_width,
            cell,
            cell_x,
            cell_y,
            draw_w,
            fg,
            m,
            pane.rect,
            theme,
            pane.is_active,
            dim_factor,
            pane.hovered_url,
        );
        if is_cursor && pane.cursor_shape != CursorShape::Block {
            draw_cursor_overlay(
                buf,
                buf_width,
                pane.cursor_shape,
                cell_x,
                cell_y,
                draw_w,
                cursor_color,
                m,
                pane.rect,
            );
        }
    }

    fn draw_tab_bar(
        &mut self,
        buf: &mut [u32],
        width: u32,
        tabs: &[crate::ui::tabs::TabTitle],
        theme: &ResolvedTheme,
    ) {
        let tab_h = self.scale.chrome(TAB_BAR_H);
        let bar_bg = dim_color(color_u32(theme.background), 0.75);
        let sep_col = color_u32(theme.separator);
        let fp = self.status_font_px();
        // Pen advance per character, the same value `draw_str` steps by. The
        // glyph bitmap width is narrower than the advance, so sizing badges
        // with it lets the label run past the badge's right edge.
        let cw = self.str_advance(fp, false).max(self.str_advance(fp, true));

        // Background
        fill_rect(buf, width, 0, 0, width, tab_h, bar_bg);
        // Bottom separator
        fill_rect(buf, width, 0, tab_h - 1, width, 1, sep_col);

        let inactive_text = color_u32(theme.palette[8]);

        // Natural width of every tab (same formula as the draw loop below).
        let widths: Vec<u32> = tabs
            .iter()
            .map(|(label, _, _)| crate::ui::tabs::display_cols(label) as u32 * cw + 12)
            .collect();
        let mut layout = crate::ui::tabs::TabBarLayout::default();
        if widths.is_empty() {
            self.tab_bar_layout = layout;
            return;
        }
        let active_idx = tabs.iter().position(|(_, a, _)| *a).unwrap_or(0);

        // Scroll the strip (whole-tab granularity) so the active tab stays
        // visible. The left margin starts at x=4; reserve a symmetric right
        // margin so the rightmost tab/chevron is not flush against the edge.
        const MARGIN: u32 = 4;
        let chevron_w = cw + 6;
        let avail = width.saturating_sub(MARGIN * 2);
        let window = crate::ui::tabs::visible_tab_window(&widths, active_idx, avail, chevron_w);

        let mut cursor_x = MARGIN;
        if window.left_chevron {
            self.draw_str(
                buf,
                width,
                tab_h,
                cursor_x,
                2,
                "‹",
                fp,
                false,
                inactive_text,
            );
            layout.left_chevron = Some((cursor_x, cursor_x + chevron_w));
            cursor_x += chevron_w;
        }

        for i in window.first..=window.last {
            let (label, is_active, mark) = &tabs[i];
            let badge = TabBadge {
                x: cursor_x,
                w: widths[i],
                bar_h: tab_h,
                label,
                is_active: *is_active,
                mark: *mark,
            };
            self.draw_tab_badge(buf, width, &badge, fp, theme);
            layout.tabs.push((i, cursor_x, cursor_x + widths[i]));
            cursor_x += widths[i] + 2;
        }

        if window.right_chevron {
            let chevron_x = width.saturating_sub(MARGIN + chevron_w);
            layout.right_chevron = Some((chevron_x, chevron_x + chevron_w));
            self.draw_str(
                buf,
                width,
                tab_h,
                chevron_x,
                2,
                "›",
                fp,
                false,
                inactive_text,
            );
        }
        self.tab_bar_layout = layout;
    }

    fn draw_tab_badge(
        &mut self,
        buf: &mut [u32],
        width: u32,
        badge: &TabBadge,
        fp: f32,
        theme: &ResolvedTheme,
    ) {
        let (badge_bg, text_color) = if badge.is_active {
            (color_u32(theme.badge), BADGE_FG)
        } else {
            (
                dim_color(color_u32(theme.background), 0.85),
                color_u32(theme.palette[8]),
            )
        };

        // Badge fill
        fill_rect(buf, width, badge.x, 2, badge.w, badge.bar_h - 4, badge_bg);

        // Label, vertically centred on its cap height inside the badge
        // (`draw_str` puts the top of a capital at `y`).
        let cap_h = self.glyphs.metrics('M', fp, badge.is_active).height as u32;
        let badge_h = badge.bar_h.saturating_sub(4);
        let label_y = 2 + badge_h.saturating_sub(cap_h) / 2;
        self.draw_str(
            buf,
            width,
            badge.bar_h,
            badge.x + 6,
            label_y,
            badge.label,
            fp,
            badge.is_active,
            text_color,
        );

        // Marker for an inactive tab, by what happened in it. Sizes are in
        // logical pixels so the marker stays readable on HiDPI displays.
        use crate::ui::tabs::TabMark;
        let dot = self.scale.chrome(TAB_MARK_DOT);
        let inset = self.scale.chrome(2);
        let dot_x = badge.x + badge.w.saturating_sub(dot + inset);
        let dot_y = 2 + inset;
        match badge.mark {
            TabMark::None => {}
            // Output: red square in the top-right corner.
            TabMark::Activity => {
                fill_rect(
                    buf,
                    width,
                    dot_x,
                    dot_y,
                    dot,
                    dot,
                    color_u32(theme.palette[1]),
                );
            }
            // Bell: the same square in yellow.
            TabMark::Bell => {
                fill_rect(
                    buf,
                    width,
                    dot_x,
                    dot_y,
                    dot,
                    dot,
                    color_u32(theme.palette[3]),
                );
            }
            // Failed command: a red line along the bottom of the badge.
            TabMark::Failed => {
                let line = self.scale.chrome(TAB_MARK_LINE);
                let y = badge.bar_h.saturating_sub(2 + line);
                fill_rect(
                    buf,
                    width,
                    badge.x,
                    y,
                    badge.w,
                    line,
                    color_u32(theme.palette[1]),
                );
            }
        }
    }

    /// Horizontal pen advance `draw_str` uses per character at `px`.
    fn str_advance(&self, px: f32, bold: bool) -> u32 {
        self.glyphs.metrics('M', px, bold).advance_width.ceil() as u32
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_str(
        &mut self,
        buf: &mut [u32],
        bw: u32,
        bh: u32,
        mut x: u32,
        y: u32,
        s: &str,
        px: f32,
        bold: bool,
        color: u32,
    ) {
        let m_metrics = self.glyphs.metrics('M', px, bold);
        let advance = self.str_advance(px, bold);
        let ascender = m_metrics.height as u32;
        let baseline = ascender;
        for c in s.chars() {
            let info = self.glyphs.get(c, px, bold, false);
            let (gw, gh) = (info.width, info.height);
            let glyph_top = baseline as i32 - (gh as i32 + info.ymin);
            let cy = (y as i32 + glyph_top).max(0) as u32;
            blit_glyph_pixels(buf, bw, bh, x, cy, gw, gh, &info.bitmap, color);
            // Wide characters (CJK, emoji) take two cells, zero-width ones none.
            x += advance * c.width().unwrap_or(1) as u32;
        }
    }

    /// Draws a filled badge rectangle followed by a label glyphs inside it.
    #[allow(clippy::too_many_arguments)]
    fn draw_status_badge(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        x: u32,
        y: u32,
        badge_w: u32,
        badge_h: u32,
        label: &str,
        badge_color: u32,
        fg: u32,
        char_w: u32,
        px: f32,
        badge_pad: u32,
    ) {
        fill_rect(buf, width, x, y, badge_w, badge_h, badge_color);
        self.draw_badge_label(
            buf,
            width,
            height,
            x + badge_pad,
            y,
            badge_h,
            char_w,
            label,
            badge_color,
            fg,
            px,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_status_bar(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        mode: &InputMode,
        passthrough: bool,
        search_total: usize,
        search_current: usize,
        search_case_insensitive: bool,
        right_text: Option<&str>,
        pane_title: Option<&str>,
        bell_active: bool,
        is_logging: bool,
        shell_state: ShellState,
        last_exit_code: Option<i32>,
        theme: &ResolvedTheme,
        update_badge: Option<&UpdateBadge>,
        hovered_url: Option<&str>,
    ) {
        let status_h = self.scale.chrome(STATUS_BAR_H);
        let badge_pad = self.scale.chrome(BADGE_PAD_X);
        let bar_y = height.saturating_sub(status_h);
        let bar_bg = dim_color(color_u32(theme.background), 0.85);
        let sep_color = color_u32(theme.separator);

        fill_rect(buf, width, 0, bar_y, width, height - bar_y, bar_bg);
        if bar_y > 0 {
            fill_rect(buf, width, 0, bar_y, width, 1, sep_color);
        }

        let (label, badge_color) = mode_style(mode, passthrough, theme);
        let badge_fg = BADGE_FG;
        let px = self.status_font_px();
        let char_w = self.glyphs.rasterize('M', px, true).1;
        let badge_w = label.len() as u32 * char_w + badge_pad * 2;
        let badge_h = status_h - 4;
        let badge_x = 8u32;
        let badge_y = bar_y + 2;

        self.draw_status_badge(
            buf,
            width,
            height,
            badge_x,
            badge_y,
            badge_w,
            badge_h,
            label,
            badge_color,
            badge_fg,
            char_w,
            px,
            badge_pad,
        );

        // Show search query and match count next to the badge.
        self.draw_search_info(
            buf,
            width,
            height,
            mode,
            search_total,
            search_current,
            search_case_insensitive,
            badge_x + badge_w + 10,
            badge_y + 2,
            px,
            color_u32(theme.palette[15]),
        );

        // Left-cluster secondary indicators — laid out with a running x cursor so
        // REC / bell / prompt / exit-code badges never overlap.
        let mut left_x = badge_x + badge_w + 8;

        // Show ● REC badge when session logging is active.
        if is_logging {
            let rec_label = "\u{25cf} REC";
            let rec_w = rec_label.len() as u32 * char_w + badge_pad * 2;
            let rec_color = color_u32(theme.palette[1]); // red/pink
            self.draw_status_badge(
                buf, width, height, left_x, badge_y, rec_w, badge_h, rec_label, rec_color,
                badge_fg, char_w, px, badge_pad,
            );
            left_x += rec_w + 4;
        }

        // Show "●" bell indicator when BEL was recently received.
        if bell_active {
            self.draw_str(
                buf,
                width,
                height,
                left_x,
                badge_y + 2,
                "\u{25cf}",
                px,
                false,
                color_u32(theme.palette[3]),
            );
            left_x += char_w + 6;
        }

        // Show "›" prompt indicator (OSC 133 B — shell waiting for input).
        if shell_state == ShellState::Prompt {
            self.draw_str(
                buf,
                width,
                height,
                left_x,
                badge_y + 2,
                "\u{203a}",
                px,
                false,
                color_u32(theme.palette[6]),
            );
            left_x += char_w + 6;
        }

        // Show "✗ N" badge when the last command (OSC 133 D) exited non-zero.
        if let Some(code) = last_exit_code
            && code != 0
        {
            let label = format!("\u{2717} {code}");
            let ecode_w = label.chars().count() as u32 * char_w + badge_pad * 2;
            let ecode_color = color_u32(theme.palette[1]);
            self.draw_status_badge(
                buf,
                width,
                height,
                left_x,
                badge_y,
                ecode_w,
                badge_h,
                &label,
                ecode_color,
                badge_fg,
                char_w,
                px,
                badge_pad,
            );
        }

        // Show the hovered link's URL centered in the status bar when hovering a
        // link; otherwise fall back to the pane OSC title (both suppressed during
        // search). A hovered link is transient and more useful than the title.
        self.draw_pane_title_centered(
            buf,
            width,
            height,
            mode,
            hovered_url.or(pane_title),
            badge_y,
            char_w,
            px,
            color_u32(theme.palette[8]),
        );

        // Show right-aligned status bar segments (pwd, date, etc.).
        self.draw_right_status(
            buf,
            width,
            height,
            right_text,
            badge_y,
            char_w,
            px,
            color_u32(theme.palette[8]),
        );

        self.update_badge_rect = None;
        if let Some(badge) = update_badge {
            let (text, color) = match badge {
                UpdateBadge::Available(v) => (format!("\u{2191}{v}"), color_u32(theme.palette[2])),
                UpdateBadge::Applied(v) => {
                    (format!("\u{21bb}{v} restart"), color_u32(theme.palette[3]))
                }
            };
            let w = text.chars().count() as u32 * char_w + badge_pad * 2;
            let x = width.saturating_sub(w + 8);
            self.draw_status_badge(
                buf, width, height, x, badge_y, w, badge_h, &text, color, BADGE_FG, char_w, px,
                badge_pad,
            );
            self.update_badge_rect = Some([x, badge_y, w, badge_h]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_search_info(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        mode: &InputMode,
        search_total: usize,
        search_current: usize,
        case_insensitive: bool,
        x: u32,
        y: u32,
        px: f32,
        color: u32,
    ) {
        if let InputMode::Search { query, history_pos } = mode {
            let ci = if case_insensitive { "  [i]" } else { "" };
            let base = if query.is_empty() {
                format!("/{ci}")
            } else if search_total == 0 {
                format!("/{query}  [no matches]{ci}")
            } else {
                format!("/{query}  [{}/{}]{ci}", search_current + 1, search_total)
            };
            let info = if let Some((pos, len)) = history_pos {
                format!("{base}  [hist {}/{}]", pos + 1, len)
            } else {
                base
            };
            self.draw_str(buf, width, height, x, y, &info, px, false, color);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pane_title_centered(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        mode: &InputMode,
        pane_title: Option<&str>,
        badge_y: u32,
        char_w: u32,
        px: f32,
        color: u32,
    ) {
        if !matches!(mode, InputMode::Search { .. })
            && let Some(title) = pane_title
        {
            // Reserve a small horizontal margin so the text never touches the
            // left/right clusters, then truncate over-long text with an ellipsis.
            let max_chars = (width / char_w).saturating_sub(2) as usize;
            if max_chars == 0 {
                return;
            }
            let title = truncate_middle_ellipsis(title, max_chars);
            let title_w = title.chars().count() as u32 * char_w;
            if title_w < width {
                let title_x = (width - title_w) / 2;
                self.draw_str(
                    buf,
                    width,
                    height,
                    title_x,
                    badge_y + 2,
                    &title,
                    px,
                    false,
                    color,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_right_status(
        &mut self,
        buf: &mut [u32],
        width: u32,
        height: u32,
        right_text: Option<&str>,
        badge_y: u32,
        char_w: u32,
        px: f32,
        color: u32,
    ) {
        if let Some(text) = right_text {
            let text_w = text.len() as u32 * char_w;
            if let Some(text_x) = width.checked_sub(text_w + 10) {
                self.draw_str(
                    buf,
                    width,
                    height,
                    text_x,
                    badge_y + 2,
                    text,
                    px,
                    false,
                    color,
                );
            }
        }
    }
}

/// Shorten `s` to at most `max_chars` characters, keeping the head and tail and
/// inserting a middle ellipsis. Middle truncation preserves both the scheme/host
/// and the path tail of a URL, which is more useful than a plain head-truncation.
fn truncate_middle_ellipsis(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    if max_chars <= 1 {
        return "\u{2026}".to_string();
    }
    let keep = max_chars - 1; // room for the ellipsis
    let head = keep.div_ceil(2);
    let tail = keep - head;
    let head_str: String = s.chars().take(head).collect();
    let tail_str: String = s.chars().skip(total - tail).collect();
    format!("{head_str}\u{2026}{tail_str}")
}

fn is_cell_cursor(pane: &PaneView, mode: &InputMode, col: usize, row: usize, grid: &Grid) -> bool {
    match mode {
        InputMode::Visual {
            cur_col: vc,
            cur_row: vr,
            ..
        } if pane.is_active => col == *vc && row == *vr && pane.blink_visible,
        _ => pane.show_cursor && col == grid.cursor_col && row == grid.cursor_row,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cell_decorations(
    buf: &mut [u32],
    buf_width: u32,
    cell: &Cell,
    cell_x: u32,
    cell_y: u32,
    draw_w: u32,
    fg: Color,
    m: &FontMetrics,
    clip: [u32; 4],
    theme: &ResolvedTheme,
    pane_is_active: bool,
    dim_factor: f32,
    hovered_url: Option<&str>,
) {
    let fg32 = if pane_is_active {
        color_u32(fg)
    } else {
        dim_color(color_u32(fg), dim_factor)
    };

    if cell.underline {
        draw_clipped_hline(
            buf,
            buf_width,
            cell_y + m.cell_height.saturating_sub(2),
            cell_x,
            draw_w,
            clip,
            fg32,
        );
    }
    if cell.strikethrough {
        draw_clipped_hline(
            buf,
            buf_width,
            cell_y + m.cell_height / 2,
            cell_x,
            draw_w,
            clip,
            fg32,
        );
    }
    if cell.overline {
        draw_clipped_hline(buf, buf_width, cell_y, cell_x, draw_w, clip, fg32);
    }
    if cell.url.is_some() {
        let is_hovered = cell_url_hovered(cell.url.as_ref().map(|s| s.as_str()), hovered_url);
        let link_color = link_underline_color(theme, is_hovered, pane_is_active, dim_factor);
        // intentionally 1 physical px at all scales; scale-aware strokes deferred (spec §9)
        draw_clipped_hline(
            buf,
            buf_width,
            cell_y + m.cell_height.saturating_sub(2),
            cell_x,
            draw_w,
            clip,
            link_color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor_overlay(
    buf: &mut [u32],
    buf_width: u32,
    cursor_shape: CursorShape,
    cell_x: u32,
    cell_y: u32,
    draw_w: u32,
    cur32: u32,
    m: &FontMetrics,
    clip: [u32; 4],
) {
    match cursor_shape {
        CursorShape::Underline => {
            let ul_y = cell_y + m.cell_height.saturating_sub(2);
            // intentionally 1 physical px at all scales; scale-aware strokes deferred (spec §9)
            draw_clipped_hline(buf, buf_width, ul_y, cell_x, draw_w, clip, cur32);
        }
        CursorShape::Beam => {
            // intentionally 1 physical px at all scales; scale-aware strokes deferred (spec §9)
            draw_clipped_vline(buf, buf_width, cell_x, cell_y, m.cell_height, clip, cur32);
        }
        CursorShape::Block => {}
    }
}

fn draw_images(
    buf: &mut [u32],
    buf_width: u32,
    rect: [u32; 4],
    images: &[SixelImage],
    m: &FontMetrics,
    padding: u32,
) {
    let [rx, ry, ..] = rect;
    for img in images {
        let img_x = rx + padding + img.col as u32 * m.cell_width;
        let img_y = ry + padding + img.row as u32 * m.cell_height;
        for py in 0..img.height {
            for px_i in 0..img.width {
                blit_sixel_pixel(
                    buf,
                    buf_width,
                    img,
                    px_i,
                    py,
                    img_x + px_i,
                    img_y + py,
                    rect,
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "text_test.rs"]
mod tests;
