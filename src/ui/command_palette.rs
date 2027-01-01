use crate::input::keybindings::Action;

type Entry = (&'static str, &'static str, &'static str, fn() -> Action);

/// (human label, internal code, keyboard shortcut, action factory).
/// The shortcut is "" for a command that has no key binding.
static ENTRIES: &[Entry] = &[
    ("Split Horizontal", "SplitH", "Ctrl+W v", || Action::SplitH),
    ("Split Vertical", "SplitV", "Ctrl+W s", || Action::SplitV),
    ("Auto Split", "AutoSplit", "Ctrl+W a", || Action::AutoSplit),
    ("Close Pane", "ClosePane", "Ctrl+W q", || Action::ClosePane),
    ("Zoom Pane", "ZoomPane", "Ctrl+W z", || Action::ZoomPane),
    ("Focus Left", "FocusLeft", "Ctrl+W h", || Action::FocusLeft),
    ("Focus Right", "FocusRight", "Ctrl+W l", || {
        Action::FocusRight
    }),
    ("Focus Up", "FocusUp", "Ctrl+W k", || Action::FocusUp),
    ("Focus Down", "FocusDown", "Ctrl+W j", || Action::FocusDown),
    ("Focus Next Pane", "FocusNext", "Ctrl+W w", || {
        Action::FocusNext
    }),
    (
        "Resize Pane Right",
        "ResizePaneRight",
        "Ctrl+Shift+→",
        || Action::ResizePaneRight,
    ),
    (
        "Resize Pane Left",
        "ResizePaneLeft",
        "Ctrl+Shift+←",
        || Action::ResizePaneLeft,
    ),
    (
        "Resize Pane Down",
        "ResizePaneDown",
        "Ctrl+Shift+↓",
        || Action::ResizePaneDown,
    ),
    ("Resize Pane Up", "ResizePaneUp", "Ctrl+Shift+↑", || {
        Action::ResizePaneUp
    }),
    ("New Tab", "NewTab", "Ctrl+T", || Action::NewTab),
    ("Next Tab", "NextTab", "Ctrl+PgDn", || Action::NextTab),
    ("Previous Tab", "PrevTab", "Ctrl+PgUp", || Action::PrevTab),
    ("Last Used Tab", "LastTab", "Ctrl+Tab", || Action::LastTab),
    ("Close Tab", "CloseTab", "Ctrl+Shift+W", || Action::CloseTab),
    ("Close Other Tabs", "CloseOtherTabs", "", || {
        Action::CloseOtherTabs
    }),
    ("Close Tabs to the Right", "CloseTabsRight", "", || {
        Action::CloseTabsRight
    }),
    ("Rename Tab", "RenameTab", "Ctrl+Shift+R", || {
        Action::RenameTab
    }),
    ("Move Tab Left", "MoveTabLeft", "Ctrl+Shift+PgUp", || {
        Action::MoveTabLeft
    }),
    ("Move Tab Right", "MoveTabRight", "Ctrl+Shift+PgDn", || {
        Action::MoveTabRight
    }),
    ("Increase Font Size", "IncreaseFontSize", "Ctrl++", || {
        Action::IncreaseFontSize
    }),
    ("Decrease Font Size", "DecreaseFontSize", "Ctrl+-", || {
        Action::DecreaseFontSize
    }),
    ("Reset Font Size", "ResetFontSize", "Ctrl+0", || {
        Action::ResetFontSize
    }),
    ("Search", "SearchOpen", "/  (Normal mode)", || {
        Action::SearchOpen
    }),
    ("Scroll to Top", "ScrollToTop", "Ctrl+Shift+Home", || {
        Action::ScrollToTop
    }),
    (
        "Scroll to Bottom",
        "ScrollToBottom",
        "Ctrl+Shift+End",
        || Action::ScrollToBottom,
    ),
    (
        "Clear Scrollback",
        "ClearScrollback",
        "Ctrl+Shift+K",
        || Action::ClearScrollback,
    ),
    ("Toggle Log", "ToggleLog", "Ctrl+Shift+L", || {
        Action::ToggleLog
    }),
    (
        "Toggle Fullscreen",
        "ToggleFullscreen",
        "Ctrl+Enter",
        || Action::ToggleFullscreen,
    ),
    ("Open Config", "OpenConfig", "Ctrl+,", || Action::OpenConfig),
    ("Quit", "Quit", "Ctrl+Q", || Action::Quit),
];

/// Returns indices into ENTRIES where the query matches label or code (case-insensitive substring).
/// Empty query returns all entries.
pub fn filter(query: &str) -> Vec<usize> {
    let q = query.to_lowercase();
    ENTRIES
        .iter()
        .enumerate()
        .filter(|(_, (label, code, _, _))| {
            q.is_empty() || label.to_lowercase().contains(&q) || code.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect()
}

pub fn entry_label(idx: usize) -> &'static str {
    ENTRIES[idx].0
}

#[cfg(test)]
fn entry_code(idx: usize) -> &'static str {
    ENTRIES[idx].1
}

pub fn entry_shortcut(idx: usize) -> &'static str {
    ENTRIES[idx].2
}

