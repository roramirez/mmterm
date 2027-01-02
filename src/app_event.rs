use std::time::Instant;

use arboard::Clipboard;
use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::CursorIcon;

use crate::config::Config;
use crate::config::tui_config::ConfigAction;
use crate::input::keybindings::Action;
use crate::input::mouse::{WheelContext, WheelTarget, encode_alt_scroll, wheel_target};
use crate::input::{InputMode, handle_ctrl_w, handle_key, handle_key_passthrough};
use crate::search;
use crate::session;
use crate::ui::scrollbar::{self, Bar, Drag, Hit};
use crate::ui::tabs::{self, TabBarButton, TabBarCommand};
use crate::ui::{SplitDir, command_palette, layout::SeparatorHandle};

use super::App;

/// The text a key press adds to the command palette query, if any. The space
/// bar arrives as a named key, not as a character.
fn palette_typed_text(key: &Key) -> Option<&str> {
    match key {
        Key::Named(NamedKey::Space) => Some(" "),
        Key::Character(s) => Some(s.as_str()),
        _ => None,
    }
}

fn palette_move_selection(selected: usize, filtered_len: usize, up: bool) -> usize {
    if filtered_len == 0 {
        0
    } else if up {
        selected.saturating_sub(1)
    } else {
        (selected + 1).min(filtered_len - 1)
    }
}

/// Whether a mouse click is reported to the application instead of being
/// handled locally. `bypass` is set when the press started with Shift held —
/// the xterm convention for reaching the terminal's own selection and links
/// while a full-screen application has mouse reporting enabled.
fn forward_click_to_pty(mouse_mode: u16, btn_code: u8, bypass: bool) -> bool {
    mouse_mode >= 1000 && btn_code < 3 && !bypass
}

/// How a key press in the tab-rename prompt is handled.
#[derive(Debug, PartialEq, Eq)]
enum RenameChord {
    /// Ctrl/Cmd+V: insert the clipboard text.
    Paste,
    /// Another Ctrl/Cmd chord: do nothing rather than type its letter.
    Ignore,
    /// A plain key: edit the name.
    Edit,
}

/// Whether a key press in Search mode is Alt+C, the case-sensitivity toggle.
/// `unmodified` is the key without modifiers: on macOS Option+C arrives as
/// the composed character `ç`, so the logical key alone would miss it.
fn search_case_toggle(alt: bool, logical: &Key, unmodified: &Key) -> bool {
    let is_c = |k: &Key| matches!(k, Key::Character(s) if s.eq_ignore_ascii_case("c"));
    alt && (is_c(logical) || is_c(unmodified))
}

fn rename_chord(key: &Key, ctrl_or_cmd: bool) -> RenameChord {
    match key {
        Key::Character(s) if ctrl_or_cmd && s.eq_ignore_ascii_case("v") => RenameChord::Paste,
        Key::Character(_) if ctrl_or_cmd => RenameChord::Ignore,
        _ => RenameChord::Edit,
    }
}

fn cursor_icon_for_hover(hover_sep: Option<&SeparatorHandle>, has_url: bool) -> CursorIcon {
    if let Some(h) = hover_sep {
        match h.dir {
            SplitDir::H => CursorIcon::ColResize,
            SplitDir::V => CursorIcon::RowResize,
        }
    } else if has_url {
        CursorIcon::Pointer
    } else {
        CursorIcon::Text
    }
}

