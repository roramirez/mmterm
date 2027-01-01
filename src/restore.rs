use std::collections::HashMap;

use crate::ui::Layout;
use crate::{InputMode, TabState, session};

use super::App;

impl App {
    /// The session as saved on quit: writes every pane's scrollback text to
    /// its file and returns the layout part for the session file.
    pub(super) fn build_saved_session(&self) -> session::SavedSession {
        self.save_pane_scrollbacks();
        self.build_session_layout()
    }

    /// Writes each pane's scrollback text to its per-slot file. This copies
    /// up to `scrollback_lines` rows per pane, so it is kept out of the
    /// periodic autosave.
    fn save_pane_scrollbacks(&self) {
        for (tab_i, tab) in self.state.tabs.iter().enumerate() {
            let (_, id_order) = tab.layout.to_saved_node();
            for (slot, id) in id_order.iter().enumerate() {
                if let Some(e) = tab.panes.get(id)
                    && let Some(g) = e.pane.grid_read()
                {
                    let lines = g.scrollback_as_text();
                    let path = session::scrollback_path_for(self.scope.as_deref(), tab_i, slot);
                    if let Err(err) = session::save_scrollback(&path, &lines) {
                        log::warn!("failed to save scrollback tab={tab_i} slot={slot}: {err}");
                    }
                }
            }
        }
    }

    /// Everything stored in the session file (tabs, layout, cwds, commands,
    /// theme, window geometry). Cheap: no scrollback is read and nothing is
    /// written to disk.
    pub(super) fn build_session_layout(&self) -> session::SavedSession {
        let home = dirs_next::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
        let tabs = self
            .state
            .tabs
            .iter()
            .map(|tab| {
                let (node, id_order) = tab.layout.to_saved_node();
                let active_slot = id_order
                    .iter()
                    .position(|&id| id == tab.active)
                    .unwrap_or(0);
                let pane_cwds = id_order
                    .iter()
                    .map(|id| {
                        tab.panes
                            .get(id)
                            .and_then(|e| e.pty.cwd())
                            .unwrap_or_else(|| home.clone())
                    })
                    .collect();
                let pane_commands = id_order
                    .iter()
                    .map(|id| {
                        tab.panes
                            .get(id)
                            .and_then(|e| e.session_command.clone())
                            .unwrap_or_default()
                    })
                    .collect();
                session::SavedTab {
                    name: tab.name.clone(),
                    active_pane: active_slot,
                    pane_cwds,
                    pane_commands,
                    layout: node,
                }
            })
            .collect();
        session::SavedSession {
            active_tab: self.state.active_tab,
            tabs,
            theme: Some(self.state.config.theme.name.clone()),
            window_state: self.window.as_ref().map(|w| {
                let sz = w.inner_size();
                session::SavedWindowState {
                    maximized: w.is_maximized(),
                    fullscreen: w.fullscreen().is_some(),
                    width: sz.width,
                    height: sz.height,
                }
            }),
        }
    }

    /// Save the session in response to an unattended termination signal
    /// (SIGTERM/SIGHUP/SIGINT). Respects the `general.restore_session` gate and
    /// routes through the scope-aware `session_path()`, so reopening with the
    /// same `--scope` restores the tabs/panes/layout/cwds/theme. Unlike the
    /// interactive `Ctrl+Q` flow this never prompts — a shutdown must not block.
    pub(super) fn save_session_on_shutdown(&self) {
        if !self.state.config.general.restore_session {
            return;
        }
        let s = self.build_saved_session();
        let path = self.session_path();
        if let Err(e) = session::save_to(&path, &s) {
            log::warn!("shutdown session save failed: {e}");
        }
    }

    /// Periodic autosave (`general.session_autosave_seconds`), called from the
    /// event loop's `about_to_wait`. Saves through the same scope-aware path
    /// and atomic write as `save_session_on_shutdown`, but only the session
    /// file: scrollback text is left to the quit and signal paths. Nothing is
    /// written when the session is identical to the one last written.
    pub(super) fn autosave_session_if_due(&mut self, now: std::time::Instant) {
        if !session::autosave::autosave_due(now, self.autosave_last, self.autosave_interval()) {
            return;
        }
        self.autosave_last = now;
        // No tabs means an exit is pending (or the window is not up yet):
        // never replace a good session file with an empty one.
        if self.state.tabs.is_empty() {
            return;
        }
        let content = match session::to_toml(&self.build_session_layout()) {
            Ok(content) => content,
            Err(e) => {
                log::warn!("session autosave failed: {e}");
                return;
            }
        };
        if !session::autosave::session_changed(self.autosave_written.as_deref(), &content) {
            return;
        }
        match session::write_toml(&self.session_path(), &content) {
            Ok(()) => self.autosave_written = Some(content),
            Err(e) => log::warn!("session autosave failed: {e}"),
        }
    }

    /// The effective autosave interval from the current config; `None` = off.
    pub(super) fn autosave_interval(&self) -> Option<std::time::Duration> {
        let general = &self.state.config.general;
        session::autosave::autosave_interval(
            general.session_autosave_seconds,
            general.restore_session,
        )
    }

