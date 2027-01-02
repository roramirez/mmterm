use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use chrono::Local;

use super::{screenshot, views};
use crate::AppState;
use crate::input::InputMode;
use crate::renderer::Renderer;
use crate::ui::{command_palette, statusbar};
use winit::event::Modifiers;
use winit::event_loop::ActiveEventLoop;

use crate::App;

pub(crate) fn bell_flash_intensity(start: Option<Instant>) -> Option<f32> {
    const BELL_DURATION_MS: f32 = 150.0;
    let start = start?;
    let elapsed_ms = start.elapsed().as_secs_f32() * 1000.0;
    if elapsed_ms >= BELL_DURATION_MS {
        None
    } else {
        let t = elapsed_ms / BELL_DURATION_MS;
        Some(1.0 - t * t)
    }
}

pub(super) fn draw_overlays(
    renderer: &mut Renderer,
    state: &AppState,
    pixels: &mut [u32],
    w: u32,
    h: u32,
) {
    if let Some(panel) = &state.config_panel {
        renderer.draw_config_panel(pixels, w, h, panel, &state.theme);
    }
    if let InputMode::CommandPalette { query, selected } = state.mode() {
        let tab_labels: Vec<String> = super::views::build_tab_titles(state)
            .into_iter()
            .map(|(label, _, _)| label)
            .collect();
        let rows: Vec<(String, String)> = command_palette::items(query, &tab_labels)
            .into_iter()
            .map(|item| command_palette::item_text(item, &tab_labels))
            .collect();
        let entries: Vec<(&str, &str)> = rows
            .iter()
            .map(|(label, shortcut)| (label.as_str(), shortcut.as_str()))
            .collect();
        renderer.draw_command_palette(
            pixels,
            w,
            h,
            query,
            &entries,
            command_palette::total_items(tab_labels.len()),
            *selected,
            &state.theme,
        );
    }
    if state.quit_pending {
        renderer.draw_quit_confirm(pixels, w, h, &state.theme);
    }
    if state.close_tab_pending {
        let pane_count = state
            .tabs
            .get(state.active_tab)
            .map_or(0, |t| t.panes.len());
        renderer.draw_close_tab_confirm(pixels, w, h, pane_count, &state.theme);
    }
    if let Some(text) = &state.pending_paste {
        let lines = text.matches('\n').count() + 1;
        renderer.draw_paste_confirm(pixels, w, h, lines, &state.theme);
    }
    if matches!(state.mode(), InputMode::QuitSave) {
        renderer.draw_save_session_confirm(pixels, w, h, &state.theme);
    }
    if let &InputMode::Screenshot {
        cx,
        cy,
        half_w,
        half_h,
    } = state.mode()
    {
        renderer.draw_screenshot_selector(pixels, w, h, cx, cy, half_w, half_h);
    }
    if let &InputMode::ScreenshotName {
        cx,
        cy,
        half_w,
        half_h,
        ref name,
    } = state.mode()
    {
        renderer.draw_screenshot_name_input(
            pixels,
            w,
            h,
            cx,
            cy,
            half_w,
            half_h,
            name,
            &state.theme,
        );
    }
}

impl App {
    /// True while the active pane's program holds synchronized output (?2026h)
    /// and nothing of mmterm's own needs drawing. The hold ends by itself after
    /// `SYNC_OUTPUT_TIMEOUT`, and never applies while the user is outside Insert
    /// mode or has a dialog, prompt or panel open — those must stay responsive
    /// whatever the program in the pane is doing.
    fn active_grid_synchronized(&self) -> bool {
        if self.state.tab_bar_mouse_blocked() || !matches!(self.state.mode(), InputMode::Insert) {
            return false;
        }
        let tab = &self.state.tabs[self.state.active_tab];
        let now = Instant::now();
        tab.panes
            .get(&tab.active)
            .and_then(|e| e.pane.grid_read().map(|g| g.holds_frame(now)))
            .unwrap_or(false)
    }