impl App {
    pub(super) fn handle_search_key(&mut self, event: &winit::event::KeyEvent) {
        let query = if let InputMode::Search { query, .. } = self.state.mode() {
            query.clone()
        } else {
            return;
        };
        {
            use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
            if search_case_toggle(
                self.modifiers.state().alt_key(),
                &event.logical_key,
                &event.key_without_modifiers(),
            ) {
                // Alt+C toggles case-insensitive matching and recomputes live.
                self.state.search_case_insensitive = !self.state.search_case_insensitive;
                self.update_search_matches();
                return;
            }
        }
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.state.push_search_history(query);
                crate::history::save_search_history(&self.state.search_history);
                self.state.tab_mut().mode = InputMode::Normal;
                self.state.search_matches.clear();
            }
            Key::Named(NamedKey::Enter) if !self.state.search_matches.is_empty() => {
                self.state.push_search_history(query);
                crate::history::save_search_history(&self.state.search_history);
                let next = (self.state.search_current + 1) % self.state.search_matches.len();
                self.scroll_to_match(next);
            }
            Key::Named(NamedKey::ArrowUp) => {
                let len = self.state.search_history.len();
                if len == 0 {
                    return;
                }
                let history_pos = if let InputMode::Search { history_pos, .. } = self.state.mode() {
                    *history_pos
                } else {
                    return;
                };
                let new_idx = match history_pos {
                    None => {
                        self.state.search_before_history = query.clone();
                        len - 1
                    }
                    Some((0, _)) => 0,
                    Some((i, _)) => i - 1,
                };
                let new_query = self.state.search_history[new_idx].clone();
                self.state.tab_mut().mode = InputMode::Search {
                    query: new_query,
                    history_pos: Some((new_idx, len)),
                };
                self.update_search_matches();
            }
            Key::Named(NamedKey::ArrowDown) => {
                let history_pos = if let InputMode::Search { history_pos, .. } = self.state.mode() {
                    *history_pos
                } else {
                    return;
                };
                let len = self.state.search_history.len();
                match history_pos {
                    None => {}
                    Some((i, _)) if i + 1 >= len => {
                        let restored = self.state.search_before_history.clone();
                        self.state.tab_mut().mode = InputMode::Search {
                            query: restored,
                            history_pos: None,
                        };
                        self.update_search_matches();
                    }
                    Some((i, _)) => {
                        let new_idx = i + 1;
                        let new_query = self.state.search_history[new_idx].clone();
                        self.state.tab_mut().mode = InputMode::Search {
                            query: new_query,
                            history_pos: Some((new_idx, len)),
                        };
                        self.update_search_matches();
                    }
                }
            }
            Key::Named(NamedKey::Backspace) => {
                let mut q = query;
                q.pop();
                self.state.tab_mut().mode = InputMode::Search {
                    query: q,
                    history_pos: None,
                };
                self.update_search_matches();
            }
            Key::Character(s) if s == "\x03" || s == "c" => {
                self.copy_current_match();
            }
            Key::Character(s) => {
                let mut q = query;
                q.push_str(s);
                self.state.tab_mut().mode = InputMode::Search {
                    query: q,
                    history_pos: None,
                };
                self.update_search_matches();
            }
            _ => {}
        }
    }

    pub(super) fn handle_command_palette_key(
        &mut self,
        event: &winit::event::KeyEvent,
        event_loop: &ActiveEventLoop,
    ) {
        let (query, selected) =
            if let InputMode::CommandPalette { query, selected } = self.state.mode() {
                (query.clone(), *selected)
            } else {
                return;
            };

        let tab_labels = self.palette_tab_labels();
        let filtered = command_palette::items(&query, &tab_labels);
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.state.tab_mut().mode = InputMode::Insert;
            }
            Key::Named(NamedKey::ArrowUp) => {
                self.state.tab_mut().mode = InputMode::CommandPalette {
                    query,
                    selected: palette_move_selection(selected, filtered.len(), true),
                };
            }
            Key::Named(NamedKey::ArrowDown) => {
                self.state.tab_mut().mode = InputMode::CommandPalette {
                    query,
                    selected: palette_move_selection(selected, filtered.len(), false),
                };
            }
            Key::Named(NamedKey::Enter) => {
                self.state.tab_mut().mode = InputMode::Insert;
                if let Some(&item) = filtered.get(selected) {
                    self.execute_action(command_palette::item_action(item), event_loop);
                }
            }
            Key::Named(NamedKey::Backspace) => {
                let mut q = query;
                q.pop();
                self.state.tab_mut().mode = InputMode::CommandPalette {
                    selected: 0,
                    query: q,
                };
            }
            key => {
                if let Some(text) = palette_typed_text(key) {
                    let mut q = query;
                    q.push_str(text);
                    self.state.tab_mut().mode = InputMode::CommandPalette {
                        selected: 0,
                        query: q,
                    };
                }
            }
        }
    }

    /// The tab-bar label of every open tab, for the palette's tab rows.
    fn palette_tab_labels(&self) -> Vec<String> {
        crate::renderer::views::build_tab_titles(&self.state)
            .into_iter()
            .map(|(label, _, _)| label)
            .collect()
    }

    pub(super) fn copy_current_match(&mut self) {
        let Some(&(abs_row, col, len)) = self.state.search_matches.get(self.state.search_current)
        else {
            return;
        };
        let tab_idx = self.state.active_tab;
        let active = self.state.tabs[tab_idx].active;
        let Some(entry) = self.state.tabs[tab_idx].panes.get(&active) else {
            return;
        };
        let Some(grid) = entry.pane.grid_read() else {
            return;
        };
        let text = search::extract_match_text(&grid, abs_row, col, len);
        drop(grid);
        if !text.is_empty() {
            let Some(cb) = self.state.clipboard_mut() else {
                return;
            };
            match cb.set_text(text) {
                Ok(()) => log::info!("Copied search match to clipboard"),
                Err(e) => log::warn!("Clipboard write failed: {e}"),
            }
        }
    }

    pub(super) fn update_search_matches(&mut self) {
        let query = match self.state.mode() {
            InputMode::Search { query, .. } => query.clone(),
            _ => return,
        };

        self.state.search_matches.clear();
        self.state.search_current = 0;

        let tab_idx = self.state.active_tab;
        let active = self.state.tabs[tab_idx].active;

        if let Some(entry) = self.state.tabs[tab_idx].panes.get(&active)
            && let Some(grid) = entry.pane.grid_read()
        {
            self.state.search_matches =
                search::compute_search_matches(&grid, &query, self.state.search_case_insensitive);
        }

        if !self.state.search_matches.is_empty() {
            self.scroll_to_match(0);
        }
    }

    pub(super) fn scroll_to_match(&mut self, idx: usize) {
        if idx >= self.state.search_matches.len() {
            return;
        }
        self.state.search_current = idx;
        let (abs_row, _, _) = self.state.search_matches[idx];

        let tab_idx = self.state.active_tab;
        let active = self.state.tabs[tab_idx].active;

        let (sb_len, grid_rows) = self.state.tabs[tab_idx]
            .panes
            .get(&active)
            .and_then(|e| e.pane.grid_read().map(|g| (g.scrollback.len(), g.rows)))
            .unwrap_or((0, 24));

        let new_offset = search::compute_scroll_offset(abs_row, sb_len, grid_rows);

        if let Some(entry) = self.state.tabs[tab_idx].panes.get_mut(&active) {
            entry.pane.scroll_offset = new_offset;
        }
    }

    pub(super) fn apply_config(&mut self, new_cfg: Config, window: &winit::window::Window) {
        if let Err(e) = self.show_theme(&new_cfg.theme.name) {
            log::warn!("{e} — keeping current theme");
        }
        // When in a scope, the theme is scope-local — don't let it bleed into
        // the global config.toml and affect other sessions.
        if self.scope.is_some() {
            let mut global_cfg = new_cfg.clone();
            global_cfg.theme.name = self.state.config.theme.name.clone();
            global_cfg.save();
        } else {
            new_cfg.save();
        }
        window.set_title(&new_cfg.window.title);
        let tabs_moved = new_cfg.window.tab_position != self.state.config.window.tab_position;
        self.state.config = new_cfg;
        self.state.config_panel = None;
        if tabs_moved {
            self.relayout_tabs();
        }
        if self.scope.is_some() {
            let s = self.build_saved_session();
            let path = self.session_path();
            if let Err(e) = session::save_to(&path, &s) {
                log::warn!("scope session update failed: {e}");
            }
        }
    }

    pub(super) fn handle_rename_key(&mut self, event: &winit::event::KeyEvent) {
        let mods = self.modifiers.state();
        match rename_chord(&event.logical_key, mods.control_key() || mods.super_key()) {
            RenameChord::Paste => {
                let text = self
                    .state
                    .clipboard
                    .as_mut()
                    .and_then(|cb| cb.get_text().ok())
                    .or_else(|| Clipboard::new().ok()?.get_text().ok());
                if let Some(text) = text {
                    self.state.rename_insert_text(&text);
                }
            }
            RenameChord::Ignore => {}
            RenameChord::Edit => self.state.apply_rename_key(&event.logical_key),
        }
    }

    pub(super) fn handle_screenshot_name_key(&mut self, event: &winit::event::KeyEvent) {
        let (cx, cy, half_w, half_h, name) = if let InputMode::ScreenshotName {
            cx,
            cy,
            half_w,
            half_h,
            name,
        } = self.state.mode()
        {
            (*cx, *cy, *half_w, *half_h, name.clone())
        } else {
            return;
        };
        match &event.logical_key {
            Key::Named(NamedKey::Escape) => {
                self.state.tab_mut().mode = InputMode::Insert;
            }
            Key::Named(NamedKey::Enter) => {
                let (w, h) = self.surface_size;
                let x = cx.saturating_sub(half_w);
                let y = cy.saturating_sub(half_h);
                let sw = (half_w * 2).min(w.saturating_sub(x));
                let sh = (half_h * 2).min(h.saturating_sub(y));
                self.pending_screenshot = Some(([x, y, sw, sh], name.trim().to_string()));
                self.state.tab_mut().mode = InputMode::Insert;
            }
            Key::Named(NamedKey::Backspace) => {
                let mut n = name;
                n.pop();
                self.state.tab_mut().mode = InputMode::ScreenshotName {
                    cx,
                    cy,
                    half_w,
                    half_h,
                    name: n,
                };
            }
            Key::Character(s) => {
                let mut n = name;
                n.push_str(s);
                self.state.tab_mut().mode = InputMode::ScreenshotName {
                    cx,
                    cy,
                    half_w,
                    half_h,
                    name: n,
                };
            }
            _ => {}
        }
    }

    pub(super) fn handle_config_key(&mut self, event: &winit::event::KeyEvent) {
        let ctrl = self.modifiers.state().control_key();
        let panel = match &mut self.state.config_panel {
            Some(p) => p,
            None => return,
        };

        let shift = self.modifiers.state().shift_key();
        let action = match &event.logical_key {
            Key::Named(NamedKey::Escape) => panel.handle_escape(),
            Key::Named(NamedKey::Enter) => panel.handle_char('\r'),
            Key::Named(NamedKey::Backspace) => panel.handle_backspace(),
            Key::Named(NamedKey::ArrowUp) => panel.handle_up(),
            Key::Named(NamedKey::ArrowDown) => panel.handle_down(),
            Key::Named(NamedKey::ArrowLeft) => panel.handle_left(),
            Key::Named(NamedKey::ArrowRight) => panel.handle_right(),
            Key::Named(NamedKey::Space) => panel.handle_char(' '),
            Key::Named(NamedKey::Tab) => {
                if shift {
                    panel.jump_section_backward()
                } else {
                    panel.jump_section_forward()
                };
                ConfigAction::None
            }
            Key::Character(s) => {
                if ctrl && s.eq_ignore_ascii_case("s") {
                    panel.save()
                } else {
                    let c = s.chars().next().unwrap_or(' ');
                    panel.handle_char(c)
                }
            }
            _ => ConfigAction::None,
        };

        self.apply_config_action(action);
    }

    fn apply_config_action(&mut self, action: ConfigAction) {
        match action {
            ConfigAction::Save(cfg) => {
                if let Some(w) = self.window.clone() {
                    self.apply_config(*cfg, &w);
                }
            }
            ConfigAction::Cancel => {
                self.state.config_panel = None;
                // Drop a theme that was only being previewed.
                let saved = self.state.config.theme.name.clone();
                if self.theme_watch.name() != saved
                    && let Err(e) = self.show_theme(&saved)
                {
                    log::warn!("{e}");
                }
            }
            ConfigAction::PreviewTheme(name) => {
                if let Err(e) = self.show_theme(&name) {
                    log::warn!("{e}");
                }
            }
            ConfigAction::None => {}
        }
    }

    fn active_grid_params(&self) -> (usize, usize, bool) {
        let tab = self.tab();
        tab.panes
            .get(&tab.active)
            .and_then(|e| {
                e.pane
                    .grid_read()
                    .map(|g| (g.cols, g.rows, g.application_cursor_keys))
            })
            .unwrap_or((80, 24, false))
    }

    /// Handle keyboard input while in passthrough mode.
    /// Returns `true` if the event was consumed and the caller should return.
    fn handle_passthrough_key(&mut self, event: &winit::event::KeyEvent, app_cursor: bool) -> bool {
        if event.state == ElementState::Pressed
            && (self.modifiers.state().control_key()
                || crate::input::keybindings::cmd_held(&self.modifiers))
            && event.logical_key == Key::Character("b".into())
        {
            self.tab_mut().passthrough = false;
            self.request_redraw();
        } else {
            let action = handle_key_passthrough(event, &self.modifiers, app_cursor);
            if let crate::input::keybindings::Action::SendToPty(bytes) = action {
                self.do_send_to_pty(bytes);
            }
        }
        true
    }

    fn separator_at_pixel(&self, px: u32, py: u32) -> Option<crate::ui::layout::SeparatorHandle> {
        let tab = &self.state.tabs[self.state.active_tab];
        if !tab.zoomed {
            tab.layout
                .separator_at_pixel_scaled(px, py, 4, self.tab_h(), self.status_h())
        } else {
            None
        }
    }

    pub(super) fn handle_keyboard_input(
        &mut self,
        event: winit::event::KeyEvent,
        event_loop: &ActiveEventLoop,
    ) {
        self.state.cursor_blink = true;
        self.state.blink_last = Instant::now();

        let (grid_cols, grid_rows, app_cursor) = self.active_grid_params();

        // Passthrough mode: Ctrl+B exits, everything else goes straight to the PTY.
        if self.tab().passthrough {
            self.handle_passthrough_key(&event, app_cursor);
            return;
        }

        if self.try_dispatch_overlay_key(&event, event_loop) {
            return;
        }

        let action = handle_key(
            &event,
            &self.modifiers,
            self.state.mode(),
            grid_cols,
            grid_rows,
            app_cursor,
        );
        self.execute_action(action, event_loop);
    }

    fn try_dispatch_mode_key(
        &mut self,
        event: &winit::event::KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        match self.state.mode() {
            InputMode::RenameTab { .. } => {
                self.handle_rename_key(event);
            }
            InputMode::Search { .. } => {
                self.handle_search_key(event);
            }
            InputMode::CommandPalette { .. } => {
                self.handle_command_palette_key(event, event_loop);
            }
            InputMode::ScreenshotName { .. } => {
                self.handle_screenshot_name_key(event);
            }
            _ => return false,
        }
        self.request_redraw();
        true
    }

    fn try_dispatch_overlay_key(
        &mut self,
        event: &winit::event::KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if self.state.quit_pending {
            let confirmed = matches!(
                event.logical_key,
                Key::Character(ref s) if s.eq_ignore_ascii_case("y")
            );
            self.state.quit_pending = false;
            if confirmed {
                event_loop.exit();
            } else {
                self.request_redraw();
            }
            return true;
        }
        if self.state.close_tab_pending {
            let focus_before = self.focused_pane();
            let effects = self.state.resolve_close_tab_confirm(&event.logical_key);
            self.apply_effects(effects, focus_before, event_loop);
            self.request_redraw();
            return true;
        }
        if let Some(text) = self.state.pending_paste.take() {
            let confirmed = matches!(
                event.logical_key,
                Key::Character(ref s) if s.eq_ignore_ascii_case("y")
            );
            if confirmed {
                let active = self.tab().active;
                if let Some(entry) = self.tab_mut().panes.get_mut(&active) {
                    let bracketed = entry.pane.grid_read().is_some_and(|g| g.bracketed_paste);
                    let data = crate::input_ops::bracketed_paste_encode(&text, bracketed);
                    let _ = entry.pty.write_input(&data);
                }
            }
            self.request_redraw();
            return true;
        }
        if self.state.config_panel.is_some() {
            self.handle_config_key(event);
            self.request_redraw();
            return true;
        }
        if self.try_dispatch_mode_key(event, event_loop) {
            return true;
        }
        if self.state.ctrl_w_pending {
            self.state.ctrl_w_pending = false;
            let action = handle_ctrl_w(event);
            self.execute_action(action, event_loop);
            return true;
        }
        false
    }

    pub(super) fn handle_cursor_moved(&mut self, px: f64, py: f64) {
        self.state.mouse_pos = Some((px, py));
        self.update_hovered_tab();

        if self.state.drag_separator.is_some() {
            self.move_separator_drag(px, py);
            return;
        }
        if let Some(drag) = self.state.scrollbar_drag {
            self.move_scrollbar_drag(drag, py);
            return;
        }

        let hover_sep = self.separator_at_pixel(px as u32, py as u32);

        let url = self.url_at_pixel(px, py);
        let over_chrome = self.pointer_over_tab_bar() || self.scrollbar_under(px, py).is_some();
        let icon = if over_chrome && !self.state.mouse_selecting {
            CursorIcon::Default
        } else {
            cursor_icon_for_hover(hover_sep.as_ref(), url.is_some())
        };
        if let Some(w) = &self.window {
            w.set_cursor(icon);
        }
        let url_changed = self.state.hovered_url != url;
        self.state.hovered_url = url;
        if url_changed {
            self.request_redraw();
        }
        let (mouse_mode, mouse_sgr) = self.active_mouse_mode();
        if mouse_mode >= 1002 && !self.state.mouse_bypass_reporting {
            self.report_pty_mouse_move(px, py, mouse_mode, mouse_sgr);
        } else if self.state.mouse_selecting {
            self.update_mouse_selection(px, py);
            self.request_redraw();
        }
    }

    /// The scrollbar that would take a press at the pixel: the pane, its bar,
    /// its scroll offset and the part hit. `None` while a dialog or prompt
    /// owns the input, or where the separator's grab zone wins.
    fn scrollbar_under(&self, px: f64, py: f64) -> Option<(usize, Bar, usize, Hit)> {
        if self.state.tab_bar_mouse_blocked() {
            return None;
        }
        let found = self.scrollbar_at_pixel(px, py)?;
        let on_separator = self.separator_at_pixel(px as u32, py as u32).is_some();
        scrollbar::takes_press(found.3, on_separator).then_some(found)
    }

    /// Handles a button event on a pane's scrollbar. Returns `true` when the
    /// event was consumed: it is not forwarded to the application, starts no
    /// selection and does not paste. The pane is scrolled without being
    /// focused.
    fn handle_scrollbar_mouse(&mut self, state: ElementState, button: MouseButton) -> bool {
        if state == ElementState::Released {
            if self.state.scrollbar_press != Some(button) {
                return false;
            }
            self.state.scrollbar_press = None;
            self.state.scrollbar_drag = None;
            return true;
        }
        // A selection or separator drag in progress keeps the mouse.
        if self.state.mouse_selecting
            || self.state.drag_separator.is_some()
            || self.state.scrollbar_press.is_some()
        {
            return false;
        }
        let Some((mx, my)) = self.state.mouse_pos else {
            return false;
        };
        let Some((pane_id, bar, offset, hit)) = self.scrollbar_under(mx, my) else {
            return false;
        };
        self.state.scrollbar_press = Some(button);
        if button != MouseButton::Left {
            return true;
        }
        if hit == Hit::Thumb {
            self.state.scrollbar_drag = Some(Drag {
                pane_id,
                start_py: my,
                start_offset: offset,
            });
        } else if self
            .state
            .scroll_pane_to(pane_id, bar.page_offset(hit, offset))
        {
            self.request_redraw();
        }
        true
    }

    fn move_scrollbar_drag(&mut self, drag: Drag, py: f64) {
        let Some((bar, _)) = self.pane_scrollbar(drag.pane_id) else {
            return;
        };
        let offset = bar.drag_offset(drag.start_offset, py - drag.start_py);
        if self.state.scroll_pane_to(drag.pane_id, offset) {
            self.request_redraw();
        }
    }

    fn move_separator_drag(&mut self, px: f64, py: f64) {
        let handle = match self.state.drag_separator {
            Some(h) => h,
            None => return,
        };
        let new_pos = match handle.dir {
            SplitDir::H => px as u32,
            SplitDir::V => py as u32,
        };
        let ai = self.state.active_tab;
        self.state.tabs[ai].layout.move_separator(handle, new_pos);
        let tab_h = self.tab_h();
        let status_h = self.status_h();
        let pane_padding = self.pane_padding();
        Self::sync_pane_sizes_tab(&mut self.state.tabs[ai], tab_h, status_h, pane_padding);
        let icon = match handle.dir {
            SplitDir::H => CursorIcon::ColResize,
            SplitDir::V => CursorIcon::RowResize,
        };
        if let Some(w) = &self.window {
            w.set_cursor(icon);
            w.request_redraw();
        }
    }

    fn report_pty_mouse_move(&mut self, px: f64, py: f64, mouse_mode: u16, mouse_sgr: bool) {
        let report = mouse_mode >= 1003 || self.state.mouse_selecting;
        if report {
            let active = self.tab().active;
            if let Some((col, row)) = self.pixel_to_cell(active, px, py) {
                let btn = if self.state.mouse_selecting { 32 } else { 35 };
                self.send_mouse_event(btn, col, row, false, mouse_sgr);
            }
        }
    }

    fn handle_left_button(&mut self, state: ElementState) -> bool {
        #[cfg(target_os = "macos")]
        if state == ElementState::Pressed
            && self.state.available_update.is_some()
            && let (Some([bx, by, bw, bh]), Some((mx, my))) =
                (self.renderer.update_badge_rect, self.state.mouse_pos)
        {
            let (mx, my) = (mx as u32, my as u32);
            if mx >= bx && mx < bx + bw && my >= by && my < by + bh {
                std::thread::spawn(|| {
                    let _ = crate::update::apply_macos_update();
                });
                self.state.available_update = None;
                self.request_redraw();
                return true;
            }
        }
        if state == ElementState::Released && self.state.drag_separator.take().is_some() {
            return true;
        }
        if state == ElementState::Pressed
            && let Some((mx, my)) = self.state.mouse_pos
            && self.try_start_separator_drag(mx, my)
        {
            return true;
        }
        false
    }

    /// Tracks which tab the pointer is over, redrawing when it changes.
    /// Nothing is highlighted while a dialog or prompt has the input, or
    /// while a drag that started in a pane passes over the tabs.
    pub(super) fn update_hovered_tab(&mut self) {
        let live = !self.state.tab_bar_mouse_blocked()
            && !self.state.mouse_selecting
            && self.state.drag_separator.is_none()
            && self.state.scrollbar_drag.is_none();
        let hovered = self.state.mouse_pos.and_then(|pos| {
            let along = self.along_tab_bar(pos).max(0.0) as u32;
            tabs::hovered_tab(
                live && self.pointer_over_tab_bar(),
                self.renderer.tab_bar_layout.hit(along),
            )
        });
        if self.renderer.hovered_tab != hovered {
            self.renderer.hovered_tab = hovered;
            self.request_redraw();
        }
    }

    /// The coordinate of `pos` that runs along the tabs: x on the top bar, y
    /// in the sidebar.
    fn along_tab_bar(&self, (mx, my): (f64, f64)) -> f64 {
        match self.tab_position() {
            tabs::TabPosition::Top => mx,
            tabs::TabPosition::Left => my,
        }
    }

    /// The pointer left the window: nothing is under it any more.
    pub(super) fn handle_cursor_left(&mut self) {
        // `mouse_pos` is kept: a drag that leaves the window still ends where
        // the button is released.
        if self.renderer.hovered_tab.take().is_some() {
            self.request_redraw();
        }
    }

    /// Whether the pointer is over the tab bar.
    fn pointer_over_tab_bar(&self) -> bool {
        let position = self.tab_position();
        let bar = match position {
            tabs::TabPosition::Top => self.tab_h(),
            tabs::TabPosition::Left => self.side_w(),
        };
        let content_bottom = self.surface_size.1.saturating_sub(self.status_h());
        self.state
            .mouse_pos
            .is_some_and(|(mx, my)| tabs::over_tab_bar(position, bar, content_bottom, mx, my))
    }

    /// Handles a button event on the tab bar. Returns `true` when the event
    /// was consumed, so it is neither forwarded to the application nor treated
    /// as a selection or a paste.
    fn handle_tab_bar_mouse(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        // A selection, separator drag or scrollbar press that started in a
        // pane ends normally, even if the button is released over the bar.
        if self.state.mouse_selecting
            || self.state.drag_separator.is_some()
            || self.state.scrollbar_press.is_some()
        {
            return false;
        }
        if !self.pointer_over_tab_bar() {
            return false;
        }
        let Some((mx, my)) = self.state.mouse_pos else {
            return false;
        };
        if state == ElementState::Released || self.state.tab_bar_mouse_blocked() {
            return true;
        }
        let button = match button {
            MouseButton::Left => TabBarButton::Left,
            MouseButton::Middle => TabBarButton::Middle,
            _ => TabBarButton::Other,
        };
        let clicks = if button == TabBarButton::Left {
            self.state.click_count(mx, my)
        } else {
            1
        };
        let along = self.along_tab_bar((mx, my));
        let hit = self.renderer.tab_bar_layout.hit(along as u32);
        let actions: Vec<Action> = match tabs::tab_bar_click(hit, button, clicks) {
            Some(TabBarCommand::Select(i)) => vec![Action::GoToTab(i)],
            Some(TabBarCommand::Rename(i)) => vec![Action::GoToTab(i), Action::RenameTab],
            // Select first: the close confirmation then refers to the tab on screen.
            Some(TabBarCommand::Close(i)) => vec![Action::GoToTab(i), Action::CloseTab],
            Some(TabBarCommand::New) => vec![Action::NewTab],
            Some(TabBarCommand::Prev) => vec![Action::PrevTab],
            Some(TabBarCommand::Next) => vec![Action::NextTab],
            None => vec![],
        };
        for action in actions {
            self.execute_action(action, event_loop);
        }
        self.request_redraw();
        true
    }

    pub(super) fn handle_mouse_input(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) {
        if self.handle_tab_bar_mouse(state, button, event_loop) {
            return;
        }
        if self.handle_scrollbar_mouse(state, button) {
            return;
        }
        if button == MouseButton::Left && self.handle_left_button(state) {
            return;
        }

        let btn_code = match button {
            MouseButton::Left => 0u8,
            MouseButton::Middle => 1u8,
            MouseButton::Right => 2u8,
            _ => 3u8,
        };
        // Shift on press bypasses mouse reporting for the whole press-release
        // pair, so selection and link clicks stay usable inside full-screen
        // applications that grab the mouse.
        if state == ElementState::Pressed && self.modifiers.state().shift_key() {
            self.state.mouse_bypass_reporting = true;
        }
        let bypass = self.state.mouse_bypass_reporting;
        if state == ElementState::Released {
            self.state.mouse_bypass_reporting = false;
        }
        let (mouse_mode, mouse_sgr) = self.active_mouse_mode();
        if forward_click_to_pty(mouse_mode, btn_code, bypass) {
            self.send_pty_mouse_click(btn_code, state, button, mouse_sgr);
            return;
        }

        if button == MouseButton::Left {
            self.handle_selection_click(state);
        } else if button == MouseButton::Middle && state == ElementState::Pressed {
            self.do_middle_click_paste();
        }
    }

    fn try_start_separator_drag(&mut self, mx: f64, my: f64) -> bool {
        if let Some(handle) = self.separator_at_pixel(mx as u32, my as u32) {
            self.state.drag_separator = Some(handle);
            true
        } else {
            false
        }
    }

    fn send_pty_mouse_click(
        &mut self,
        btn_code: u8,
        state: ElementState,
        button: MouseButton,
        mouse_sgr: bool,
    ) {
        if let Some((px, py)) = self.state.mouse_pos {
            let active = self.tab().active;
            if let Some((col, row)) = self.pixel_to_cell(active, px, py) {
                let release = state == ElementState::Released;
                self.send_mouse_event(btn_code, col, row, release, mouse_sgr);
            }
        }
        if button == MouseButton::Left {
            self.state.mouse_selecting = state == ElementState::Pressed;
        }
    }

    fn handle_selection_click(&mut self, state: ElementState) {
        match state {
            ElementState::Pressed => {
                if let Some((mx, my)) = self.state.mouse_pos {
                    match self.state.click_count(mx, my) {
                        3 => self.select_line_at(mx, my),
                        2 => self.select_word_at(mx, my),
                        _ => self.start_mouse_selection(mx, my),
                    }
                }
            }
            ElementState::Released => {
                if self.state.mouse_selecting {
                    self.state.mouse_selecting = false;
                    self.finish_mouse_selection();
                }
            }
        }
    }

    fn do_middle_click_paste(&mut self) {
        let text = self
            .state
            .clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .or_else(|| Clipboard::new().ok()?.get_text().ok());
        if let Some(text) = text {
            // Middle-click paste always wraps in bracketed-paste markers.
            self.paste_text(text, true);
        }
    }

    pub(super) fn handle_mouse_wheel(
        &mut self,
        delta: MouseScrollDelta,
        event_loop: &ActiveEventLoop,
    ) {
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => crate::input::mouse::wheel_notch_lines(y),
            MouseScrollDelta::PixelDelta(pos) => {
                let tab = self.tab();
                let cell_height = tab
                    .panes
                    .get(&tab.active)
                    .map_or(0, |e| e.metrics.cell_height);
                self.scroll_accum.push_pixels(pos.y as f32, cell_height)
            }
        };
        if lines == 0 {
            return; // still inside the current line: nothing to scroll yet
        }
        if self.pointer_over_tab_bar() {
            // Over the tab bar the wheel walks through the tabs.
            let now = Instant::now();
            if !self.state.tab_bar_mouse_blocked()
                && tabs::tab_wheel_ready(self.state.tab_wheel_last, now)
            {
                self.state.tab_wheel_last = Some(now);
                let action = if lines > 0 {
                    Action::PrevTab
                } else {
                    Action::NextTab
                };
                self.execute_action(action, event_loop);
                self.request_redraw();
            }
            return;
        }
        let wheel = self.active_wheel_state();
        let ctx = WheelContext {
            mouse_mode: wheel.mouse_mode,
            alt_screen: wheel.alt_screen,
            alternate_scroll: wheel.alternate_scroll,
            // Shift, as for clicks, keeps the wheel for mmterm's own view.
            bypass: self.state.mouse_bypass_reporting || self.modifiers.state().shift_key(),
            keys_to_program: *self.state.mode() == InputMode::Insert,
        };
        match wheel_target(ctx) {
            WheelTarget::Report => self.send_pty_scroll(lines as f32, wheel.mouse_sgr),
            WheelTarget::CursorKeys => {
                let keys = encode_alt_scroll(lines, wheel.rows, wheel.application_cursor_keys);
                self.send_alt_scroll_keys(&keys);
            }
            WheelTarget::Viewport => self.viewport_scroll(lines as f32),
        }
    }

    /// Writes alternate-scroll cursor keys to the active pane's program.
    fn send_alt_scroll_keys(&mut self, keys: &[u8]) {
        if keys.is_empty() {
            return;
        }
        let active = self.tab().active;
        if let Some(entry) = self.tab_mut().panes.get_mut(&active) {
            let _ = entry.pty.write_input(keys);
        }
    }

    fn send_pty_scroll(&mut self, lines: f32, mouse_sgr: bool) {
        let steps = lines.abs().ceil() as usize;
        let btn = if lines > 0.0 { 64u8 } else { 65u8 };
        if let Some((px, py)) = self.state.mouse_pos {
            let active = self.tab().active;
            if let Some((col, row)) = self.pixel_to_cell(active, px, py) {
                for _ in 0..steps.max(1) {
                    self.send_mouse_event(btn, col, row, false, mouse_sgr);
                }
            }
        }
    }

    fn viewport_scroll(&mut self, lines: f32) {
        self.state.viewport_scroll(lines);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

#[cfg(test)]
#[path = "app_event_test.rs"]
mod tests;
