//! The look the tabs share, whether they run along the top bar or down the
//! sidebar: colors derived from the theme, and what a tab shows for its state.

use crate::theme::ResolvedTheme;
use crate::ui::tabs::TabMark;

use super::text::{Renderer, color_u32, fill_rect};

/// Diameter of the activity / bell dot, in logical pixels.
pub(super) const MARK_DOT: u32 = 7;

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
pub(super) fn fill_circle(buf: &mut [u32], bw: u32, x: u32, y: u32, d: u32, color: u32) {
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

/// Fills the rect `[x, y, w, h]` when there is a color to fill it with.
pub(super) fn fill_some(buf: &mut [u32], bw: u32, [x, y, w, h]: [u32; 4], color: Option<u32>) {
    if let Some(color) = color {
        fill_rect(buf, bw, x, y, w, h, color);
    }
}

/// The tabs' colors, all derived from the theme.
pub(super) struct TabColors {
    /// Background of the bar or sidebar.
    pub(super) bg: u32,
    pub(super) hover: u32,
    pub(super) active: u32,
    pub(super) accent: u32,
    pub(super) separator: u32,
    /// Tab numbers and the overflow arrows.
    pub(super) dim: u32,
    pub(super) name: u32,
    pub(super) name_active: u32,
    pub(super) failed: u32,
    pub(super) bell: u32,
}

impl TabColors {
    pub(super) fn new(theme: &ResolvedTheme) -> Self {
        let (bg, fg) = (color_u32(theme.background), color_u32(theme.foreground));
        Self {
            bg: mix(bg, fg, 6),
            hover: mix(bg, fg, 12),
            active: mix(bg, fg, 18),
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

/// What a tab shows for its state: in front, under the pointer, marked.
#[derive(Clone, Copy)]
pub(super) struct TabLook {
    pub(super) is_active: bool,
    pub(super) hovered: bool,
    pub(super) mark: TabMark,
}

impl TabLook {
    /// Background lifted off the bar: the active tab, or the one under the
    /// pointer.
    pub(super) fn background(&self, c: &TabColors) -> Option<u32> {
        match (self.is_active, self.hovered) {
            (true, _) => Some(c.active),
            (false, true) => Some(c.hover),
            (false, false) => None,
        }
    }

    /// Line along one edge of the tab: the accent on the active tab, red
    /// where a command failed.
    pub(super) fn edge(&self, c: &TabColors) -> Option<u32> {
        match (self.is_active, self.mark) {
            (true, _) => Some(c.accent),
            (false, TabMark::Failed) => Some(c.failed),
            _ => None,
        }
    }

    /// Dot for output or a bell in a tab that is not in front.
    pub(super) fn dot(&self, c: &TabColors) -> Option<u32> {
        match self.mark {
            TabMark::Activity => Some(c.failed),
            TabMark::Bell => Some(c.bell),
            TabMark::None | TabMark::Failed => None,
        }
    }

    /// Colors of the number and of the name.
    pub(super) fn text(&self, c: &TabColors) -> (u32, u32) {
        match self.is_active {
            true => (c.accent, c.name_active),
            false => (c.dim, c.name),
        }
    }
}

impl Renderer {
    /// Text at `(x, y)`, vertically centred on its cap height in a band `h`
    /// tall and clipped to it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_str_centred(
        &mut self,
        buf: &mut [u32],
        width: u32,
        (x, y): (u32, u32),
        h: u32,
        s: &str,
        fp: f32,
        bold: bool,
        color: u32,
    ) {
        let cap_h = self.glyphs.metrics('M', fp, bold).height as u32;
        let text_y = y + h.saturating_sub(cap_h) / 2;
        self.draw_str(buf, width, y + h, x, text_y, s, fp, bold, color);
    }
}

#[cfg(test)]
#[path = "tab_style_test.rs"]
mod tests;
