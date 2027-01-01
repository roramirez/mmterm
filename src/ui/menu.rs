//! The macOS menu bar, described as data. The AppKit side
//! (`src/macos_menu.rs`) only turns this into `NSMenu` objects, so what the
//! menu contains and what each item does is testable on every platform.

// Only the AppKit side reads the item fields, so off macOS they are unused
// outside the tests.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::sync::Mutex;

use crate::input::InputMode;
use crate::input::keybindings::Action;

/// Page Up / Page Down as AppKit key-equivalent characters.
const PAGE_UP: &str = "\u{F72C}";
const PAGE_DOWN: &str = "\u{F72D}";

/// Items AppKit implements itself; they are sent down the responder chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Native {
    About,
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
}

pub(crate) enum Item {
    /// Runs an mmterm action. `key` is the Cmd shortcut shown next to the
    /// title ("" for none), with Shift added when `shift` is set.
    Command {
        title: &'static str,
        key: &'static str,
        shift: bool,
        action: fn() -> Action,
    },
    /// Handled by AppKit. `option` adds Option to the Cmd shortcut.
    Native {
        title: &'static str,
        key: &'static str,
        option: bool,
        native: Native,
    },
    /// The system Services submenu.
    Services,
    Separator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The application menu (first, titled with the app name by the system).
    App,
    /// The Window menu AppKit appends the window list to.
    Window,
    Plain,
}

pub(crate) struct Menu {
    pub title: &'static str,
    pub role: Role,
    /// When true the shortcuts shown in this menu are labels only: the key
    /// press is left to the keyboard handler, which knows about input modes,
    /// overlays and passthrough. When false AppKit runs the item on its
    /// shortcut (needed for its own items such as Hide and Minimize).
    pub keys_are_labels: bool,
    pub items: Vec<Item>,
}

fn command(title: &'static str, key: &'static str, shift: bool, action: fn() -> Action) -> Item {
    Item::Command {
        title,
        key,
        shift,
        action,
    }
}

fn native(title: &'static str, key: &'static str, option: bool, native: Native) -> Item {
    Item::Native {
        title,
        key,
        option,
        native,
    }
}

/// The whole menu bar, left to right.
pub(crate) fn menu_bar() -> Vec<Menu> {
    vec![
        Menu {
            title: "mmterm",
            role: Role::App,
            keys_are_labels: false,
            items: vec![
                native("About mmterm", "", false, Native::About),
                Item::Separator,
                command("Settings…", ",", false, || Action::OpenConfig),
                Item::Separator,
                Item::Services,
                Item::Separator,
                native("Hide mmterm", "h", false, Native::Hide),
                native("Hide Others", "h", true, Native::HideOthers),
                native("Show All", "", false, Native::ShowAll),
                Item::Separator,
                command("Quit mmterm", "q", false, || Action::Quit),
            ],
        },
        Menu {
            title: "Shell",
            role: Role::Plain,
            keys_are_labels: true,
            items: vec![
                command("New Tab", "t", false, || Action::NewTab),
                command("Rename Tab…", "r", true, || Action::RenameTab),
                command("Next Tab", PAGE_DOWN, false, || Action::NextTab),
                command("Previous Tab", PAGE_UP, false, || Action::PrevTab),
                Item::Separator,
                command("Split Horizontal", "", false, || Action::SplitH),
                command("Split Vertical", "", false, || Action::SplitV),
                command("Focus Next Pane", "", false, || Action::FocusNext),
                Item::Separator,
                command("Close Pane", "", false, || Action::ClosePane),
                command("Close Tab", "w", true, || Action::CloseTab),
                command("Close Other Tabs", "", false, || Action::CloseOtherTabs),
                command("Close Tabs to the Right", "", false, || {
                    Action::CloseTabsRight
                }),
            ],
        },
        Menu {
            title: "Edit",
            role: Role::Plain,
            keys_are_labels: true,
            items: vec![
                command("Copy", "c", false, || Action::Copy),
                command("Paste", "v", false, || Action::Paste),
                Item::Separator,
                command("Find…", "", false, || Action::SearchOpen),
                command("Clear Scrollback", "k", true, || Action::ClearScrollback),
            ],
        },
        Menu {
            title: "View",
            role: Role::Plain,
            keys_are_labels: true,
            items: vec![
                command("Increase Font Size", "+", false, || {
                    Action::IncreaseFontSize
                }),
                command("Decrease Font Size", "-", false, || {
                    Action::DecreaseFontSize
                }),
                command("Reset Font Size", "0", false, || Action::ResetFontSize),
                Item::Separator,
                command("Zoom Pane", "", false, || Action::ZoomPane),
                command("Toggle Full Screen", "\r", false, || {
                    Action::ToggleFullscreen
                }),
                Item::Separator,
                command("Command Palette…", "p", true, || {
                    Action::OpenCommandPalette
                }),
            ],
        },
        Menu {
            title: "Window",
            role: Role::Window,
            keys_are_labels: false,
            items: vec![
                native("Minimize", "m", false, Native::Minimize),
                native("Zoom", "", false, Native::Zoom),
            ],
        },
    ]
}

/// The action of the `tag`-th command item, counting commands across the
/// whole bar in order. The AppKit side stores that index as the item's tag.
pub(crate) fn action_for_tag(tag: usize) -> Option<Action> {
    menu_bar()
        .into_iter()
        .flat_map(|menu| menu.items)
        .filter_map(|item| match item {
            Item::Command { action, .. } => Some(action),
            _ => None,
        })
        .nth(tag)
        .map(|action| action())
}

/// Whether a menu command may run in the current state. While a dialog or a
/// text prompt owns the keyboard (quit confirmation, config panel, rename,
/// search, command palette, screenshot) the terminal behind it must not
/// change, exactly as its shortcut would be ignored. Quit is always allowed.
pub(crate) fn command_allowed(action: &Action, mode: &InputMode, dialog_open: bool) -> bool {
    if matches!(action, Action::Quit) {
        return true;
    }
    !dialog_open
        && matches!(
            mode,
            InputMode::Insert | InputMode::Normal | InputMode::Visual { .. }
        )
}

/// Commands chosen from the menu, waiting for the event loop. The menu
/// callback runs inside AppKit's menu tracking, where the app state is not
/// reachable; it only records the tag and wakes the loop.
pub(crate) struct CommandQueue(Mutex<Vec<usize>>);

impl CommandQueue {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    pub(crate) fn push(&self, tag: usize) {
        if let Ok(mut pending) = self.0.lock() {
            pending.push(tag);
        }
    }

    /// Remove and return everything queued, oldest first.
    pub(crate) fn take(&self) -> Vec<usize> {
        self.0
            .lock()
            .map(|mut pending| std::mem::take(&mut *pending))
            .unwrap_or_default()
    }
}

pub(crate) static PENDING: CommandQueue = CommandQueue::new();

#[cfg(test)]
#[path = "menu_test.rs"]
mod tests;
