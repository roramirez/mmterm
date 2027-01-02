//! `impl App` — putting a theme on screen and keeping it in step with its file.

use std::time::Instant;

use crate::theme::{ThemeWatch, load_theme, themes_dir};

use super::App;

impl App {
    /// Shows the theme `name` in every pane of every tab and starts watching
    /// its file. On error the theme on screen is kept.
    pub(super) fn show_theme(&mut self, name: &str) -> Result<(), String> {
        let td = themes_dir();
        let theme = load_theme(name, &td)?;
        self.theme_watch = ThemeWatch::new(name, &td, Instant::now());
        self.state.theme = theme;
        self.reseed_pane_palettes();
        Ok(())
    }

    /// Re-applies the theme on screen when its file was edited, so a theme can
    /// be tuned from an editor with the result visible on every save. A file
    /// that is invalid mid-edit is reported and the current colors stay.
    pub(super) fn reload_theme_if_changed(&mut self) {
        let td = themes_dir();
        if !self.theme_watch.changed(&td, Instant::now()) {
            return;
        }
        match load_theme(self.theme_watch.name(), &td) {
            Ok(theme) => {
                self.state.theme = theme;
                self.reseed_pane_palettes();
                self.request_redraw();
            }
            Err(e) => log::warn!("{e} — keeping current theme"),
        }
    }

    /// Hands the current theme to every pane, re-coloring what is already on
    /// screen and in scrollback (cells store resolved colors, not indices).
    pub(super) fn reseed_pane_palettes(&mut self) {
        let colors = self.state.theme.grid_colors();
        for tab in &mut self.state.tabs {
            for entry in tab.panes.values_mut() {
                if let Some(mut g) = entry.pane.grid_write() {
                    g.retheme(&colors);
                }
            }
        }
    }
}