pub fn entry_action(idx: usize) -> Action {
    (ENTRIES[idx].3)()
}

pub fn total() -> usize {
    ENTRIES.len()
}

/// One row of the command palette: a static command or an open tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteItem {
    /// Index into the static command list.
    Command(usize),
    /// Index of an open tab; choosing it switches to that tab.
    Tab(usize),
}

/// The palette row text for the tab at `index`. `bar_label` is the label the
/// tab bar shows for it (`" 2: vim "` or `" 2 "`), so both always agree.
pub fn tab_item_label(bar_label: &str) -> String {
    format!("Tab {}", bar_label.trim())
}

/// The shortcut shown next to a tab row: the jump-by-position key for the
/// first nine tabs, nothing for the rest.
pub fn tab_item_shortcut(index: usize) -> String {
    if index >= 9 {
        return String::new();
    }
    let modifier = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Alt"
    };
    format!("{modifier}+{}", index + 1)
}

/// The rows the palette lists for `query`: the matching commands first, then
/// the open tabs whose row text matches (case-insensitive substring), so
/// typing a tab's name or `tab 3` jumps to it. `tab_labels` holds the tab-bar
/// label of every open tab, in order.
pub fn items(query: &str, tab_labels: &[String]) -> Vec<PaletteItem> {
    let q = query.to_lowercase();
    let commands = filter(query).into_iter().map(PaletteItem::Command);
    let tabs = tab_labels
        .iter()
        .enumerate()
        .filter(|(_, label)| q.is_empty() || tab_item_label(label).to_lowercase().contains(&q))
        .map(|(i, _)| PaletteItem::Tab(i));
    commands.chain(tabs).collect()
}

/// The `(label, shortcut)` text of a palette row.
pub fn item_text(item: PaletteItem, tab_labels: &[String]) -> (String, String) {
    match item {
        PaletteItem::Command(i) => (entry_label(i).to_string(), entry_shortcut(i).to_string()),
        PaletteItem::Tab(i) => (
            tab_labels
                .get(i)
                .map_or_else(String::new, |l| tab_item_label(l)),
            tab_item_shortcut(i),
        ),
    }
}

/// The action a palette row runs.
pub fn item_action(item: PaletteItem) -> Action {
    match item {
        PaletteItem::Command(i) => entry_action(i),
        PaletteItem::Tab(i) => Action::GoToTab(i),
    }
}

