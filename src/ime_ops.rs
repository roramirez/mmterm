//! `impl App` — input-method (IME) events: enabling composition on the
//! window, routing committed text and tracking the preedit.

use std::time::Instant;

use winit::event::Ime;
use winit::event_loop::ActiveEventLoop;

use winit::keyboard::{Key, NamedKey};

use crate::input::ime::{self, CommitTarget, CompositionKey};
use crate::input::keybindings::Action;

use super::App;

impl App {
    /// Allow or forbid composition on the window to match `general.ime` and
    /// the current mode. Cheap when nothing changed; called after every
    /// window event so a mode switch takes effect before the next key.
    pub(crate) fn sync_ime_allowed(&mut self) {
        let want = !self.state.tabs.is_empty()
            && ime::ime_allowed(
                self.state.config.general.ime,
                self.state.mode(),
                &self.state.ime_context(),
            );
        if want == self.ime_allowed {
            return;
        }
        let Some(window) = &self.window else { return };
        window.set_ime_allowed(want);
        self.ime_allowed = want;
        if !want {
            self.ime_area = None;
            if self.state.ime_preedit.take().is_some() {
                window.request_redraw();
            }
        }
    }

    /// Tell the input method where the cursor is (physical pixels), so its
    /// candidate window opens next to it. Skipped when unchanged.
    pub(crate) fn report_ime_area(&mut self, area: Option<[u32; 4]>) {
        if !self.ime_allowed || area == self.ime_area {
            return;
        }
        self.ime_area = area;
        if let (Some([x, y, w, h]), Some(window)) = (area, &self.window) {
            window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(x, y),
                winit::dpi::PhysicalSize::new(w, h),
            );
        }
    }

    /// True when `event` must not be handled because a composition is in
    /// progress (always false unless `general.ime` produced a preedit).
    pub(crate) fn key_taken_by_composition(&mut self, event: &winit::event::KeyEvent) -> bool {
        let is_escape = event.logical_key == Key::Named(NamedKey::Escape);
        match ime::composition_key(self.state.ime_preedit.as_ref(), is_escape) {
            CompositionKey::Deliver => false,
            CompositionKey::Swallow => true,
            CompositionKey::SwallowAndClear => {
                self.state.ime_preedit = None;
                self.request_redraw();
                true
            }
        }
    }

    pub(crate) fn handle_ime(&mut self, event: Ime, event_loop: &ActiveEventLoop) {
        // Events can still be queued after composition was switched off.
        if !self.ime_allowed {
            self.state.ime_preedit = None;
            return;
        }
        if let Ime::Commit(text) = &event {
            self.commit_ime_text(text, event_loop);
        }
        self.state.ime_preedit = ime::preedit_after(self.state.ime_preedit.take(), &event);
        self.state.cursor_blink = true;
        self.state.blink_last = Instant::now();
        self.request_redraw();
    }

    fn commit_ime_text(&mut self, text: &str, event_loop: &ActiveEventLoop) {
        if text.is_empty() {
            return;
        }
        let ctx = self.state.ime_context();
        match ime::commit_target(self.state.mode(), &ctx) {
            CommitTarget::Ignore => {}
            // Passthrough writes straight to the PTY, like its key presses.
            CommitTarget::Pty if ctx.passthrough => self.do_send_to_pty(text.as_bytes().to_vec()),
            CommitTarget::Pty => {
                self.execute_action(Action::SendToPty(text.as_bytes().to_vec()), event_loop);
            }
            target => {
                if self.state.ime_commit_to_prompt(target, text) && target == CommitTarget::Search {
                    self.update_search_matches();
                }
            }
        }
    }
}
