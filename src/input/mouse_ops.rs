use arboard::Clipboard;

use super::mouse;
use crate::geometry;
use crate::input::InputMode;

use crate::App;

/// Given the current input mode and a clicked cell, produce the Visual mode that
/// extends an existing anchored selection to the click point: the anchor
/// (`start_*`) is preserved and the cursor (`cur_*`) jumps to the clicked cell.
/// Returns `None` when there is no Visual selection to extend, in which case the
/// caller should start a fresh selection instead.
pub(crate) fn extend_visual_mode(mode: &InputMode, col: usize, row: usize) -> Option<InputMode> {
    if let InputMode::Visual {
        start_col,
        start_row,
        linewise,
        ..
    } = *mode
    {
        // A whole-line selection (`V`, triple click) stays whole-line.
        Some(InputMode::Visual {
            start_col,
            start_row,
            cur_col: col,
            cur_row: row,
            anchored: true,
            linewise,
        })
    } else {
        None
    }
}

pub(super) fn open_url(url: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", url])
            .spawn();
    }
}

impl App {
    pub(crate) fn active_mouse_mode(&self) -> (u16, bool) {
        let active = self.tab().active;
        self.tab()
            .panes
            .get(&active)
            .and_then(|e| e.pane.grid_read().map(|g| (g.mouse_mode, g.mouse_sgr)))
            .unwrap_or((0, false))
    }

    pub(crate) fn send_mouse_event(
        &mut self,
        btn: u8,
        col: usize,
        row: usize,
        release: bool,
        sgr: bool,
    ) {
        let active = self.tab().active;
        let data = mouse::encode_mouse_event(btn, col, row, release, sgr);
        if let Some(entry) = self.tab_mut().panes.get_mut(&active) {
            let _ = entry.pty.write_input(&data);
        }
    }

    pub(crate) fn pane_at_pixel(&self, px: f64, py: f64) -> Option<usize> {
        let (tab_h, status_h) = (self.tab_h(), self.status_h());
        let rects = self.tab().layout.rects_scaled(tab_h, status_h);
        geometry::pane_at_pixel(&rects, px, py)
    }

    pub(crate) fn pixel_to_cell(&self, pane_id: usize, px: f64, py: f64) -> Option<(usize, usize)> {
        let tab = self.tab();
        let entry = tab.panes.get(&pane_id)?;
        let m = &entry.metrics;
        let (grid_cols, grid_rows) = {
            let g = entry.pane.grid_read()?;
            (g.cols, g.rows)
        };
        geometry::pixel_to_cell(
            entry.pane.rect,
            m.cell_width,
            m.cell_height,
            grid_cols,
            grid_rows,
            px,
            py,
        )
    }

    pub(crate) fn url_at_pixel(&self, px: f64, py: f64) -> Option<String> {
        let pane_id = self.pane_at_pixel(px, py)?;
        let (col, row) = self.pixel_to_cell(pane_id, px, py)?;
        let tab = self.tab();
        let entry = tab.panes.get(&pane_id)?;
        let grid = entry.pane.grid_read()?;
        let url = geometry::cell_url_at_scroll(&grid, entry.pane.scroll_offset, col, row)?;
        Some(url.as_ref().clone())
    }