/// How many rows the palette holds with an empty query.
pub fn total_items(tab_count: usize) -> usize {
    total() + tab_count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_returns_all() {
        assert_eq!(filter("").len(), total());
    }

    #[test]
    fn filter_matches_human_label() {
        let res = filter("split");
        assert!(res.len() >= 3);
        for i in &res {
            let label = entry_label(*i).to_lowercase();
            let code = entry_code(*i).to_lowercase();
            assert!(label.contains("split") || code.contains("split"));
        }
    }

    #[test]
    fn filter_matches_internal_code() {
        let res = filter("splitv");
        assert!(!res.is_empty());
        assert!(res.iter().any(|&i| entry_code(i) == "SplitV"));
    }

    #[test]
    fn filter_no_match_returns_empty() {
        assert!(filter("xyznotexist").is_empty());
    }

    #[test]
    fn entry_action_returns_correct_variant() {
        let idx = filter("New Tab")[0];
        assert!(matches!(entry_action(idx), Action::NewTab));
    }

    #[test]
    fn filter_tab_matches_tab_actions() {
        let codes: Vec<&str> = filter("tab").iter().map(|&i| entry_code(i)).collect();
        assert!(codes.contains(&"NewTab"));
        assert!(codes.contains(&"NextTab"));
        assert!(codes.contains(&"CloseTab"));
    }

    /// Commands reachable only from the palette and the menu bar. Every other
    /// entry must show its key binding.
    const NO_KEY_BINDING: &[&str] = &["CloseOtherTabs", "CloseTabsRight"];

    #[test]
    fn all_entries_with_a_key_binding_show_it() {
        for i in 0..total() {
            let has_shortcut = !entry_shortcut(i).is_empty();
            let keyless = NO_KEY_BINDING.contains(&entry_code(i));
            assert_eq!(
                has_shortcut,
                !keyless,
                "entry {} shortcut {:?}",
                entry_code(i),
                entry_shortcut(i)
            );
        }
    }

    #[test]
    fn close_several_tabs_commands_are_listed() {
        let others = filter("Close Other Tabs");
        assert_eq!(others.len(), 1);
        assert!(matches!(entry_action(others[0]), Action::CloseOtherTabs));
        let right = filter("Close Tabs to the Right");
        assert_eq!(right.len(), 1);
        assert!(matches!(entry_action(right[0]), Action::CloseTabsRight));
        // Both turn up when looking for tab commands.
        let codes: Vec<&str> = filter("close").iter().map(|&i| entry_code(i)).collect();
        assert!(codes.contains(&"CloseOtherTabs"));
        assert!(codes.contains(&"CloseTabsRight"));
    }

    #[test]
    fn labels_and_codes_are_non_empty() {
        for i in 0..total() {
            assert!(!entry_label(i).is_empty());
            assert!(!entry_code(i).is_empty());
        }
    }

    #[test]
    fn all_entry_actions_can_be_constructed() {
        for i in 0..total() {
            let _ = entry_action(i);
        }
    }

    fn labels(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn empty_query_lists_every_command_then_every_tab() {
        let tabs = labels(&[" 1: vim ", " 2 "]);
        let all = items("", &tabs);
        assert_eq!(all.len(), total_items(tabs.len()));
        assert_eq!(all[0], PaletteItem::Command(0));
        assert_eq!(all[total()], PaletteItem::Tab(0));
        assert_eq!(all[total() + 1], PaletteItem::Tab(1));
    }

    #[test]
    fn a_tab_name_finds_only_that_tab() {
        let tabs = labels(&[" 1: vim ", " 2: logs ", " 3 "]);
        assert_eq!(items("LOGS", &tabs), vec![PaletteItem::Tab(1)]);
    }

    #[test]
    fn tab_and_position_finds_the_tab_without_a_name() {
        let tabs = labels(&[" 1: vim ", " 2: logs ", " 3 "]);
        assert_eq!(items("tab 3", &tabs), vec![PaletteItem::Tab(2)]);
    }

    #[test]
    fn commands_stay_ahead_of_tabs_for_a_shared_query() {
        let tabs = labels(&[" 1: vim "]);
        let found = items("tab", &tabs);
        assert!(matches!(found[0], PaletteItem::Command(_)));
        assert_eq!(found.last(), Some(&PaletteItem::Tab(0)));
    }

    #[test]
    fn a_query_matching_nothing_lists_nothing() {
        assert!(items("xyznotexist", &labels(&[" 1: vim "])).is_empty());
    }

    #[test]
    fn tab_row_text_matches_the_tab_bar() {
        let tabs = labels(&[" 1: vim ", " 2 "]);
        let (label, _) = item_text(PaletteItem::Tab(0), &tabs);
        assert_eq!(label, "Tab 1: vim");
        assert_eq!(item_text(PaletteItem::Tab(1), &tabs).0, "Tab 2");
    }

    #[test]
    fn a_tab_row_for_a_closed_tab_has_no_text() {
        assert_eq!(item_text(PaletteItem::Tab(5), &labels(&[" 1 "])).0, "");
    }

    #[test]
    fn only_the_first_nine_tabs_show_a_shortcut() {
        assert!(tab_item_shortcut(0).ends_with("+1"));
        assert!(tab_item_shortcut(8).ends_with("+9"));
        assert!(tab_item_shortcut(9).is_empty());
    }

    #[test]
    fn a_tab_row_switches_to_its_tab_and_a_command_row_runs_the_command() {
        assert!(matches!(
            item_action(PaletteItem::Tab(3)),
            Action::GoToTab(3)
        ));
        let new_tab = filter("New Tab")[0];
        assert!(matches!(
            item_action(PaletteItem::Command(new_tab)),
            Action::NewTab
        ));
    }
}
