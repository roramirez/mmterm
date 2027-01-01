use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, RwLock};

use crossbeam_channel::{bounded, unbounded};

use crate::drain;
use crate::terminal::grid::{Grid, GridColors};
use crate::ui::tabs;
use crate::ui::{Layout, Pane, SplitDir};
use crate::{InputMode, PaneEntry, TabState, logging, pty};
use winit::event_loop::ActiveEventLoop;

use super::App;

impl App {
    /// Spawns a pane into `tab_idx`. Returns `Some(id)` only after the
    /// `PaneEntry` is inserted into `panes`; returns `None` (and logs) when the
    /// PTY spawn fails, so callers never wire `layout`/`active` to a pane that
    /// does not exist.
    pub(crate) fn spawn_pane_into(
        &mut self,
        tab_idx: usize,
        rect: [u32; 4],
        cwd: Option<std::path::PathBuf>,
    ) -> Option<usize> {
        let id = self.state.next_pane_id;
        self.state.next_pane_id += 1;
        let [_, _, w, h] = rect;
        let logical = crate::dpi::Logical(self.state.config.font.size);
        let metrics = self.renderer.make_metrics(self.scale.px(logical));
        let pad2 = self.scale.chrome(crate::ui::layout::PANE_PADDING) * 2;
        let (cols, rows) = metrics.grid_size_for(w.saturating_sub(pad2), h.saturating_sub(pad2));
        let t = &self.state.theme;
        let mut grid = Grid::with_colors(
            cols,
            rows,
            GridColors {
                fg: t.foreground,
                bg: t.background,
                cursor: t.cursor,
                selection: t.selection,
                palette: t.palette,
            },
            self.state.config.terminal.scrollback_lines,
        );
        let shape =
            crate::terminal::grid::cursor_shape_from_str(&self.state.config.window.cursor_style);
        grid.default_cursor_shape = shape;
        grid.cursor_shape = shape;
        let grid = Arc::new(RwLock::new(grid));
        let pane = Pane::new(grid.clone(), rect);
        // Bounded channel caps PTY output backlog at ~1 MB (256 × 4 KB chunks),
        // matching WezTerm's socketpair size. Provides natural backpressure:
        // when full the PTY reader blocks, slowing the child process rather than
        // allowing unbounded memory growth during heavy output (e.g. find /).
        let (pty_tx, pty_rx) = bounded::<Vec<u8>>(256);
        let shell = self
            .state
            .config
            .shell
            .program
            .clone()
            .or_else(|| std::env::var("SHELL").ok())
            .unwrap_or_else(|| "/bin/bash".to_string());
        // Wakeup fires from the parser thread after each parsed batch.
        // Uses the app-level wakeup_pending flag (same Arc the main thread reads)
        // so the parser can cooperatively yield when the render thread is behind.
        let proxy = self.proxy.clone();
        let app_wakeup_pending = Arc::clone(&self.wakeup_pending);
        let wakeup = Box::new(move || {
            if !app_wakeup_pending.swap(true, Ordering::AcqRel) {
                let _ = proxy.send_event(());
            }
        });
        match pty::PtySession::spawn_with_shell(
            cols as u16,
            rows as u16,
            pty_tx,
            &shell,
            cwd.as_ref(),
            // PTY reader thread no longer calls wakeup; parser thread handles it.
            Box::new(|| {}),
        ) {
            Ok(pty) => {
                let log_file_opt = if self.state.config.logging.auto_log {
                    open_log_file(id, &self.state.config.logging.log_dir)
                } else {
                    None
                };
                let log_file = Arc::new(Mutex::new(log_file_opt));
                let pending_resize: Arc<Mutex<Option<(usize, usize)>>> = Arc::new(Mutex::new(None));
                let (effects_tx, effects_rx) = unbounded::<drain::ParseEffect>();
                let parser_thread = drain::spawn_parser_thread(drain::ParserThreadArgs {
                    rx: pty_rx,
                    grid,
                    log_file: log_file.clone(),
                    effects_tx,
                    wakeup_pending: Arc::clone(&self.wakeup_pending),
                    pending_resize: pending_resize.clone(),
                    wakeup,
                });
                self.state.tabs[tab_idx].panes.insert(
                    id,
                    PaneEntry {
                        pane,
                        pty,
                        effects_rx,
                        log_file,
                        pending_resize,
                        _parser_thread: parser_thread,
                        session_command: None,
                        logical_font_size: logical,
                        metrics,
                    },
                );
                Some(id)
            }
            Err(e) => {
                log::error!("PTY spawn failed: {e}");
                None
            }
        }
    }

