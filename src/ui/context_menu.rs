//! The context menu opened with a right click: what it lists, where it goes
//! and what a key or a click on it does. Everything here is pure; drawing is
//! `Renderer::draw_context_menu` and the wiring is `input::context_menu_ops`.

use winit::keyboard::{Key, NamedKey};

use crate::input::InputMode;
use crate::input::keybindings::Action;

/// One command the menu can list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Copy,
    Paste,
    OpenLink,
    CopyLink,
    SplitRight,
    SplitDown,
    ClosePane,
    NewTab,
    RenameTab,
    CloseTab,
}

impl MenuItem {
    pub fn label(self) -> &'static str {
        match self {
            MenuItem::Copy => "Copy",
            MenuItem::Paste => "Paste",
            MenuItem::OpenLink => "Open link",
            MenuItem::CopyLink => "Copy link",
            MenuItem::SplitRight => "Split right",
            MenuItem::SplitDown => "Split down",
            MenuItem::ClosePane => "Close pane",
            MenuItem::NewTab => "New tab",
            MenuItem::RenameTab => "Rename tab",
            MenuItem::CloseTab => "Close tab",
        }
    }
}

/// A row of the menu. A disabled row is drawn dim and cannot be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuEntry {
    pub item: MenuItem,
    pub enabled: bool,
}

/// What was right-clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    /// A pane. `has_selection` is whether it holds a highlighted selection;
    /// `url` is the link under the pointer, if any.
    Pane {
        has_selection: bool,
        url: Option<String>,
    },
    /// The tab at this index, on the tab bar or the sidebar.
    Tab(usize),
}

/// The rows listed for `target`, top to bottom.
///
/// A pane lists Copy (disabled without a selection), Paste, the two link
/// rows only when the click was on a link, then the pane and tab commands.
/// A tab lists Rename and Close.
pub fn entries(target: &MenuTarget) -> Vec<MenuEntry> {
    let on = |item| MenuEntry {
        item,
        enabled: true,
    };
    match target {
        MenuTarget::Pane { has_selection, url } => {
            let mut rows = vec![
                MenuEntry {
                    item: MenuItem::Copy,
                    enabled: *has_selection,
                },
                on(MenuItem::Paste),
            ];
            if url.is_some() {
                rows.push(on(MenuItem::OpenLink));
                rows.push(on(MenuItem::CopyLink));
            }
            rows.extend([
                on(MenuItem::SplitRight),
                on(MenuItem::SplitDown),
                on(MenuItem::ClosePane),
                on(MenuItem::NewTab),
            ]);
            rows
        }
        MenuTarget::Tab(_) => vec![on(MenuItem::RenameTab), on(MenuItem::CloseTab)],
    }
}

/// What choosing a row does.
pub enum MenuCommand {
    /// Run these actions in order.
    Run(Vec<Action>),
    /// Open the link with the system handler.
    OpenLink(String),
    /// Put the link on the clipboard.
    CopyLink(String),
}

/// The command for `item` chosen on `target`. `None` when the row does not
/// belong to that target (a link row without a link, a tab row on a pane).
pub fn command(item: MenuItem, target: &MenuTarget) -> Option<MenuCommand> {
    let run = |action| Some(MenuCommand::Run(vec![action]));
    match (item, target) {
        (MenuItem::Copy, MenuTarget::Pane { .. }) => run(Action::Copy),
        (MenuItem::Paste, MenuTarget::Pane { .. }) => run(Action::Paste),
        (MenuItem::OpenLink, MenuTarget::Pane { url: Some(url), .. }) => {
            Some(MenuCommand::OpenLink(url.clone()))
        }
        (MenuItem::CopyLink, MenuTarget::Pane { url: Some(url), .. }) => {
            Some(MenuCommand::CopyLink(url.clone()))
        }
        (MenuItem::SplitRight, MenuTarget::Pane { .. }) => run(Action::SplitH),
        (MenuItem::SplitDown, MenuTarget::Pane { .. }) => run(Action::SplitV),
        (MenuItem::ClosePane, MenuTarget::Pane { .. }) => run(Action::ClosePane),
        (MenuItem::NewTab, MenuTarget::Pane { .. }) => run(Action::NewTab),
        // Select first: the rename prompt and the close confirmation then
        // refer to the tab on screen.
        (MenuItem::RenameTab, MenuTarget::Tab(i)) => Some(MenuCommand::Run(vec![
            Action::GoToTab(*i),
            Action::RenameTab,
        ])),
        (MenuItem::CloseTab, MenuTarget::Tab(i)) => Some(MenuCommand::Run(vec![
            Action::GoToTab(*i),
            Action::CloseTab,
        ])),
        _ => None,
    }
}