    pub(crate) fn start_mouse_selection(&mut self, px: f64, py: f64) {
        if let Some(pane_id) = self.pane_at_pixel(px, py) {
            self.tab_mut().active = pane_id;
            if let Some((col, row)) = self.pixel_to_cell(pane_id, px, py) {
                self.state.tab_mut().mode = InputMode::Visual {
                    start_col: col,
                    start_row: row,
                    cur_col: col,
                    cur_row: row,
                    anchored: true,
                    linewise: false,
                };
                self.state.mouse_selecting = true;
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
        }
    }

    /// Shift+left-press: if there is an existing anchored Visual selection, keep
    /// its anchor (`start_*`) and move the cursor (`cur_*`) to the clicked cell so
    /// the selection grows from the original anchor to the click point. A following
    /// drag extends further and release copies. With no prior Visual selection this
    /// behaves like a normal fresh selection from the click.
    pub(crate) fn extend_mouse_selection(&mut self, px: f64, py: f64) {
        let Some(new_mode) = self
            .pane_at_pixel(px, py)
            .and_then(|pane_id| self.pixel_to_cell(pane_id, px, py))
            .and_then(|(col, row)| extend_visual_mode(self.state.mode(), col, row))
        else {
            self.start_mouse_selection(px, py);
            return;
        };
        self.state.tab_mut().mode = new_mode;
        self.state.mouse_selecting = true;
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    /// Select the word under the pixel (double-click): leave it highlighted in
    /// anchored Visual mode so the user sees what was picked, and copy it to the
    /// clipboard. A blank cell selects nothing. `Esc`/click returns to Insert.
    pub(crate) fn select_word_at(&mut self, px: f64, py: f64) {
        let Some(pane_id) = self.pane_at_pixel(px, py) else {
            return;
        };
        self.tab_mut().active = pane_id;
        let Some((col, row)) = self.pixel_to_cell(pane_id, px, py) else {
            return;
        };
        // Resolve the word span and its text in one grid read; a blank cell
        // yields empty text and is treated as "nothing to select".
        let selection = {
            let tab = self.tab();
            tab.panes.get(&pane_id).and_then(|entry| {
                entry.pane.grid_read().and_then(|grid| {
                    let (start, end) = crate::input::motion::word_bounds(
                        &grid,
                        entry.pane.scroll_offset,
                        col,
                        row,
                    );
                    let text = grid.selected_text(start, row, end, row, entry.pane.scroll_offset);
                    (!text.is_empty()).then_some((start, end))
                })
            })
        };
        if let Some((start, end)) = selection {
            self.state.tab_mut().mode = InputMode::Visual {
                start_col: start,
                start_row: row,
                cur_col: end,
                cur_row: row,
                anchored: true,
                linewise: false,
            };
            self.copy_selection_to_clipboard(start, row, end, row);
        }
        self.state.mouse_selecting = false;
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    /// Select the whole line under the pixel (triple-click): leave it
    /// highlighted in anchored Visual mode and copy it to the clipboard, matching
    /// the double-click word behavior. A blank line copies nothing.
    pub(crate) fn select_line_at(&mut self, px: f64, py: f64) {
        let Some(pane_id) = self.pane_at_pixel(px, py) else {
            return;
        };
        self.tab_mut().active = pane_id;
        let Some((_col, row)) = self.pixel_to_cell(pane_id, px, py) else {
            return;
        };
        let cols = {
            let tab = self.tab();
            tab.panes
                .get(&pane_id)
                .and_then(|entry| entry.pane.grid_read().map(|grid| grid.cols))
        };
        let Some(cols) = cols else {
            return;
        };
        let end = cols.saturating_sub(1);
        self.state.tab_mut().mode = InputMode::Visual {
            start_col: 0,
            start_row: row,
            cur_col: end,
            cur_row: row,
            anchored: true,
            linewise: true,
        };
        self.copy_selection_to_clipboard(0, row, end, row);
        self.state.mouse_selecting = false;
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    pub(crate) fn update_mouse_selection(&mut self, px: f64, py: f64) {
        if let InputMode::Visual {
            start_col,
            start_row,
            linewise,
            ..
        } = self.state.mode().clone()
        {
            let active = self.tab().active;
            if let Some((col, row)) = self.pixel_to_cell(active, px, py) {
                self.state.tab_mut().mode = InputMode::Visual {
                    start_col,
                    start_row,
                    cur_col: col,
                    cur_row: row,
                    anchored: true,
                    linewise,
                };
            }
        }
    }

    pub(crate) fn finish_mouse_selection(&mut self) {
        if let InputMode::Visual {
            start_col,
            start_row,
            cur_col,
            cur_row,
            ..
        } = self.state.mode().clone()
        {
            self.state.tab_mut().mode = InputMode::Insert;
            if start_col == cur_col && start_row == cur_row {
                if let Some(url) = self.state.hovered_url.clone() {
                    open_url(&url);
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
                return;
            }
            self.copy_selection_to_clipboard(start_col, start_row, cur_col, cur_row);
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    pub(crate) fn copy_selection_to_clipboard(
        &mut self,
        start_col: usize,
        start_row: usize,
        cur_col: usize,
        cur_row: usize,
    ) {
        let active = self.tab().active;
        // Extract text first so the immutable borrow on tab() is released.
        let text = self.tab().panes.get(&active).and_then(|entry| {
            entry.pane.grid_read().map(|grid| {
                grid.selected_text(
                    start_col,
                    start_row,
                    cur_col,
                    cur_row,
                    entry.pane.scroll_offset,
                )
            })
        });
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            let cb = self
                .state
                .clipboard
                .get_or_insert_with(|| Clipboard::new().expect("clipboard unavailable"));
            match cb.set_text(text) {
                Ok(()) => log::info!("Copied mouse selection to clipboard"),
                Err(e) => log::warn!("Clipboard write failed: {e}"),
            }
        }
    }
}

#[cfg(test)]
#[path = "mouse_ops_test.rs"]
mod tests;
