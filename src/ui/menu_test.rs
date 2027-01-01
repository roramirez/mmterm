use super::*;

fn insert() -> InputMode {
    InputMode::Insert
}

fn visual() -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: false,
        linewise: false,
    }
}

/// Every command item in bar order, with the tag the AppKit side gives it.
fn commands() -> Vec<(usize, &'static str, &'static str, bool)> {
    let mut out = Vec::new();
    for menu in menu_bar() {
        for item in menu.items {
            if let Item::Command {
                title, key, shift, ..
            } = item
            {
                out.push((out.len(), title, key, shift));
            }
        }
    }
    out
}

fn tag_of(title: &str) -> usize {
    commands()
        .into_iter()
        .find(|(_, t, _, _)| *t == title)
        .map(|(tag, ..)| tag)
        .unwrap_or_else(|| panic!("no menu command titled {title:?}"))
}

// ── structure ─────────────────────────────────────────────────────────────────

#[test]
fn bar_starts_with_the_app_menu_and_has_one_window_menu() {
    let bar = menu_bar();
    assert_eq!(bar[0].role, Role::App);
    assert_eq!(bar.iter().filter(|m| m.role == Role::App).count(), 1);
    assert_eq!(bar.iter().filter(|m| m.role == Role::Window).count(), 1);
    let titles: Vec<_> = bar.iter().map(|m| m.title).collect();
    assert_eq!(titles, ["mmterm", "Shell", "Edit", "View", "Window"]);
}

#[test]
fn no_menu_is_empty_or_starts_or_ends_with_a_separator() {
    for menu in menu_bar() {
        assert!(!menu.items.is_empty(), "{} is empty", menu.title);
        assert!(
            !matches!(menu.items.first(), Some(Item::Separator)),
            "{} starts with a separator",
            menu.title
        );
        assert!(
            !matches!(menu.items.last(), Some(Item::Separator)),
            "{} ends with a separator",
            menu.title
        );
        for pair in menu.items.windows(2) {
            assert!(
                !matches!(pair, [Item::Separator, Item::Separator]),
                "{} has two separators in a row",
                menu.title
            );
        }
    }
}

/// AppKit must run its own items (Hide, Minimize) on their shortcut, so a
/// menu that contains one cannot hand its key presses to the keyboard handler.
#[test]
fn menus_with_native_shortcuts_let_appkit_handle_keys() {
    for menu in menu_bar() {
        let has_native_key = menu
            .items
            .iter()
            .any(|i| matches!(i, Item::Native { key, .. } if !key.is_empty()));
        if has_native_key {
            assert!(!menu.keys_are_labels, "{}", menu.title);
        }
    }
}

/// Two items showing the same shortcut would make one of them a lie.
#[test]
fn shortcuts_are_unique_across_the_bar() {
    let mut seen = std::collections::HashSet::new();
    for menu in menu_bar() {
        for item in menu.items {
            let chord = match item {
                Item::Command { key, shift, .. } if !key.is_empty() => (key, shift, false),
                Item::Native { key, option, .. } if !key.is_empty() => (key, false, option),
                _ => continue,
            };
            assert!(seen.insert(chord), "duplicate shortcut {chord:?}");
        }
    }
}

// ── shortcuts shown match what the keyboard does ──────────────────────────────

/// A shortcut shown in the menu must do the same thing when typed. Each
/// labelled command is pushed through the real key dispatcher with Cmd held.
#[test]
fn shown_shortcuts_trigger_the_same_action_from_the_keyboard() {
    use crate::input::keybindings::handle_key_with_cmd;
    use winit::keyboard::{Key, NamedKey};

    // Copy is checked separately: its shortcut depends on the selection.
    for (tag, title, key, shift) in commands() {
        if key.is_empty() || title == "Copy" {
            continue;
        }
        let logical = match key {
            "\r" => Key::Named(NamedKey::Enter),
            PAGE_UP => Key::Named(NamedKey::PageUp),
            PAGE_DOWN => Key::Named(NamedKey::PageDown),
            other => Key::Character(other.into()),
        };
        let typed = handle_key_with_cmd(
            &logical,
            false,
            shift,
            false,
            true,
            &insert(),
            80,
            24,
            false,
        );
        let from_menu = action_for_tag(tag).expect("tag resolves");
        assert_eq!(
            std::mem::discriminant(&typed),
            std::mem::discriminant(&from_menu),
            "{title}: Cmd+{key:?} (shift={shift}) does something else when typed"
        );
    }
}

#[test]
fn copy_shortcut_copies_when_there_is_a_selection() {
    use crate::input::keybindings::handle_key_with_cmd;
    use winit::keyboard::Key;
    let selecting = InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 2,
        cur_row: 0,
        anchored: true,
        linewise: false,
    };
    let typed = handle_key_with_cmd(
        &Key::Character("c".into()),
        false,
        false,
        false,
        true,
        &selecting,
        80,
        24,
        false,
    );
    assert!(matches!(typed, Action::Copy));
    assert!(matches!(action_for_tag(tag_of("Copy")), Some(Action::Copy)));
}