    pub(crate) fn spawn_pane(&mut self, rect: [u32; 4]) -> Option<usize> {
        let cwd = self
            .state
            .tabs
            .get(self.state.active_tab)
            .and_then(|t| t.panes.get(&t.active))
            .and_then(|e| e.pty.cwd());
        self.spawn_pane_into(self.state.active_tab, rect, cwd)
    }

    pub(crate) fn new_tab(&mut self, win_w: u32, win_h: u32) {
        let cwd = self
            .state
            .tabs
            .get(self.state.active_tab)
            .and_then(|t| t.panes.get(&t.active))
            .and_then(|e| e.pty.cwd());
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let layout = Layout::new(0, win_w, win_h);
        let initial_rect = layout
            .rects_scaled(tab_h, status_h)
            .first()
            .map(|(_, r)| *r)
            .unwrap_or([0, tab_h, win_w, win_h]);
        // Open next to the tab it was created from, not at the far end.
        let old_active = self.state.active_tab;
        let had_tabs = !self.state.tabs.is_empty();
        let tab_idx = tabs::new_tab_index(old_active, self.state.tabs.len());
        self.state.tabs.insert(
            tab_idx,
            TabState {
                panes: HashMap::new(),
                layout: Layout::new(0, win_w, win_h),
                active: 0,
                name: None,
                zoomed: false,
                has_activity: false,
                has_bell: false,
                has_failed: false,
                bell_flash_start: None,
                bell_flash_until: None,
                bell_cooldown_until: None,
                passthrough: false,
                mode: InputMode::Insert,
            },
        );
        match self.spawn_pane_into(tab_idx, initial_rect, cwd) {
            Some(id) => {
                self.state.tabs[tab_idx].layout = Layout::new(id, win_w, win_h);
                self.state.tabs[tab_idx].active = id;
                self.state.active_tab = tab_idx;
                // The tab it was opened from (which kept its index: the new
                // one went in after it) is the one to come back to.
                self.state.last_tab = had_tabs.then_some(old_active);
                self.state.on_active_tab_changed();
            }
            None => {
                // Spawn failed: nothing was inserted into this tab's panes.
                // Drop the just-inserted (empty) tab and keep the previous focus.
                self.state.tabs.remove(tab_idx);
            }
        }
    }

    /// Moves the active pane into a new tab of its own (see
    /// `AppState::move_active_pane_to_new_tab`) and resizes the panes of both
    /// tabs to their new rectangles. Returns whether the pane was moved.
    pub(crate) fn do_move_pane_to_new_tab(&mut self) -> bool {
        let src = self.state.active_tab;
        let movable = self
            .state
            .tabs
            .get(src)
            .is_some_and(|t| t.panes.len() >= 2 && t.panes.contains_key(&t.active));
        if !movable || !self.state.move_active_pane_to_new_tab() {
            return false;
        }
        let dst = self.state.active_tab;
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        // The moved pane now fills its tab, whatever its grid size ends up.
        let tab = &mut self.state.tabs[dst];
        if let Some((id, rect)) = tab.layout.rects_scaled(tab_h, status_h).first().copied()
            && let Some(entry) = tab.panes.get_mut(&id)
        {
            entry.pane.rect = rect;
        }
        for idx in [src, dst] {
            Self::sync_pane_sizes_tab(&mut self.state.tabs[idx], tab_h, status_h, pane_padding);
        }
        self.request_redraw();
        true
    }

