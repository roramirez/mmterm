use super::*;
use crate::InputMode;
use crate::config::Config;
use crate::remote::Response;
use crate::theme::default_theme;

fn state_with_tabs(n: usize) -> AppState {
    let mut state = AppState::new(Config::default(), default_theme());
    for _ in 0..n {
        state.add_empty_tab();
    }
    state
}

// ── tabs_info ────────────────────────────────────────────────────────────────

#[test]
fn tabs_are_listed_in_order_with_one_based_numbers() {
    let mut state = state_with_tabs(3);
    state.tabs[1].name = Some("build".into());
    state.active_tab = 1;
    let info = tabs_info(&state);
    assert_eq!(info.iter().map(|t| t.tab).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(
        info.iter().map(|t| t.name.as_deref()).collect::<Vec<_>>(),
        [None, Some("build"), None]
    );
    assert_eq!(
        info.iter().map(|t| t.active).collect::<Vec<_>>(),
        [false, true, false]
    );
}

#[test]
fn no_tabs_is_an_empty_list() {
    assert!(tabs_info(&state_with_tabs(0)).is_empty());
}

#[test]
fn open_counts_counts_tabs_and_panes() {
    assert_eq!(open_counts(&state_with_tabs(0)), (0, 0));
    assert_eq!(open_counts(&state_with_tabs(2)), (2, 0)); // test tabs hold no pane
}

// ── action_allowed ───────────────────────────────────────────────────────────

#[test]
fn actions_run_in_the_plain_modes() {
    let mut state = state_with_tabs(1);
    assert!(action_allowed(&state, &Action::NewTab));
    state.tab_mut().mode = InputMode::Normal;
    assert!(action_allowed(&state, &Action::SplitH));
    assert!(action_allowed(&state, &Action::GoToTab(0)));
}

#[test]
fn actions_wait_while_a_dialog_or_prompt_is_open() {
    let actions = [
        Action::NewTab,
        Action::SplitH,
        Action::SplitV,
        Action::GoToTab(0),
    ];
    let blockers: [fn(&mut AppState); 6] = [
        |s| s.quit_pending = true,
        |s| s.close_tab_pending = true,
        |s| s.pending_paste = Some("a\nb".into()),
        |s| s.open_config_panel(),
        |s| s.tab_mut().mode = InputMode::RenameTab { buf: String::new() },
        |s| s.tab_mut().mode = InputMode::QuitSave,
    ];
    for (i, block) in blockers.iter().enumerate() {
        let mut state = state_with_tabs(1);
        block(&mut state);
        for action in &actions {
            assert!(!action_allowed(&state, action), "blocker {i}: {action:?}");
        }
    }
}

// ── action_reply ─────────────────────────────────────────────────────────────

#[test]
fn new_tab_reports_the_tab_and_pane_it_opened() {
    assert_eq!(
        action_reply(&Action::NewTab, (1, 1), (2, 2), 2, 5),
        Response::ok().with_tab(2).with_pane(5)
    );
}

#[test]
fn new_tab_that_opened_nothing_is_an_error() {
    let reply = action_reply(&Action::NewTab, (1, 1), (1, 1), 1, 0);
    assert!(!reply.ok);
    assert!(reply.error.is_some());
    assert_eq!(reply.pane, None);
}

#[test]
fn split_reports_the_new_pane() {
    for action in [Action::SplitH, Action::SplitV] {
        assert_eq!(
            action_reply(&action, (1, 1), (1, 2), 1, 7),
            Response::ok().with_tab(1).with_pane(7)
        );
        assert!(!action_reply(&action, (1, 1), (1, 1), 1, 0).ok);
    }
}

#[test]
fn focus_tab_reports_the_tab_in_front() {
    assert_eq!(
        action_reply(&Action::GoToTab(2), (3, 3), (3, 3), 3, 9),
        Response::ok().with_tab(3)
    );
}