/// Whether a right click on a pane opens the menu.
///
/// - `blocked` (`AppState::tab_bar_mouse_blocked()`: a dialog, the config
///   panel or a prompt owns the input) → no;
/// - only in Insert, Normal and Visual mode;
/// - a program that asked for mouse reports (`mouse_mode >= 1000`) gets the
///   right button itself, unless Shift is held — the same bypass Shift gives
///   the other buttons.
pub fn opens_on_pane(blocked: bool, mode: &InputMode, mouse_mode: u16, shift: bool) -> bool {
    !blocked
        && matches!(
            mode,
            InputMode::Insert | InputMode::Normal | InputMode::Visual { .. }
        )
        && (mouse_mode < 1000 || shift)
}

/// Font measures the menu is laid out with, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuMetrics {
    /// Width of one character of the menu font.
    pub cell_w: u32,
    /// Height of one row.
    pub row_h: u32,
}

/// Characters of padding on each side of a label.
pub const LABEL_PAD_CHARS: u32 = 2;
/// Border thickness, in pixels.
pub const BORDER: u32 = 1;

/// Pixel size `(w, h)` of a menu listing `entries`.
pub fn menu_size(entries: &[MenuEntry], m: MenuMetrics) -> (u32, u32) {
    let widest = entries
        .iter()
        .map(|e| e.item.label().chars().count() as u32)
        .max()
        .unwrap_or(0);
    (
        (widest + 2 * LABEL_PAD_CHARS) * m.cell_w + 2 * BORDER,
        entries.len() as u32 * m.row_h + 2 * BORDER,
    )
}

/// Top-left corner of a menu of `size` opened at `anchor` in a window of
/// `window` pixels. The menu opens right of and below the pointer; on an
/// axis where that does not fit it opens on the other side of the pointer,
/// and it is always pushed back so it never leaves the window. A menu
/// larger than the window starts at its origin.
pub fn place(anchor: (u32, u32), size: (u32, u32), window: (u32, u32)) -> (u32, u32) {
    let axis = |at: u32, len: u32, limit: u32| {
        let start = if at.saturating_add(len) <= limit {
            at
        } else {
            at.saturating_sub(len)
        };
        start.min(limit.saturating_sub(len))
    };
    (
        axis(anchor.0, size.0, window.0),
        axis(anchor.1, size.1, window.1),
    )
}

/// What a pixel falls on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    /// The row at this index.
    Entry(usize),
    /// The menu, but no row (its border).
    Inside,
    /// Not the menu.
    Outside,
}

/// A key press while the menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Close,
    Up,
    Down,
    Activate,
    /// Swallowed: the menu stays as it is and nothing reaches the pane.
    Ignore,
}