    pub(crate) fn redraw(&mut self) {
        // No tabs means startup failed to spawn any pane and an exit is pending;
        // skip the frame rather than indexing an empty `tabs`.
        if self.state.tabs.is_empty() {
            return;
        }
        // Synchronized output (?2026): the running program is mid-update, so skip
        // the frame entirely — the window keeps the last presented buffer and never
        // shows a partial screen. The next PTY byte (the ?2026l reset) redraws, and
        // so does the blink tick once the hold times out.
        if self.active_grid_synchronized() {
            return;
        }
        if self.state.blink_last.elapsed()
            >= Duration::from_millis(self.state.config.window.cursor_blink_ms as u64)
        {
            self.state.blink_last = Instant::now();
            self.state.cursor_blink = !self.state.cursor_blink;
        }

        // Compute scaled chrome heights before any mutable borrow of self.surface.
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let tab_position = self.tab_position();

        let Some(surface) = &mut self.surface else {
            return;
        };
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let (w, h) = (size.width, size.height);
        if w == 0 || h == 0 {
            return;
        }

        if self.surface_size != (w, h)
            && let (Ok(wn), Ok(hn)) = (NonZeroU32::try_from(w), NonZeroU32::try_from(h))
        {
            let _ = surface.resize(wn, hn);
            self.surface_size = (w, h);
        }

        // Task 15: mirror App.scale into Renderer.scale each frame so all
        // chrome math uses the current scale even without a ScaleFactorChanged event.
        self.renderer.scale = self.scale;
        self.renderer.tab_position = tab_position;

        // A surface that cannot hand out a buffer (lost window, compositor
        // hiccup) costs this frame only; the next redraw tries again.
        let mut buf = match surface.buffer_mut() {
            Ok(buf) => buf,
            Err(e) => {
                log::warn!("frame skipped: no surface buffer: {e}");
                return;
            }
        };
        let pixels: &mut [u32] = &mut buf;

        if self.state.tabs.is_empty() {
            if let Err(e) = buf.present() {
                log::warn!("frame not presented: {e}");
            }
            return;
        }

        {
            // The active tab is on screen: whatever it had to report is seen.
            let tab = &mut self.state.tabs[self.state.active_tab];
            tab.has_activity = false;
            tab.has_bell = false;
            tab.has_failed = false;
        }

        let (separators, zoomed, active_id) = {
            let tab = &self.state.tabs[self.state.active_tab];
            (
                tab.layout.separators_scaled(tab_h, status_h),
                tab.zoomed,
                tab.active,
            )
        };

        // Read grid metadata that needs a read-lock BEFORE acquiring render guards.
        // Acquiring the same grid's read-lock twice from the same thread (once via
        // guards, once for cwd/osc_title) can deadlock when a writer is waiting
        // (writer-preference RwLock semantics).
        let home = std::env::var("HOME").unwrap_or_default();
        // Read grid metadata and logging state in separate lock acquisitions.
        // log_file.lock() must not be held while grid.read() is held:
        // the parser thread acquires log_file.lock first, then grid.write;
        // holding grid.read + waiting for log_file can stall both threads.
        let (cwd_full, pane_osc_title_raw, shell_state, last_exit_code) = self.state.tabs
            [self.state.active_tab]
            .panes
            .get(&active_id)
            .and_then(|e| {
                e.pane.grid_read().map(|g| {
                    let osc_title = g.osc_title.clone();
                    (g.cwd.clone(), osc_title, g.shell_state, g.last_exit_code)
                })
            })
            .unwrap_or((None, None, crate::terminal::grid::ShellState::Unknown, None));
        let cwd_raw = cwd_full
            .as_deref()
            .map(|p| statusbar::shorten_home(p, &home));
        // `%git`: the branch is cached, so the disk (and the shell's cwd, when
        // the pane reported none) is only read when the cache entry expires.
        let git_branch = if self.state.config.status_bar.right.contains("%git") {
            let tab = &self.state.tabs[self.state.active_tab];
            self.state
                .git_branch
                .get((active_id, cwd_full.clone()), Instant::now(), || {
                    let dir = cwd_full
                        .as_deref()
                        .map(std::path::PathBuf::from)
                        .or_else(|| tab.panes.get(&active_id).and_then(|e| e.pty.cwd()))?;
                    crate::ui::git_branch::branch_of(&dir)
                })
                .map(str::to_string)
        } else {
            None
        };
        // Shell integration UI is gated: when disabled, suppress the indicators.
        let (shell_state, last_exit_code) = if self.state.config.general.shell_integration {
            (shell_state, last_exit_code)
        } else {
            (crate::terminal::grid::ShellState::Unknown, None)
        };
        let is_logging = self.state.tabs[self.state.active_tab]
            .panes
            .get(&active_id)
            .is_some_and(|e| e.log_file.lock().is_ok_and(|g| g.is_some()));

        // build_tab_titles acquires short-lived read-locks (osc_title) on pane grids.
        // It must run BEFORE the render guards block — holding read-locks via guards
        // while also acquiring new read-locks causes a deadlock when the parser thread
        // is waiting for the write-lock (Linux RwLock writer-preference blocks new readers).
        let tab_titles = views::build_tab_titles(&self.state);

        // Clone grid Arcs so guards are independent of &self.state lifetime.
        // This allows &mut self.state after the rendering block (e.g. screenshot clipboard).
        let grid_arcs: Vec<(
            usize,
            std::sync::Arc<std::sync::RwLock<crate::terminal::Grid>>,
        )> = {
            let tab = &self.state.tabs[self.state.active_tab];
            tab.panes
                .iter()
                .map(|(id, e)| (*id, e.pane.grid.clone()))
                .collect()
        };

        let screenshot_outcome = {
            let guards: Vec<(usize, std::sync::RwLockReadGuard<crate::terminal::Grid>)> = grid_arcs
                .iter()
                .filter_map(|(id, arc)| match arc.read() {
                    Ok(g) => Some((*id, g)),
                    Err(e) => {
                        log::warn!("grid read lock poisoned, skipping pane {id}: {e}");
                        None
                    }
                })
                .collect();
            let views = views::collect_pane_views(&self.state, &guards, w, h, tab_h, status_h);

            let draw_separators: &[[u32; 4]] = if zoomed { &[] } else { &separators };
            let right_template = &self.state.config.status_bar.right;
            let right_text = statusbar::resolve(
                right_template,
                &statusbar::StatusVars {
                    cwd: cwd_raw.as_deref(),
                    git: git_branch.as_deref(),
                    host: statusbar::hostname(),
                    cmd: pane_osc_title_raw.as_deref(),
                },
                &Local::now(),
            );
            let bell_flash_intensity =
                bell_flash_intensity(self.state.tabs[self.state.active_tab].bell_flash_start);
            let pane_title_raw = pane_osc_title_raw.as_deref();
            let pwd_in_right = self.state.config.status_bar.right.contains("%pwd");
            // `%cmd` already shows the title on the right: not twice.
            let pane_title = if right_template.contains("%cmd") {
                None
            } else {
                statusbar::pane_title_for_display(pane_title_raw, pwd_in_right, cwd_raw.as_deref())
            };
            let update_badge = if let Some(v) = self.state.update_applied {
                Some(crate::renderer::UpdateBadge::Applied(v.to_string()))
            } else {
                self.state
                    .available_update
                    .map(|v| crate::renderer::UpdateBadge::Available(v.to_string()))
            };
            self.renderer.draw(
                pixels,
                w,
                h,
                &views,
                draw_separators,
                self.state.mode(),
                self.state.tabs[self.state.active_tab].passthrough,
                &tab_titles,
                self.state.search_matches.len(),
                self.state.search_current,
                self.state.search_case_insensitive,
                right_text.as_deref(),
                pane_title,
                self.state.config.window.inactive_dim,
                bell_flash_intensity,
                self.state.config.general.visual_bell,
                is_logging,
                shell_state,
                last_exit_code,
                &self.state.theme,
                update_badge.as_ref(),
                self.state.hovered_url.as_deref(),
                self.state.config.window.opacity,
            );

            // Capture screenshot before overlays; views/guards still alive here.
            self.pending_screenshot
                .take()
                .map(|([px, py, pw, ph], name)| {
                    screenshot::save_screenshot(
                        pixels,
                        w,
                        [px, py, pw, ph],
                        &self.state.config.general.screenshot_dir,
                        &name,
                    )
                })
            // guards, views dropped at end of block
        };

        // Apply screenshot result after views/guards are dropped (needs &mut self.state).
        if let Some(result) = screenshot_outcome {
            match result {
                Ok(path) => self
                    .state
                    .copy_text_to_clipboard(path.to_string_lossy().into_owned()),
                Err(e) => log::warn!("screenshot save failed: {e}"),
            }
        }

        draw_overlays(&mut self.renderer, &self.state, pixels, w, h);
        if let Err(e) = buf.present() {
            log::warn!("frame not presented: {e}");
        }
    }

    pub(crate) fn handle_focus_changed(&mut self, gained: bool) {
        if gained {
            self.state.swallow_next_tab = true;
        } else {
            self.modifiers = Modifiers::default();
        }
        if self.state.tabs.is_empty() {
            return;
        }
        let active_tab = self.state.active_tab;
        let tab_active = self.state.tabs[active_tab].active;
        self.send_pane_focus_seq(active_tab, tab_active, gained);
    }

    pub(crate) fn handle_redraw_requested(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_update();
        let exited = self.drain_effects();
        if !exited.is_empty() {
            let focused_before = self.state.tabs[self.state.active_tab].active;
            for (_, pane_id) in exited {
                self.close_exited_pane(pane_id, event_loop);
            }
            // Focus moved because the focused pane is gone: tell the pane that
            // took its place (the keyboard paths do this in `execute_action`).
            if let Some(tab) = self.state.tabs.get(self.state.active_tab)
                && tab.active != focused_before
            {
                let (tab_idx, pane_id) = (self.state.active_tab, tab.active);
                self.send_pane_focus_seq(tab_idx, pane_id, true);
            }
        }
        self.redraw();
    }
}
