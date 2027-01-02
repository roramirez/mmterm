use arboard::Clipboard;

use crate::input::InputMode;
use crate::input::keybindings::Action;
use crate::ui::SplitDir;
use crate::{AppEffect, pane_ops, session};
use winit::event::KeyEvent;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::Fullscreen;

use super::App;

pub(super) fn bracketed_paste_encode(text: &str, bracketed: bool) -> Vec<u8> {
    let mut data = Vec::new();
    if bracketed {
        data.extend_from_slice(b"\x1b[200~");
    }
    data.extend_from_slice(text.as_bytes());
    if bracketed {
        data.extend_from_slice(b"\x1b[201~");
    }
    data
}

impl App {
    pub(crate) fn request_redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    pub(crate) fn execute_action(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        let focus_before = self.focused_pane();
        let effects = self.state.dispatch_action(action);
        self.apply_effects(effects, focus_before, event_loop);
    }

    /// The focused `(tab index, pane id)`.
    pub(crate) fn focused_pane(&self) -> (usize, usize) {
        (
            self.state.active_tab,
            self.state.tabs[self.state.active_tab].active,
        )
    }

    /// Run the effects of an action. `focus_before` is the pane that had focus
    /// before the action was dispatched, so focus reports can be sent if it moved.
    pub(crate) fn apply_effects(
        &mut self,
        effects: Vec<AppEffect>,
        focus_before: (usize, usize),
        event_loop: &ActiveEventLoop,
    ) {
        for effect in effects {
            match effect {
                AppEffect::Redraw => self.request_redraw(),
                AppEffect::Quit => {
                    event_loop.exit();
                }
                AppEffect::SaveSessionAndQuit => {
                    let s = self.build_saved_session();
                    let path = self.session_path();
                    if let Err(e) = session::save_to(&path, &s) {
                        log::warn!("session save failed: {e}");
                    }
                    event_loop.exit();
                }
                AppEffect::QuitPending => self.request_redraw(),
                AppEffect::ToggleFullscreen => self.do_toggle_fullscreen(),
                AppEffect::NewTab => self.do_new_tab(),
                AppEffect::ClosePane => self.do_close_pane(event_loop),
                AppEffect::CloseTab => self.close_tab(event_loop),
                AppEffect::SplitPane(dir) => self.do_split(dir),
                AppEffect::AutoSplitPane => self.do_auto_split(),
                AppEffect::ChangeFontSize(delta) => self.change_font_size(delta),
                AppEffect::ResizePane { split_h, delta } => self.do_resize_pane(split_h, delta),
                AppEffect::ToggleLog => self.do_toggle_log(),
                AppEffect::SendToPty(bytes) => self.do_send_to_pty(bytes),
                AppEffect::Paste => self.do_paste(),
                AppEffect::RotatePanes(forward) => self.do_rotate_panes(forward),
                AppEffect::ScreenshotOpen => {
                    let (w, h) = self.surface_size;
                    let half = w.min(h) / 4;
                    self.state.tab_mut().mode = InputMode::Screenshot {
                        cx: w / 2,
                        cy: h / 2,
                        half_w: half,
                        half_h: half,
                    };
                    self.request_redraw();
                }
            }
        }
        let focus_after = self.focused_pane();
        if focus_before != focus_after {
            self.send_pane_focus_seq(focus_before.0, focus_before.1, false);
            self.send_pane_focus_seq(focus_after.0, focus_after.1, true);
        }
    }

    /// Run the commands chosen from the native menu bar since the last wakeup.
    pub(crate) fn run_menu_commands(&mut self, event_loop: &ActiveEventLoop) {
        for tag in crate::ui::menu::PENDING.take() {
            if self.state.tabs.is_empty() {
                return; // an exit is already pending
            }
            let Some(action) = crate::ui::menu::action_for_tag(tag) else {
                continue;
            };
            let dialog_open = self.state.quit_pending
                || self.state.close_tab_pending
                || self.state.pending_paste.is_some()
                || self.state.config_panel.is_some();
            if crate::ui::menu::command_allowed(&action, self.state.mode(), dialog_open) {
                self.execute_action(action, event_loop);
            }
        }
    }

    pub(crate) fn send_pane_focus_seq(&mut self, tab_idx: usize, pane_id: usize, gained: bool) {
        if let Some(entry) = self
            .state
            .tabs
            .get_mut(tab_idx)
            .and_then(|t| t.panes.get_mut(&pane_id))
            && entry.pane.grid_read().is_some_and(|g| g.focus_report)
        {
            let seq: &[u8] = if gained { b"\x1b[I" } else { b"\x1b[O" };
            let _ = entry.pty.write_input(seq);
        }
    }

    pub(crate) fn do_auto_split(&mut self) {
        let active = self.tab().active;
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let rect = self
            .tab()
            .layout
            .rects_scaled(tab_h, status_h)
            .into_iter()
            .find(|(id, _)| *id == active)
            .map(|(_, r)| r)
            .unwrap_or([0, tab_h, 100, 100]);
        let dir = if rect[2] >= rect[3] {
            SplitDir::H
        } else {
            SplitDir::V
        };
        self.do_split(dir);
    }