// ── tags ──────────────────────────────────────────────────────────────────────

#[test]
fn tags_resolve_to_the_matching_command() {
    assert!(matches!(
        action_for_tag(tag_of("Settings…")),
        Some(Action::OpenConfig)
    ));
    assert!(matches!(
        action_for_tag(tag_of("Quit mmterm")),
        Some(Action::Quit)
    ));
    assert!(matches!(
        action_for_tag(tag_of("New Tab")),
        Some(Action::NewTab)
    ));
    assert!(matches!(
        action_for_tag(tag_of("Paste")),
        Some(Action::Paste)
    ));
    assert!(matches!(
        action_for_tag(tag_of("Command Palette…")),
        Some(Action::OpenCommandPalette)
    ));
}

#[test]
fn close_several_tabs_items_sit_next_to_close_tab_in_the_shell_menu() {
    let bar = menu_bar();
    let shell = bar.iter().find(|m| m.title == "Shell").expect("Shell menu");
    let titles: Vec<&str> = shell
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Command { title, .. } => Some(*title),
            _ => None,
        })
        .collect();
    let close_tab = titles
        .iter()
        .position(|t| *t == "Close Tab")
        .expect("Close Tab");
    assert_eq!(
        titles[close_tab + 1..],
        ["Close Other Tabs", "Close Tabs to the Right"]
    );
    assert!(matches!(
        action_for_tag(tag_of("Close Other Tabs")),
        Some(Action::CloseOtherTabs)
    ));
    assert!(matches!(
        action_for_tag(tag_of("Close Tabs to the Right")),
        Some(Action::CloseTabsRight)
    ));
    // Neither has a key binding, so neither may show one.
    for (_, title, key, _) in commands() {
        if title == "Close Other Tabs" || title == "Close Tabs to the Right" {
            assert!(key.is_empty(), "{title} shows a shortcut");
        }
    }
}

#[test]
fn close_several_tabs_is_held_back_like_any_other_command() {
    for action in [Action::CloseOtherTabs, Action::CloseTabsRight] {
        assert!(command_allowed(&action, &insert(), false));
        assert!(command_allowed(&action, &visual(), false));
        assert!(!command_allowed(&action, &insert(), true));
        assert!(!command_allowed(&action, &InputMode::QuitSave, false));
    }
}

#[test]
fn every_command_has_a_tag_and_nothing_lies_past_the_last_one() {
    let count = commands().len();
    assert!(count > 0);
    for tag in 0..count {
        assert!(action_for_tag(tag).is_some(), "tag {tag}");
    }
    assert!(action_for_tag(count).is_none());
    assert!(action_for_tag(usize::MAX).is_none());
}

// ── command_allowed ───────────────────────────────────────────────────────────

#[test]
fn commands_run_in_the_terminal_modes() {
    for mode in [insert(), InputMode::Normal, visual()] {
        assert!(command_allowed(&Action::NewTab, &mode, false), "{mode:?}");
    }
}

#[test]
fn commands_are_held_back_while_a_dialog_is_open() {
    assert!(!command_allowed(&Action::NewTab, &insert(), true));
    assert!(!command_allowed(&Action::OpenConfig, &insert(), true));
}

#[test]
fn commands_are_held_back_while_a_prompt_owns_the_keyboard() {
    let prompts = [
        InputMode::RenameTab { buf: String::new() },
        InputMode::Search {
            query: String::new(),
            history_pos: None,
        },
        InputMode::CommandPalette {
            query: String::new(),
            selected: 0,
        },
        InputMode::QuitSave,
        InputMode::Screenshot {
            cx: 0,
            cy: 0,
            half_w: 1,
            half_h: 1,
        },
    ];
    for mode in prompts {
        assert!(!command_allowed(&Action::NewTab, &mode, false), "{mode:?}");
        assert!(!command_allowed(&Action::Paste, &mode, false), "{mode:?}");
    }
}

/// Quit must never be unreachable from the menu, whatever is on screen.
#[test]
fn quit_is_always_allowed() {
    assert!(command_allowed(&Action::Quit, &insert(), true));
    assert!(command_allowed(&Action::Quit, &InputMode::QuitSave, false));
    assert!(command_allowed(
        &Action::Quit,
        &InputMode::RenameTab { buf: String::new() },
        true
    ));
}

// ── CommandQueue ──────────────────────────────────────────────────────────────

#[test]
fn queue_returns_commands_oldest_first_and_empties() {
    let queue = CommandQueue::new();
    queue.push(3);
    queue.push(1);
    queue.push(3);
    assert_eq!(queue.take(), [3, 1, 3]);
    assert!(queue.take().is_empty());
}

#[test]
fn empty_queue_takes_nothing() {
    assert!(CommandQueue::new().take().is_empty());
}
