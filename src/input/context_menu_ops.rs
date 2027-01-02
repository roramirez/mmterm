//! Wiring of the context menu (`ui::context_menu`): opening it on a right
//! click, and routing keys and the mouse to it while it is open.

use winit::event::{ElementState, MouseButton};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::Key;
use winit::window::CursorIcon;

use crate::App;
use crate::app_state::AppState;
use crate::input::InputMode;
use crate::ui::context_menu::{
    self, ContextMenu, MenuCommand, MenuHit, MenuKey, MenuMetrics, MenuTarget,
};

impl AppState {
    /// A key press while the menu is open. Every key is consumed: Esc closes
    /// the menu, the arrows and `j` / `k` move the highlight, Enter closes it
    /// and returns the highlighted row's command. The input mode of the tab
    /// is never touched here.
    pub(crate) fn context_menu_key(&mut self, key: &Key, chord: bool) -> Option<MenuCommand> {
        let menu = self.context_menu.as_mut()?;
        match context_menu::menu_key(key, chord) {
            MenuKey::Close => self.context_menu = None,
            MenuKey::Up => menu.move_selection(false),
            MenuKey::Down => menu.move_selection(true),
            MenuKey::Activate => {
                if let Some(command) = menu.selected.and_then(|i| menu.command_at(i)) {
                    self.context_menu = None;
                    return Some(command);
                }
            }
            MenuKey::Ignore => {}
        }
        None
    }

    /// A button press at `(px, py)` while the menu is open. On an enabled row
    /// the menu closes and the row's command is returned; outside the menu it
    /// closes and the press goes nowhere else; on a disabled row or the
    /// border it stays open.
    pub(crate) fn context_menu_press(&mut self, px: f64, py: f64) -> Option<MenuCommand> {
        let menu = self.context_menu.as_ref()?;
        match menu.hit(px, py) {
            MenuHit::Entry(i) => {
                let command = menu.command_at(i)?;
                self.context_menu = None;
                Some(command)
            }
            MenuHit::Inside => None,
            MenuHit::Outside => {
                self.context_menu = None;
                None
            }
        }
    }

    /// Whether the active tab shows a highlighted selection.
    pub(crate) fn has_selection(&self) -> bool {
        matches!(self.mode(), InputMode::Visual { anchored: true, .. })
    }
}

impl App {
    /// Opens the menu for `target` with the pointer at `pos`.
    pub(crate) fn open_context_menu(&mut self, target: MenuTarget, pos: (f64, f64)) {
        let (cell_w, row_h) = self.renderer.context_menu_metrics();
        let anchor = (pos.0.max(0.0) as u32, pos.1.max(0.0) as u32);
        self.state.context_menu = Some(ContextMenu::open(
            target,
            anchor,
            MenuMetrics { cell_w, row_h },
            self.surface_size,
        ));
        if let Some(w) = &self.window {
            w.set_cursor(CursorIcon::Default);
        }
        self.request_redraw();
    }

    fn run_menu_command(&mut self, command: MenuCommand, event_loop: &ActiveEventLoop) {
        match command {
            MenuCommand::Run(actions) => {
                for action in actions {
                    self.execute_action(action, event_loop);
                }
            }
            MenuCommand::OpenLink(url) => super::mouse_ops::open_url(&url),
            MenuCommand::CopyLink(url) => self.state.copy_text_to_clipboard(url),
        }
    }

    /// Routes a key press to the open menu. Returns `true` when the menu was
    /// open, so the key reaches nothing else.
    pub(crate) fn handle_context_menu_key(
        &mut self,
        event: &winit::event::KeyEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if self.state.context_menu.is_none() {
            return false;
        }
        let mods = self.modifiers.state();
        let chord = mods.control_key() || mods.alt_key() || mods.super_key();
        if let Some(command) = self.state.context_menu_key(&event.logical_key, chord) {
            self.run_menu_command(command, event_loop);
        }
        self.request_redraw();
        true
    }

    /// Tracks the pointer over the open menu. Returns `true` when the menu is
    /// open, so the movement is neither reported to the program nor extends a
    /// selection.
    pub(crate) fn handle_context_menu_hover(&mut self, px: f64, py: f64) -> bool {
        let Some(menu) = self.state.context_menu.as_mut() else {
            return false;
        };
        let changed = menu.hover(px, py);
        if let Some(w) = &self.window {
            w.set_cursor(CursorIcon::Default);
        }
        if changed {
            self.request_redraw();
        }
        true
    }

    /// Handles a button event for the context menu. Returns `true` when the
    /// event was consumed: every button event while the menu is open, and the
    /// right press that opens it over a pane.
    pub(crate) fn handle_context_menu_mouse(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if self.state.context_menu.is_some() {
            // Releases are swallowed too, including the one that ends the
            // press that opened the menu.
            if state == ElementState::Pressed {
                match self.state.mouse_pos {
                    Some((px, py)) => {
                        if let Some(command) = self.state.context_menu_press(px, py) {
                            self.run_menu_command(command, event_loop);
                        }
                    }
                    None => self.state.context_menu = None,
                }
                self.request_redraw();
            }
            return true;
        }
        if button != MouseButton::Right || state != ElementState::Pressed {
            return false;
        }
        // A drag in progress keeps the mouse.
        if self.state.mouse_selecting || self.state.drag_separator.is_some() {
            return false;
        }
        let Some((px, py)) = self.state.mouse_pos else {
            return false;
        };
        // Not over a pane: the tab bar handles its own right click, the
        // status bar has no menu.
        let Some(hovered) = self.pane_at_pixel(px, py) else {
            return false;
        };
        // A zoomed pane covers the others.
        let pane = if self.tab().zoomed {
            self.tab().active
        } else {
            hovered
        };
        let mouse_mode = self
            .tab()
            .panes
            .get(&pane)
            .and_then(|e| e.pane.grid_read().map(|g| g.mouse_mode))
            .unwrap_or(0);
        if !context_menu::opens_on_pane(
            self.state.tab_bar_mouse_blocked(),
            self.state.mode(),
            mouse_mode,
            self.modifiers.state().shift_key(),
        ) {
            return false;
        }
        self.focus_pane_for_menu(pane);
        let target = MenuTarget::Pane {
            has_selection: self.state.has_selection(),
            url: self.url_at_pixel(px, py),
        };
        self.open_context_menu(target, (px, py));
        true
    }

    /// The menu acts on the pane that was clicked: give it the focus. A
    /// selection belongs to the pane that had the focus, so it is dropped
    /// when the focus moves.
    fn focus_pane_for_menu(&mut self, pane: usize) {
        let before = self.focused_pane();
        if before.1 == pane {
            return;
        }
        if matches!(self.state.mode(), InputMode::Visual { .. }) {
            self.state.set_mode(InputMode::Insert);
        }
        self.tab_mut().active = pane;
        self.send_pane_focus_seq(before.0, before.1, false);
        self.send_pane_focus_seq(before.0, pane, true);
    }
}

#[cfg(test)]
#[path = "context_menu_ops_test.rs"]
mod tests;