    pub(crate) fn close_tab(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.tabs.len() == 1 {
            event_loop.exit();
            return;
        }
        self.close_tab_at(self.state.active_tab, event_loop);
    }

    /// Next active pane after a removal. `preferred` is the sibling reported by
    /// `Layout::remove`. Returns `None` when the tab is now empty — the caller
    /// must close the tab (or exit if it is the last one) instead of focusing a
    /// pane that does not exist.
    fn next_active_after_remove(
        panes: &HashMap<usize, PaneEntry>,
        preferred: Option<usize>,
    ) -> Option<usize> {
        if panes.is_empty() {
            return None;
        }
        Some(
            preferred
                .filter(|id| panes.contains_key(id))
                .unwrap_or_else(|| *panes.keys().next().expect("panes non-empty")),
        )
    }

    /// Closes the tab at `tab_idx`: removes it (clamping `active_tab`) or exits
    /// the app when it is the last remaining tab.
    fn close_tab_at(&mut self, tab_idx: usize, event_loop: &ActiveEventLoop) {
        // The tab list is changing under an open close-tab dialog: dismiss it
        // rather than let a later `y` close a tab the user was not asked about.
        self.state.close_tab_pending = false;
        if self.state.tabs.len() == 1 {
            event_loop.exit();
            return;
        }
        let old_active = self.state.active_tab;
        let old_count = self.state.tabs.len();
        self.state.tabs.remove(tab_idx);
        // Keep the same tab focused when one to its left goes away.
        self.state.active_tab = tabs::active_after_remove(old_active, tab_idx, old_count);
        self.state.last_tab = tabs::last_tab_after_remove(self.state.last_tab, tab_idx)
            .filter(|&l| l != self.state.active_tab);
        if tab_idx == old_active {
            // A different tab is now in front: the search state described the
            // closed one.
            self.state.on_active_tab_changed();
        }
    }

    /// Closes a pane whose shell exited. The tab is looked up by pane id at
    /// the time of closing: an index taken earlier goes stale as soon as
    /// another tab is removed in the same frame.
    pub(crate) fn close_exited_pane(&mut self, pane_id: usize, event_loop: &ActiveEventLoop) {
        if let Some(tab_idx) = self.state.tab_of_pane(pane_id) {
            self.close_pane_on_tab(tab_idx, pane_id, event_loop);
        }
    }

