use super::*;

fn ctx() -> ImeContext {
    ImeContext::default()
}

fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Preedit {
    Preedit {
        text: text.to_string(),
        cursor,
    }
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

fn search() -> InputMode {
    InputMode::Search {
        query: String::new(),
        history_pos: None,
    }
}

fn palette() -> InputMode {
    InputMode::CommandPalette {
        query: String::new(),
        selected: 0,
    }
}

fn rename() -> InputMode {
    InputMode::RenameTab { buf: String::new() }
}

fn shot_name() -> InputMode {
    InputMode::ScreenshotName {
        cx: 0,
        cy: 0,
        half_w: 1,
        half_h: 1,
        name: String::new(),
    }
}

fn shot() -> InputMode {
    InputMode::Screenshot {
        cx: 0,
        cy: 0,
        half_w: 1,
        half_h: 1,
    }
}

// ── commit_target ────────────────────────────────────────────────────────────

#[test]
fn commit_in_insert_mode_goes_to_the_pty() {
    assert_eq!(commit_target(&InputMode::Insert, &ctx()), CommitTarget::Pty);
}

#[test]
fn commit_in_command_modes_is_ignored() {
    for mode in [InputMode::Normal, visual(), InputMode::QuitSave, shot()] {
        assert_eq!(
            commit_target(&mode, &ctx()),
            CommitTarget::Ignore,
            "{mode:?}"
        );
    }
}

#[test]
fn commit_in_a_prompt_goes_to_that_prompt() {
    assert_eq!(commit_target(&rename(), &ctx()), CommitTarget::RenameTab);
    assert_eq!(commit_target(&search(), &ctx()), CommitTarget::Search);
    assert_eq!(
        commit_target(&palette(), &ctx()),
        CommitTarget::CommandPalette
    );
    assert_eq!(
        commit_target(&shot_name(), &ctx()),
        CommitTarget::ScreenshotName
    );
}

#[test]
fn commit_while_a_dialog_is_open_is_ignored_in_every_mode() {
    let c = ImeContext {
        dialog_open: true,
        ..ctx()
    };
    for mode in [
        InputMode::Insert,
        rename(),
        search(),
        palette(),
        shot_name(),
    ] {
        assert_eq!(commit_target(&mode, &c), CommitTarget::Ignore, "{mode:?}");
    }
}

#[test]
fn commit_after_ctrl_w_is_not_typed_into_the_shell() {
    let c = ImeContext {
        ctrl_w_pending: true,
        ..ctx()
    };
    assert_eq!(commit_target(&InputMode::Insert, &c), CommitTarget::Ignore);
    // A prompt is dispatched before the prefix, exactly like key presses.
    assert_eq!(commit_target(&search(), &c), CommitTarget::Search);
}

#[test]
fn commit_in_passthrough_goes_to_the_pty_whatever_else_is_set() {
    let c = ImeContext {
        passthrough: true,
        dialog_open: true,
        ctrl_w_pending: true,
    };
    for mode in [InputMode::Insert, InputMode::Normal, search()] {
        assert_eq!(commit_target(&mode, &c), CommitTarget::Pty, "{mode:?}");
    }
}

// ── ime_allowed ──────────────────────────────────────────────────────────────

#[test]
fn ime_is_never_allowed_when_the_option_is_off() {
    for mode in [InputMode::Insert, search(), rename(), palette()] {
        assert!(!ime_allowed(false, &mode, &ctx()), "{mode:?}");
    }
    let pass = ImeContext {
        passthrough: true,
        ..ctx()
    };
    assert!(!ime_allowed(false, &InputMode::Insert, &pass));
}

#[test]
fn ime_is_allowed_only_where_text_is_typed() {
    for mode in [
        InputMode::Insert,
        search(),
        rename(),
        palette(),
        shot_name(),
    ] {
        assert!(ime_allowed(true, &mode, &ctx()), "{mode:?}");
    }
    for mode in [InputMode::Normal, visual(), InputMode::QuitSave, shot()] {
        assert!(!ime_allowed(true, &mode, &ctx()), "{mode:?}");
    }
}

#[test]
fn ime_is_not_allowed_for_the_key_after_ctrl_w_or_a_dialog_answer() {
    let prefix = ImeContext {
        ctrl_w_pending: true,
        ..ctx()
    };
    assert!(!ime_allowed(true, &InputMode::Insert, &prefix));
    let dialog = ImeContext {
        dialog_open: true,
        ..ctx()
    };
    assert!(!ime_allowed(true, &InputMode::Insert, &dialog));
}

// ── preedit_after ────────────────────────────────────────────────────────────

#[test]
fn preedit_event_starts_and_replaces_the_composition() {
    let first = preedit_after(None, &Ime::Preedit("に".into(), Some((3, 3))));
    assert_eq!(first, Some(preedit("に", Some((3, 3)))));
    let second = preedit_after(first, &Ime::Preedit("にほ".into(), Some((6, 6))));
    assert_eq!(second, Some(preedit("にほ", Some((6, 6)))));
}

#[test]
fn empty_preedit_clears_the_composition() {
    let cur = Some(preedit("´", None));
    assert_eq!(preedit_after(cur, &Ime::Preedit(String::new(), None)), None);
}

#[test]
fn commit_and_disabled_clear_the_composition() {
    let cur = || Some(preedit("nihon", Some((0, 5))));
    assert_eq!(preedit_after(cur(), &Ime::Commit("日本".into())), None);
    assert_eq!(preedit_after(cur(), &Ime::Disabled), None);
}

#[test]
fn enabled_keeps_the_composition_as_it_was() {
    let cur = Some(preedit("a", None));
    assert_eq!(preedit_after(cur.clone(), &Ime::Enabled), cur);
    assert_eq!(preedit_after(None, &Ime::Enabled), None);
}

#[test]
fn dead_key_sequence_ends_with_no_composition() {
    // What winit sends on macOS for ´ then a: Preedit("´"), Preedit(""), Commit("á").
    let mut state = None;
    for ev in [
        Ime::Enabled,
        Ime::Preedit("´".into(), Some((2, 2))),
        Ime::Preedit(String::new(), None),
        Ime::Commit("á".into()),
    ] {
        state = preedit_after(state, &ev);
    }
    assert_eq!(state, None);
}

// ── composition_key ──────────────────────────────────────────────────────────

#[test]
fn keys_are_delivered_when_nothing_is_being_composed() {
    assert_eq!(composition_key(None, false), CompositionKey::Deliver);
    assert_eq!(composition_key(None, true), CompositionKey::Deliver);
}

#[test]
fn keys_are_swallowed_while_composing() {
    let p = preedit("か", None);
    assert_eq!(composition_key(Some(&p), false), CompositionKey::Swallow);
}

#[test]
fn escape_while_composing_is_swallowed_and_drops_the_composition() {
    let p = preedit("か", None);
    assert_eq!(
        composition_key(Some(&p), true),
        CompositionKey::SwallowAndClear
    );
}

// ── text helpers ─────────────────────────────────────────────────────────────

#[test]
fn prompt_text_drops_control_characters() {
    assert_eq!(prompt_text("日本\n語\x1b"), "日本語");
    assert_eq!(prompt_text("é"), "é");
}

#[test]
fn text_cols_counts_wide_characters_twice() {
    assert_eq!(text_cols("abc"), 3);
    assert_eq!(text_cols("日本"), 4);
    assert_eq!(text_cols(""), 0);
}

#[test]
fn cursor_cols_measures_the_text_before_the_cursor() {
    assert_eq!(cursor_cols(&preedit("日本", Some((3, 6)))), Some(2));
    assert_eq!(cursor_cols(&preedit("abc", Some((3, 3)))), Some(3));
    assert_eq!(cursor_cols(&preedit("abc", None)), None);
}

#[test]
fn cursor_cols_rejects_offsets_that_are_not_boundaries() {
    assert_eq!(cursor_cols(&preedit("日本", Some((1, 1)))), None);
    assert_eq!(cursor_cols(&preedit("ab", Some((9, 9)))), None);
}

// ── preedit_anchor ───────────────────────────────────────────────────────────

#[test]
fn anchor_is_the_terminal_cursor_when_typing_into_the_shell() {
    assert_eq!(preedit_anchor(true, (7, 3), 80, 24), (7, 3));
}

#[test]
fn anchor_is_clamped_to_the_grid() {
    // The cursor column can sit one past the last cell (pending wrap).
    assert_eq!(preedit_anchor(true, (80, 30), 80, 24), (79, 23));
}

#[test]
fn anchor_falls_back_to_the_bottom_left_cell() {
    assert_eq!(preedit_anchor(false, (7, 3), 80, 24), (0, 23));
    assert_eq!(preedit_anchor(true, (7, 3), 0, 0), (0, 0));
}

// ── cell_area ────────────────────────────────────────────────────────────────

#[test]
fn area_starts_at_the_anchor_cell() {
    // pane at (100, 22), padding 4, 10x20 cells, anchor (3, 2), 4 cells wide
    let area = cell_area([100, 22, 400, 300], 4, 10, 20, (3, 2), 4);
    assert_eq!(area, Some([100 + 4 + 30, 22 + 4 + 40, 40, 20]));
}

#[test]
fn area_of_no_text_is_one_cell() {
    let area = cell_area([0, 0, 400, 300], 0, 10, 20, (5, 0), 0);
    assert_eq!(area, Some([50, 0, 10, 20]));
}

#[test]
fn area_shifts_left_when_it_would_pass_the_right_edge() {
    // 20 cells fit (200 px); anchor at col 18 with 6 cells → starts at col 14
    let area = cell_area([0, 0, 200, 100], 0, 10, 20, (18, 1), 6);
    assert_eq!(area, Some([140, 20, 60, 20]));
}

#[test]
fn area_is_cut_to_the_pane_width() {
    let area = cell_area([50, 0, 100, 100], 5, 10, 20, (3, 0), 40);
    assert_eq!(area, Some([55, 5, 90, 20]));
}

#[test]
fn area_is_none_when_the_row_does_not_fit() {
    assert_eq!(cell_area([0, 0, 200, 50], 0, 10, 20, (0, 2), 3), None);
}

#[test]
fn area_is_none_for_degenerate_sizes() {
    assert_eq!(cell_area([0, 0, 200, 100], 0, 0, 20, (0, 0), 3), None);
    assert_eq!(cell_area([0, 0, 200, 100], 0, 10, 0, (0, 0), 3), None);
    assert_eq!(cell_area([0, 0, 6, 100], 4, 10, 20, (0, 0), 3), None);
}

#[test]
fn area_does_not_overflow_on_huge_inputs() {
    let area = cell_area([u32::MAX - 10, 0, 100, 100], 0, 10, 20, (usize::MAX, 0), 3);
    assert_eq!(area, None);
    assert!(cell_area([0, 0, 100, 100], 0, 10, 20, (u32::MAX as usize, 0), 3).is_some());
}