/// Maps a key press to what the open menu does with it. `chord` is whether
/// Ctrl, Alt or Cmd is held: a chord on a letter is not `j` / `k`.
pub fn menu_key(key: &Key, chord: bool) -> MenuKey {
    match key {
        Key::Named(NamedKey::Escape) => MenuKey::Close,
        Key::Named(NamedKey::Enter) => MenuKey::Activate,
        Key::Named(NamedKey::ArrowUp) => MenuKey::Up,
        Key::Named(NamedKey::ArrowDown) => MenuKey::Down,
        Key::Character(s) if !chord && s == "k" => MenuKey::Up,
        Key::Character(s) if !chord && s == "j" => MenuKey::Down,
        _ => MenuKey::Ignore,
    }
}

/// An open context menu. Session-only state on `AppState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenu {
    pub target: MenuTarget,
    pub entries: Vec<MenuEntry>,
    /// The highlighted row; always an enabled one. `None` until the pointer
    /// or a key picks a row.
    pub selected: Option<usize>,
    /// `[x, y, w, h]` in physical pixels, inside the window.
    pub rect: [u32; 4],
    pub row_h: u32,
}

impl ContextMenu {
    /// A menu for `target`, opened with the pointer at `anchor`.
    pub fn open(
        target: MenuTarget,
        anchor: (u32, u32),
        metrics: MenuMetrics,
        window: (u32, u32),
    ) -> Self {
        let entries = entries(&target);
        let (w, h) = menu_size(&entries, metrics);
        let (x, y) = place(anchor, (w, h), window);
        Self {
            target,
            entries,
            selected: None,
            rect: [x, y, w, h],
            row_h: metrics.row_h,
        }
    }

    /// What the pixel `(px, py)` falls on.
    pub fn hit(&self, px: f64, py: f64) -> MenuHit {
        let [x, y, w, h] = self.rect;
        let (x, y, w, h) = (x as f64, y as f64, w as f64, h as f64);
        if px < x || py < y || px >= x + w || py >= y + h {
            return MenuHit::Outside;
        }
        let border = BORDER as f64;
        if px < x + border || px >= x + w - border || py < y + border || self.row_h == 0 {
            return MenuHit::Inside;
        }
        let row = ((py - y - border) / self.row_h as f64) as usize;
        if row < self.entries.len() {
            MenuHit::Entry(row)
        } else {
            MenuHit::Inside
        }
    }

    fn enabled(&self, index: usize) -> bool {
        self.entries.get(index).is_some_and(|e| e.enabled)
    }

    /// The pointer moved to `(px, py)`: highlight the enabled row under it.
    /// Anywhere else the highlight stays, so Enter still runs the row last
    /// pointed at or reached with the keys. Returns whether it changed.
    pub fn hover(&mut self, px: f64, py: f64) -> bool {
        match self.hit(px, py) {
            MenuHit::Entry(i) if self.enabled(i) && self.selected != Some(i) => {
                self.selected = Some(i);
                true
            }
            _ => false,
        }
    }

    /// Move the highlight to the next (`down`) or previous enabled row,
    /// skipping disabled ones and wrapping at the ends. With nothing
    /// highlighted, down starts at the first enabled row and up at the last.
    pub fn move_selection(&mut self, down: bool) {
        let n = self.entries.len();
        let mut at = self.selected;
        for _ in 0..n {
            let next = match (at, down) {
                (None, true) => 0,
                (None, false) => n - 1,
                (Some(i), true) => (i + 1) % n,
                (Some(i), false) => (i + n - 1) % n,
            };
            if self.enabled(next) {
                self.selected = Some(next);
                return;
            }
            at = Some(next);
        }
    }

    /// The command of the row at `index`; `None` for a disabled row.
    pub fn command_at(&self, index: usize) -> Option<MenuCommand> {
        let entry = self.entries.get(index).filter(|e| e.enabled)?;
        command(entry.item, &self.target)
    }

    /// `(label, enabled)` of every row, for the renderer.
    pub fn rows(&self) -> Vec<(&'static str, bool)> {
        self.entries
            .iter()
            .map(|e| (e.item.label(), e.enabled))
            .collect()
    }
}

#[cfg(test)]
#[path = "context_menu_test.rs"]
mod tests;