    pub(crate) fn close_pane_on_tab(
        &mut self,
        tab_idx: usize,
        pane_id: usize,
        event_loop: &ActiveEventLoop,
    ) {
        if tab_idx >= self.state.tabs.len() {
            return;
        }
        if self.state.tabs[tab_idx].panes.len() == 1 {
            self.close_tab_at(tab_idx, event_loop);
            return;
        }
        let new_focus = self.state.tabs[tab_idx].layout.remove(pane_id);
        self.state.tabs[tab_idx].panes.remove(&pane_id);
        match Self::next_active_after_remove(&self.state.tabs[tab_idx].panes, new_focus) {
            Some(id) => {
                if self.state.tabs[tab_idx].active == pane_id {
                    self.state.tabs[tab_idx].active = id;
                }
            }
            None => {
                // Tab emptied (e.g. ghost-pane state): close it instead of
                // focusing a non-existent pane.
                self.close_tab_at(tab_idx, event_loop);
                return;
            }
        }
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[tab_idx], tab_h, status_h, pane_padding);
    }

    pub(crate) fn sync_pane_sizes_tab(
        tab: &mut TabState,
        tab_h: u32,
        status_h: u32,
        pane_padding: u32,
    ) {
        // rows*cell_height may be < pane_h by up to (cell_height-1)px — intentional bottom gutter; do not force equality.
        let rects = tab.layout.rects_scaled(tab_h, status_h);
        for (id, rect) in rects {
            if let Some(entry) = tab.panes.get_mut(&id) {
                let [_, _, w, h] = rect;
                let pad2 = pane_padding * 2;
                let (cols, rows) = entry
                    .metrics
                    .grid_size_for(w.saturating_sub(pad2), h.saturating_sub(pad2));
                // Lock hierarchy (see drain.rs): read `grid` in this scoped block
                // and drop it before taking `pending_resize` below — the two are
                // never held at once.
                let Some((grid_cols, grid_rows)) = entry.pane.grid_read().map(|g| (g.cols, g.rows))
                else {
                    continue;
                };
                if grid_cols != cols || grid_rows != rows {
                    // Update rect immediately so the renderer uses the new layout
                    // on the very next frame (no lock needed — rect is main-thread state).
                    entry.pane.rect = rect;
                    // Signal the parser thread to apply grid.resize() within its
                    // existing write lock. This avoids blocking the event loop on
                    // grid.write() while the parser holds it (up to ~36 ms), keeping
                    // resize fluid even during heavy output.
                    if let Ok(mut pr) = entry.pending_resize.lock() {
                        *pr = Some((cols, rows));
                    }
                    let _ = entry.pty.resize(cols as u16, rows as u16);
                }
            }
        }
    }

    pub(crate) fn sync_all_pane_sizes(&mut self) {
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        for tab in &mut self.state.tabs {
            Self::sync_pane_sizes_tab(tab, tab_h, status_h, pane_padding);
        }
    }

    pub(crate) fn do_split(&mut self, dir: SplitDir) {
        self.tab_mut().zoomed = false;
        let active = self.tab().active;
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let active_rect = self
            .tab()
            .layout
            .rects_scaled(tab_h, status_h)
            .into_iter()
            .find(|(id, _)| *id == active)
            .map(|(_, r)| r)
            .unwrap_or([0, tab_h, 100, 100]);

        let new_rect = match dir {
            SplitDir::H => {
                let hw = active_rect[2] / 2;
                [active_rect[0] + hw, active_rect[1], hw, active_rect[3]]
            }
            SplitDir::V => {
                let hh = active_rect[3] / 2;
                [active_rect[0], active_rect[1] + hh, active_rect[2], hh]
            }
        };

        let new_id = match self.spawn_pane(new_rect) {
            Some(id) => id,
            // Spawn failed: leave the current pane, layout tree, and focus intact.
            None => return,
        };
        let tab = self.tab_mut();
        tab.layout.split(active, new_id, dir);
        tab.active = new_id;
        let idx = self.state.active_tab;
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[idx], tab_h, status_h, pane_padding);
    }

    pub(crate) fn do_close_pane(&mut self, event_loop: &ActiveEventLoop) {
        self.tab_mut().zoomed = false;
        let tab = self.tab_mut();
        if tab.panes.len() == 1 {
            let _ = tab;
            self.close_tab(event_loop);
            return;
        }
        let active = tab.active;
        let new_focus = tab.layout.remove(active);
        tab.panes.remove(&active);
        match Self::next_active_after_remove(&tab.panes, new_focus) {
            Some(id) => tab.active = id,
            None => {
                // Tab emptied (e.g. ghost-pane state): close it instead of
                // focusing a non-existent pane.
                let _ = tab;
                self.close_tab(event_loop);
                return;
            }
        }
        let idx = self.state.active_tab;
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[idx], tab_h, status_h, pane_padding);
    }
}

pub(super) fn open_log_file(pane_id: usize, log_dir: &str) -> Option<std::fs::File> {
    let dir = logging::resolve_log_dir(log_dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("Failed to create log directory {dir}: {e}");
        return None;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = logging::log_file_path(&dir, ts, pane_id);
    match std::fs::File::create(&path) {
        Ok(f) => {
            log::info!("Logging started: {path}");
            Some(f)
        }
        Err(e) => {
            log::warn!("Failed to open log file {path}: {e}");
            None
        }
    }
}

#[cfg(test)]
#[path = "pane_ops_test.rs"]
mod tests;
