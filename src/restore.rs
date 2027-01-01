use std::collections::HashMap;

use crate::ui::Layout;
use crate::ui::closed_tabs::{self, ClosedTab};
use crate::{InputMode, TabState, session};

use super::App;

impl App {
    /// Describes one tab the way the session file does: name, layout tree,
    /// focused pane, and each pane's working directory and session command.
    /// Also returns the pane ids in slot (DFS leaf) order. Reads only: nothing
    /// is written to disk.
    pub(super) fn snapshot_tab(tab: &TabState) -> (session::SavedTab, Vec<usize>) {
        let home = dirs_next::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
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
        let saved = session::SavedTab {
            name: tab.name.clone(),
            active_pane: active_slot,
            pane_cwds,
            pane_commands,
            layout: node,
        };
        (saved, id_order)
    }

    pub(super) fn build_saved_session(&self) -> session::SavedSession {
        let tabs = self
            .state
            .tabs
            .iter()
            .enumerate()
            .map(|(tab_i, tab)| {
                let (saved, id_order) = Self::snapshot_tab(tab);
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
                saved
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

    pub(super) fn restore_session(
        &mut self,
        saved: session::SavedSession,
        win_w: u32,
        win_h: u32,
    ) -> bool {
        if saved.tabs.is_empty() {
            return false;
        }
        for (tab_i, tab_sess) in saved.tabs.iter().enumerate() {
            let tab_idx = self.state.tabs.len();
            let Some(spawned) = self.restore_tab_at(tab_idx, tab_sess, win_w, win_h) else {
                // Tab dropped (no pane could be spawned): skip its scrollback.
                continue;
            };
            for (slot, &(_, pane_id)) in spawned.iter().enumerate() {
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
            self.attach_session_commands(tab_idx, tab_sess, &spawned, true);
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

    /// Rebuilds a tab from its description and inserts it at `tab_idx`
    /// (clamped to the number of tabs): fresh shells in the saved working
    /// directories (`$HOME` when one is gone or empty), the saved layout, name
    /// and focused pane. Does not touch `active_tab` / `last_tab`; the caller
    /// fixes them up.
    ///
    /// Returns the `(slot, pane id)` of every saved pane that started, or
    /// `None` when no pane could be spawned and the tab was dropped again.
    pub(super) fn restore_tab_at(
        &mut self,
        tab_idx: usize,
        tab_sess: &session::SavedTab,
        win_w: u32,
        win_h: u32,
    ) -> Option<Vec<(usize, usize)>> {
        let tab_idx = tab_idx.min(self.state.tabs.len());
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let home = dirs_next::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"));
        self.state.tabs.insert(
            tab_idx,
            TabState {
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
            },
        );
        let rect = [0, tab_h, win_w, win_h.saturating_sub(tab_h + status_h)];
        // (slot, pane id) of every pane that started. The slot is kept so a
        // failed spawn never shifts a session command onto another pane.
        let spawned: Vec<(usize, usize)> = tab_sess
            .pane_cwds
            .iter()
            .enumerate()
            .filter_map(|(slot, cwd)| {
                let cwd = session::cwd_or_home(cwd, &home);
                self.spawn_pane_into(tab_idx, rect, Some(cwd))
                    .map(|id| (slot, id))
            })
            .collect();
        let slot_to_id: Vec<usize> = spawned.iter().map(|&(_, id)| id).collect();
        if !self.restore_tab_layout(tab_idx, tab_sess, &slot_to_id, rect, win_w, win_h) {
            return None;
        }
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[tab_idx], tab_h, status_h, pane_padding);
        Some(spawned)
    }

    /// Remembers the tab at `tab_idx`, which the user is about to close, so
    /// `reopen_closed_tab` can bring it back. Only its description is kept;
    /// its shells end with the tab.
    pub(super) fn remember_closed_tab(&mut self, tab_idx: usize) {
        let Some(tab) = self.state.tabs.get(tab_idx) else {
            return;
        };
        if tab.panes.is_empty() {
            return; // a tab with no pane left has nothing worth bringing back
        }
        let (saved, _) = Self::snapshot_tab(tab);
        self.state.closed_tabs.push(ClosedTab {
            index: tab_idx,
            tab: saved,
        });
    }

    /// Brings back the most recently closed tab at its old position, with
    /// fresh shells in the saved directories, and focuses it. Screen content
    /// and scrollback are gone with the old shells. A pane's session command
    /// stays attached to it (so a later session save keeps it) but is not run
    /// again: reopening a tab must not start programs on its own.
    pub(super) fn reopen_closed_tab(&mut self) {
        let Some(closed) = self.state.closed_tabs.pop() else {
            return;
        };
        let (win_w, win_h) = self.window_size();
        let tab_idx = closed_tabs::reopen_index(closed.index, self.state.tabs.len());
        let old_active = self.state.active_tab;
        let old_pane = self.state.tabs.get(old_active).map(|t| t.active);
        let Some(spawned) = self.restore_tab_at(tab_idx, &closed.tab, win_w, win_h) else {
            log::warn!("could not reopen the closed tab: no shell could be started");
            return;
        };
        self.attach_session_commands(tab_idx, &closed.tab, &spawned, false);
        // The tab that was in front may have moved one place to the right.
        let previous = closed_tabs::index_after_insert(old_active, tab_idx);
        self.state.active_tab = tab_idx;
        self.state.last_tab = Some(previous);
        self.state.on_active_tab_changed();
        if previous != old_active
            && let Some(pane_id) = old_pane
        {
            // `apply_effects` reports the focus change by the old tab index,
            // which now points at another tab: tell the pane it lost focus here.
            self.send_pane_focus_seq(previous, pane_id, false);
        }
        self.request_redraw();
    }

    /// Remembers each restored pane's session command on the pane, so saving
    /// the session again writes it back, and with `run` also types it into the
    /// pane's shell. A fallback pane (not in `spawned`) gets nothing.
    fn attach_session_commands(
        &mut self,
        tab_idx: usize,
        tab_sess: &session::SavedTab,
        spawned: &[(usize, usize)],
        run: bool,
    ) {
        let to_run =
            session::commands_to_run(&tab_sess.pane_commands, tab_sess.pane_cwds.len(), spawned);
        for (pane_id, command) in to_run {
            let Some(entry) = self.state.tabs[tab_idx].panes.get_mut(&pane_id) else {
                continue;
            };
            entry.session_command = Some(command.to_string());
            if !run {
                continue;
            }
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