    pub(super) fn restore_session(
        &mut self,
        saved: session::SavedSession,
        win_w: u32,
        win_h: u32,
    ) -> bool {
        if saved.tabs.is_empty() {
            return false;
        }
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let home = dirs_next::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
        for (tab_i, tab_sess) in saved.tabs.iter().enumerate() {
            let tab_idx = self.state.tabs.len();
            self.state.tabs.push(TabState {
                panes: HashMap::new(),
                layout: Layout::new(0, win_w, win_h),
                active: 0,
                name: tab_sess.name.clone(),
                zoomed: false,
                has_activity: false,
                has_bell: false,
                has_failed: false,
                bell_flash_start: None,
                bell_flash_until: None,
                bell_cooldown_until: None,
                passthrough: false,
                mode: InputMode::Insert,
            });
            let rect = [0, tab_h, win_w, win_h.saturating_sub(tab_h + status_h)];
            // (slot, pane id) of every pane that started. The slot is kept so a
            // failed spawn never shifts a session command onto another pane.
            let spawned: Vec<(usize, usize)> = tab_sess
                .pane_cwds
                .iter()
                .enumerate()
                .filter_map(|(slot, cwd)| {
                    let cwd_opt = if cwd.as_os_str().is_empty() {
                        Some(home.clone())
                    } else if cwd.exists() {
                        Some(cwd.clone())
                    } else {
                        Some(home.clone())
                    };
                    self.spawn_pane_into(tab_idx, rect, cwd_opt)
                        .map(|id| (slot, id))
                })
                .collect();
            let slot_to_id: Vec<usize> = spawned.iter().map(|&(_, id)| id).collect();
            if !self.restore_tab_layout(tab_idx, tab_sess, &slot_to_id, rect, win_w, win_h) {
                // Tab dropped (no pane could be spawned): skip its sizing/scrollback.
                continue;
            }
            let pane_padding = self.pane_padding();
            Self::sync_pane_sizes_tab(&mut self.state.tabs[tab_idx], tab_h, status_h, pane_padding);
            for (slot, &pane_id) in slot_to_id.iter().enumerate() {
                let path = session::scrollback_path_for(self.scope.as_deref(), tab_i, slot);
                let lines = session::load_scrollback(&path);
                if !lines.is_empty()
                    && let Some(entry) = self.state.tabs[tab_idx].panes.get_mut(&pane_id)
                    && let Some(mut g) = entry.pane.grid_write()
                {
                    // Seed the live screen with the saved tail so the new shell
                    // prompt continues right where the session left off; the view
                    // stays pinned to the bottom (scroll_offset 0).
                    g.restore_screen(&lines);
                }
            }
            self.run_session_commands(tab_idx, tab_sess, &spawned);
        }
        self.state.active_tab = saved
            .active_tab
            .min(self.state.tabs.len().saturating_sub(1));
        if let Some(name) = &saved.theme {
            let td = crate::theme::themes_dir();
            match crate::theme::load_theme(name, &td) {
                Ok(t) => {
                    self.state.config.theme.name = name.clone();
                    self.state.theme = t;
                    self.reseed_pane_palettes();
                }
                Err(e) => log::warn!("{e} — ignoring saved scope theme"),
            }
        }
        true
    }

    /// Types each restored pane's session command into its shell and remembers
    /// it on the pane, so saving the session again writes it back. A fallback
    /// pane (not in `spawned`) runs nothing.
    fn run_session_commands(
        &mut self,
        tab_idx: usize,
        tab_sess: &session::SavedTab,
        spawned: &[(usize, usize)],
    ) {
        let to_run =
            session::commands_to_run(&tab_sess.pane_commands, tab_sess.pane_cwds.len(), spawned);
        for (pane_id, command) in to_run {
            let Some(entry) = self.state.tabs[tab_idx].panes.get_mut(&pane_id) else {
                continue;
            };
            entry.session_command = Some(command.to_string());
            if let Err(e) = entry.pty.write_input(&session::command_input(command)) {
                log::warn!("could not run session command in pane {pane_id}: {e}");
            }
        }
    }

    /// Wires the layout and active pane for a restored tab from the panes that
    /// actually spawned. Returns `false` when no pane could be spawned and the
    /// (now removed) tab should be skipped.
    fn restore_tab_layout(
        &mut self,
        tab_idx: usize,
        tab_sess: &session::SavedTab,
        slot_to_id: &[usize],
        rect: [u32; 4],
        win_w: u32,
        win_h: u32,
    ) -> bool {
        let expected = tab_sess.pane_cwds.len();
        if slot_to_id.len() == expected && !slot_to_id.is_empty() {
            let layout = Layout::from_saved_node(&tab_sess.layout, slot_to_id, win_w, win_h);
            let active_id = slot_to_id
                .get(tab_sess.active_pane)
                .copied()
                .unwrap_or(slot_to_id[0]);
            self.state.tabs[tab_idx].layout = layout;
            self.state.tabs[tab_idx].active = active_id;
            return true;
        }
        if let Some(&first) = slot_to_id.first() {
            // Partial spawn failure: the saved layout's slot indices no longer line
            // up, so degrade to a flat single-pane layout on the first survivor
            // rather than feeding gapped slots into from_saved_node.
            self.state.tabs[tab_idx].layout = Layout::new(first, win_w, win_h);
            self.state.tabs[tab_idx].active = first;
            return true;
        }
        // No saved pane spawned (empty tab, or every spawn failed): try one fresh
        // fallback pane; if even that fails, drop the empty tab so we never leave a
        // ghost tab with no panes.
        match self.spawn_pane_into(tab_idx, rect, None) {
            Some(id) => {
                self.state.tabs[tab_idx].layout = Layout::new(id, win_w, win_h);
                self.state.tabs[tab_idx].active = id;
                true
            }
            None => {
                self.state.tabs.remove(tab_idx);
                false
            }
        }
    }
}

#[cfg(test)]
#[path = "restore_test.rs"]
mod tests;