    pub(crate) fn do_resize_pane(&mut self, split_h: bool, delta: f32) {
        let active = self.tab().active;
        let ai = self.state.active_tab;
        self.state.tabs[ai]
            .layout
            .nudge_pane(active, split_h, delta);
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[ai], tab_h, status_h, pane_padding);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    pub(crate) fn do_rotate_panes(&mut self, forward: bool) {
        let ai = self.state.active_tab;
        self.state.tabs[ai].layout.rotate_leaves(forward);
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[ai], tab_h, status_h, pane_padding);
        self.request_redraw();
    }

    pub(crate) fn do_toggle_log(&mut self) {
        let active = self.tab().active;
        let log_dir = self.state.config.logging.log_dir.clone();
        if let Some(entry) = self.tab_mut().panes.get_mut(&active) {
            match entry.log_file.lock() {
                Ok(mut guard) => {
                    if guard.is_some() {
                        *guard = None;
                        log::info!("Logging stopped for pane {active}");
                    } else {
                        *guard = pane_ops::open_log_file(active, &log_dir);
                    }
                }
                Err(e) => log::warn!("log_file lock poisoned, toggle skipped: {e}"),
            }
        }
    }

    pub(crate) fn do_paste(&mut self) {
        let text = self
            .state
            .clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .or_else(|| Clipboard::new().ok()?.get_text().ok());
        if let Some(text) = text {
            self.paste_text(text, false);
        } else {
            log::warn!("Clipboard read failed");
        }
    }

    /// Send clipboard text to the panes that receive typed input, first gating
    /// multi-line pastes behind a confirmation overlay when
    /// `window.paste_confirm_lines` is set.
    ///
    /// `always_bracketed` wraps the text in bracketed-paste markers whatever
    /// the pane asked for; otherwise each pane's own state decides.
    ///
    /// The raw text is stashed in `pending_paste` and re-encoded at confirm
    /// time so the pane's bracketed-paste state is read when the bytes are sent.
    pub(crate) fn paste_text(&mut self, text: String, always_bracketed: bool) {
        let threshold = self.state.config.window.paste_confirm_lines;
        if threshold > 0 && text.matches('\n').count() >= threshold {
            self.state.pending_paste = Some(text);
            self.request_redraw();
            return;
        }
        self.write_paste(&text, always_bracketed);
    }

    /// The panes of the active tab that receive typed input: the focused one,
    /// or all of them while the tab broadcasts its input.
    pub(crate) fn input_targets(&self) -> Vec<usize> {
        let tab = self.tab();
        crate::input::broadcast::input_targets(
            tab.broadcast_input,
            tab.active,
            tab.panes.keys().copied(),
        )
    }

    /// Write pasted text to every pane that receives typed input, encoded for
    /// each pane's own bracketed-paste state unless `always_bracketed`.
    pub(crate) fn write_paste(&mut self, text: &str, always_bracketed: bool) {
        for id in self.input_targets() {
            if let Some(entry) = self.tab_mut().panes.get_mut(&id) {
                let bracketed =
                    always_bracketed || entry.pane.grid_read().is_some_and(|g| g.bracketed_paste);
                let data = bracketed_paste_encode(text, bracketed);
                let _ = entry.pty.write_input(&data);
            }
        }
    }

    pub(crate) fn do_toggle_fullscreen(&mut self) {
        if let Some(w) = &self.window {
            let fs = if w.fullscreen().is_some() {
                None
            } else {
                Some(Fullscreen::Borderless(None))
            };
            w.set_fullscreen(fs);
        }
    }

    pub(crate) fn do_new_tab(&mut self) {
        let (w, h) = self
            .window
            .as_ref()
            .map(|win| {
                let s = win.inner_size();
                (s.width, s.height)
            })
            .unwrap_or((800, 600));
        self.new_tab(w, h);
    }

    pub(crate) fn do_send_to_pty(&mut self, bytes: Vec<u8>) {
        for id in self.input_targets() {
            if let Some(entry) = self.tab_mut().panes.get_mut(&id) {
                let _ = entry.pty.write_input(&bytes);
            }
        }
    }

    pub(crate) fn change_font_size(&mut self, delta: f32) {
        let idx = self.state.active_tab;
        let active = self.state.tabs[idx].active;
        let Some(logical) = self.state.tabs[idx]
            .panes
            .get(&active)
            .map(|e| e.logical_font_size)
        else {
            return;
        };
        let Some((new_logical, new_metrics)) =
            crate::scaling::apply_font_delta(logical, delta, self.scale, &mut self.renderer)
        else {
            return;
        };
        if let Some(entry) = self.state.tabs[idx].panes.get_mut(&active) {
            entry.logical_font_size = new_logical;
            entry.metrics = new_metrics;
        }
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        // Re-grids only the active pane: sibling metrics + rects are unchanged,
        // so their cols/rows don't change and they are left alone.
        Self::sync_pane_sizes_tab(&mut self.state.tabs[idx], tab_h, status_h, pane_padding);
    }

    pub(crate) fn should_swallow_key(&mut self, event: &KeyEvent) -> bool {
        if self.state.swallow_next_tab {
            self.state.swallow_next_tab = false;
            if event.logical_key == Key::Named(NamedKey::Tab) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "input_ops_test.rs"]
mod tests;
