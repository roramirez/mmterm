//! Re-coloring a grid when the theme changes.
//!
//! Cells store resolved RGB colors, not palette indices, so swapping the
//! palette alone would only affect text written afterwards. `Grid::retheme`
//! translates every color that came from the old theme to its counterpart in
//! the new one, so the whole pane — screen, scrollback and the saved primary
//! screen — changes at once.

use super::{Cell, Color, Grid, GridColors};

/// Translation from the colors of one theme to those of another.
struct Remap<'a> {
    old_fg: Color,
    old_bg: Color,
    old_palette: [Color; 16],
    new: &'a GridColors,
}

impl Remap<'_> {
    /// The new color for an ANSI palette entry of the old theme, if `c` is one.
    fn indexed(&self, c: Color) -> Option<Color> {
        let i = self.old_palette.iter().position(|p| *p == c)?;
        Some(self.new.palette[i])
    }

    /// A foreground color: the default foreground wins over a palette entry of
    /// the same value. Colors the old theme did not define (truecolor, the
    /// 256-color cube) are left alone.
    fn fg(&self, c: Color) -> Color {
        if c == self.old_fg {
            return self.new.fg;
        }
        self.indexed(c)
            .unwrap_or(if c == self.old_bg { self.new.bg } else { c })
    }

    /// A background color: same as `fg`, with the default background first.
    fn bg(&self, c: Color) -> Color {
        if c == self.old_bg {
            return self.new.bg;
        }
        self.indexed(c)
            .unwrap_or(if c == self.old_fg { self.new.fg } else { c })
    }

    fn cells<'c>(&self, cells: impl IntoIterator<Item = &'c mut Cell>) {
        for cell in cells {
            cell.fg = self.fg(cell.fg);
            cell.bg = self.bg(cell.bg);
        }
    }
}

impl Grid {
    /// Switch the grid to the colors of another theme, re-coloring everything
    /// already on it.
    pub fn retheme(&mut self, new: &GridColors) {
        let remap = Remap {
            old_fg: self.default_fg,
            old_bg: self.default_bg,
            old_palette: self.palette,
            new,
        };
        let unchanged =
            remap.old_fg == new.fg && remap.old_bg == new.bg && remap.old_palette == new.palette;
        if !unchanged {
            self.remap_colors(&remap);
        }
        self.default_fg = new.fg;
        self.default_bg = new.bg;
        self.palette = new.palette;
        self.cursor_color = new.cursor;
        self.selection_color = new.selection;
    }

    fn remap_colors(&mut self, remap: &Remap) {
        remap.cells(&mut self.cells);
        remap.cells(self.scrollback.iter_mut().flatten());
        self.fg = remap.fg(self.fg);
        self.bg = remap.bg(self.bg);
        if let Some(saved) = &mut self.decsc {
            saved.fg = remap.fg(saved.fg);
            saved.bg = remap.bg(saved.bg);
        }
        if let Some(saved) = &mut self.alternate_saved {
            remap.cells(&mut saved.cells);
            remap.cells(saved.scrollback.iter_mut().flatten());
            saved.fg = remap.fg(saved.fg);
            saved.bg = remap.bg(saved.bg);
        }
    }
}

#[cfg(test)]
#[path = "grid_theme_test.rs"]
mod tests;
