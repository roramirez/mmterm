use super::*;

// ── next_tab_index ────────────────────────────────────────────────────────────

#[test]
fn next_wraps_from_last_to_first() {
    assert_eq!(next_tab_index(2, 3), 0);
}

#[test]
fn next_advances_by_one() {
    assert_eq!(next_tab_index(0, 3), 1);
    assert_eq!(next_tab_index(1, 3), 2);
}

#[test]
fn next_with_single_tab_stays() {
    assert_eq!(next_tab_index(0, 1), 0);
}

// ── prev_tab_index ────────────────────────────────────────────────────────────

#[test]
fn prev_wraps_from_first_to_last() {
    assert_eq!(prev_tab_index(0, 3), 2);
}

#[test]
fn prev_decrements_by_one() {
    assert_eq!(prev_tab_index(2, 3), 1);
    assert_eq!(prev_tab_index(1, 3), 0);
}

#[test]
fn prev_with_single_tab_stays() {
    assert_eq!(prev_tab_index(0, 1), 0);
}

// ── close_tab_index ───────────────────────────────────────────────────────────

#[test]
fn close_last_tab_clamps_to_new_last() {
    // Removing index 2 from [0,1,2] → new last is 1.
    assert_eq!(close_tab_index(2, 3), 1);
}

#[test]
fn close_middle_tab_keeps_index() {
    // Removing index 1 from [0,1,2] → active stays at 1 (now pointing to old 2).
    assert_eq!(close_tab_index(1, 3), 1);
}

#[test]
fn close_first_tab_keeps_zero() {
    assert_eq!(close_tab_index(0, 3), 0);
}

#[test]
fn close_only_remaining_pair() {
    // Removing index 1 from [0,1] → clamps to 0.
    assert_eq!(close_tab_index(1, 2), 0);
    // Removing index 0 from [0,1] → stays at 0.
    assert_eq!(close_tab_index(0, 2), 0);
}

// ── move_tab_index ────────────────────────────────────────────────────────────

#[test]
fn move_left_decrements() {
    assert_eq!(move_tab_index(2, 3, true), 1);
}

#[test]
fn move_left_at_first_stays() {
    assert_eq!(move_tab_index(0, 3, true), 0);
}

#[test]
fn move_right_increments() {
    assert_eq!(move_tab_index(0, 3, false), 1);
}

#[test]
fn move_right_at_last_stays() {
    assert_eq!(move_tab_index(2, 3, false), 2);
}

#[test]
fn move_with_single_tab_stays() {
    assert_eq!(move_tab_index(0, 1, true), 0);
    assert_eq!(move_tab_index(0, 1, false), 0);
}

// ── next_pane_in_layout ───────────────────────────────────────────────────────

#[test]
fn next_pane_advances_to_next_leaf() {
    assert_eq!(next_pane_in_layout(&[10, 20, 30], 10), 20);
    assert_eq!(next_pane_in_layout(&[10, 20, 30], 20), 30);
}

#[test]
fn next_pane_wraps_from_last_to_first() {
    assert_eq!(next_pane_in_layout(&[10, 20, 30], 30), 10);
}

#[test]
fn next_pane_single_pane_returns_same() {
    assert_eq!(next_pane_in_layout(&[5], 5), 5);
}

#[test]
fn next_pane_active_not_in_leaves_returns_active() {
    assert_eq!(next_pane_in_layout(&[1, 2, 3], 99), 99);
}

// ── needs_quit_confirm ────────────────────────────────────────────────────────

#[test]
fn single_tab_single_pane_no_confirm() {
    assert!(!needs_quit_confirm(1, 1, false));
}

#[test]
fn multiple_tabs_needs_confirm() {
    assert!(needs_quit_confirm(2, 1, false));
    assert!(needs_quit_confirm(5, 1, false));
}

#[test]
fn single_tab_multiple_panes_needs_confirm() {
    assert!(needs_quit_confirm(1, 2, false));
    assert!(needs_quit_confirm(1, 4, false));
}

#[test]
fn multiple_tabs_multiple_panes_needs_confirm() {
    assert!(needs_quit_confirm(3, 3, false));
}

// ── tab_label ─────────────────────────────────────────────────────────────────

#[test]
fn tab_label_defaults_to_1_indexed_number() {
    assert_eq!(tab_label(0, None, None, false, None), " 1 ");
    assert_eq!(tab_label(2, None, None, false, None), " 3 ");
}

#[test]
fn tab_label_uses_user_name() {
    assert_eq!(tab_label(0, Some("shell"), None, false, None), " 1: shell ");
    assert_eq!(tab_label(8, Some("shell"), None, false, None), " 9: shell ");
}

#[test]
fn tab_label_uses_osc_title_when_no_user_name() {
    assert_eq!(tab_label(2, None, Some("vim"), false, None), " 3: vim ");
}

#[test]
fn tab_label_user_name_takes_priority_over_osc() {
    assert_eq!(
        tab_label(0, Some("myshell"), Some("vim"), false, None),
        " 1: myshell "
    );
}

#[test]
fn tab_label_rename_buf_shown_when_active() {
    assert_eq!(tab_label(0, None, None, true, Some("new")), " new| ");
}

#[test]
fn tab_label_rename_buf_ignored_when_not_active() {
    // rename_buf only applies to the active tab
    assert_eq!(tab_label(0, None, None, false, Some("new")), " 1 ");
}

// ── should_show_cursor ────────────────────────────────────────────────────────

#[test]
fn cursor_shown_when_active_insert_blink_no_scroll() {
    assert!(should_show_cursor(true, true, true, 0));
}

#[test]
fn cursor_hidden_when_not_active() {
    assert!(!should_show_cursor(false, true, true, 0));
}

#[test]
fn cursor_hidden_when_not_insert_mode() {
    assert!(!should_show_cursor(true, false, true, 0));
}

#[test]
fn cursor_hidden_when_blink_off() {
    assert!(!should_show_cursor(true, true, false, 0));
}

#[test]
fn cursor_hidden_when_scrolled() {
    assert!(!should_show_cursor(true, true, true, 5));
}

// ── visible_tab_window ────────────────────────────────────────────────────────

#[test]
fn window_all_fit_no_chevrons() {
    let widths = [40, 50, 60];
    let w = visible_tab_window(&widths, 1, 1000, 20);
    assert_eq!((w.first, w.last), (0, 2));
    assert!(!w.left_chevron && !w.right_chevron);
}

#[test]
fn window_empty_is_safe() {
    let w = visible_tab_window(&[], 0, 100, 20);
    assert_eq!((w.first, w.last), (0, 0));
    assert!(!w.left_chevron && !w.right_chevron);
}

#[test]
fn window_active_middle_overflow_both_chevrons() {
    // 5 tabs of 100px each = 500 total; only ~150px available.
    let widths = [100, 100, 100, 100, 100];
    let w = visible_tab_window(&widths, 2, 150, 20);
    assert!(w.first <= 2 && 2 <= w.last, "active must stay visible");
    assert!(w.left_chevron, "tabs hidden to the left");
    assert!(w.right_chevron, "tabs hidden to the right");
}

#[test]
fn window_active_first_no_left_chevron() {
    let widths = [100, 100, 100, 100];
    let w = visible_tab_window(&widths, 0, 150, 20);
    assert_eq!(w.first, 0);
    assert!(!w.left_chevron);
    assert!(w.right_chevron);
}

#[test]
fn window_active_last_no_right_chevron() {
    let widths = [100, 100, 100, 100];
    let n = widths.len();
    let w = visible_tab_window(&widths, n - 1, 150, 20);
    assert_eq!(w.last, n - 1);
    assert!(w.left_chevron);
    assert!(!w.right_chevron);
}

#[test]
fn window_single_overwide_tab_does_not_panic() {
    let widths = [500];
    let w = visible_tab_window(&widths, 0, 100, 20);
    assert_eq!((w.first, w.last), (0, 0));
    assert!(!w.left_chevron && !w.right_chevron);
}

#[test]
fn window_active_overwide_in_strip_still_visible() {
    // The active tab alone exceeds avail; it must still be the visible one.
    let widths = [50, 500, 50];
    let w = visible_tab_window(&widths, 1, 100, 20);
    assert!(w.first <= 1 && 1 <= w.last);
}

// ── close_tab_decision / close_pane_quits ─────────────────────────────────────

#[test]
fn close_last_tab_goes_through_quit_flow() {
    assert_eq!(close_tab_decision(1, 1, false), CloseTabDecision::Quit);
    // Even with several panes: the quit flow owns that confirmation.
    assert_eq!(close_tab_decision(1, 3, false), CloseTabDecision::Quit);
}

#[test]
fn close_multi_pane_tab_asks_first() {
    assert_eq!(close_tab_decision(2, 2, false), CloseTabDecision::Confirm);
    assert_eq!(close_tab_decision(5, 4, false), CloseTabDecision::Confirm);
}

#[test]
fn close_single_pane_tab_among_several_closes_directly() {
    assert_eq!(close_tab_decision(2, 1, false), CloseTabDecision::Close);
    assert_eq!(close_tab_decision(2, 0, false), CloseTabDecision::Close);
}

#[test]
fn close_tab_with_no_tabs_never_quits_or_asks() {
    assert_eq!(close_tab_decision(0, 0, false), CloseTabDecision::Close);
}

#[test]
fn close_busy_single_pane_tab_asks_first() {
    assert_eq!(close_tab_decision(2, 1, true), CloseTabDecision::Confirm);
    assert_eq!(close_tab_decision(2, 3, true), CloseTabDecision::Confirm);
}

#[test]
fn close_busy_last_tab_still_goes_through_quit_flow() {
    assert_eq!(close_tab_decision(1, 1, true), CloseTabDecision::Quit);
    assert_eq!(close_tab_decision(1, 2, true), CloseTabDecision::Quit);
}

#[test]
fn close_pane_quits_only_for_the_last_pane_of_the_last_tab() {
    assert_eq!(close_pane_decision(1, 1, false), ClosePaneDecision::Quit);
    assert_eq!(close_pane_decision(1, 1, true), ClosePaneDecision::Quit);
    assert_eq!(close_pane_decision(1, 2, false), ClosePaneDecision::Close);
    assert_eq!(close_pane_decision(2, 1, false), ClosePaneDecision::Close);
    assert_eq!(close_pane_decision(0, 0, false), ClosePaneDecision::Close);
}

#[test]
fn close_busy_pane_asks_first() {
    assert_eq!(close_pane_decision(1, 2, true), ClosePaneDecision::Confirm);
    assert_eq!(close_pane_decision(2, 1, true), ClosePaneDecision::Confirm);
    assert_eq!(close_pane_decision(3, 4, true), ClosePaneDecision::Confirm);
}

#[test]
fn quit_with_a_running_program_needs_confirm_even_for_one_pane() {
    assert!(needs_quit_confirm(1, 1, true));
    assert!(needs_quit_confirm(2, 3, true));
}

// ── RunningPrograms ───────────────────────────────────────────────────────────

#[test]
fn running_programs_is_none_when_no_pane_is_busy() {
    assert_eq!(RunningPrograms::from_panes(Vec::new()), None);
}

#[test]
fn running_programs_counts_busy_panes_and_keeps_the_first_known_name() {
    let running = RunningPrograms::from_panes(vec![
        None,
        Some("vim".to_string()),
        Some("cargo".to_string()),
    ]);
    assert_eq!(
        running,
        Some(RunningPrograms {
            count: 3,
            name: Some("vim".to_string()),
        })
    );
}

#[test]
fn running_programs_describe_names_the_program() {
    let one = RunningPrograms {
        count: 1,
        name: Some("vim".to_string()),
    };
    assert_eq!(one.describe(), "vim is still running.");
    let two = RunningPrograms {
        count: 2,
        name: Some("vim".to_string()),
    };
    assert_eq!(two.describe(), "vim and 1 other program are still running.");
    let four = RunningPrograms {
        count: 4,
        name: Some("vim".to_string()),
    };
    assert_eq!(
        four.describe(),
        "vim and 3 other programs are still running."
    );
}

#[test]
fn running_programs_describe_is_generic_without_a_name() {
    let one = RunningPrograms {
        count: 1,
        name: None,
    };
    assert_eq!(one.describe(), "A program is still running.");
    let three = RunningPrograms {
        count: 3,
        name: None,
    };
    assert_eq!(three.describe(), "3 programs are still running.");
}

// ── active_after_remove ───────────────────────────────────────────────────────

#[test]
fn removing_a_tab_left_of_the_active_keeps_the_same_tab_focused() {
    // Tabs [a, b, C, d] with C active; removing a leaves [b, C, d].
    assert_eq!(active_after_remove(2, 0, 4), 1);
    assert_eq!(active_after_remove(2, 1, 4), 1);
    assert_eq!(active_after_remove(3, 0, 4), 2);
}

#[test]
fn removing_a_tab_right_of_the_active_leaves_the_index_alone() {
    assert_eq!(active_after_remove(1, 2, 4), 1);
    assert_eq!(active_after_remove(0, 3, 4), 0);
}

#[test]
fn removing_the_active_tab_matches_close_tab_index() {
    for count in 2..6 {
        for active in 0..count {
            assert_eq!(
                active_after_remove(active, active, count),
                close_tab_index(active, count)
            );
        }
    }
}

#[test]
fn active_after_remove_always_lands_inside_the_new_list() {
    for count in 2..7 {
        for active in 0..count {
            for removed in 0..count {
                assert!(active_after_remove(active, removed, count) < count - 1);
            }
        }
    }
}

// ── rename_input_text ─────────────────────────────────────────────────────────

#[test]
fn rename_input_keeps_plain_text_and_spaces() {
    assert_eq!(rename_input_text("my tab"), "my tab");
    assert_eq!(rename_input_text("ñandú 日本"), "ñandú 日本");
}

#[test]
fn rename_input_keeps_only_the_first_line() {
    assert_eq!(rename_input_text("build\nrm -rf /"), "build");
    assert_eq!(rename_input_text("one\r\ntwo"), "one");
}

#[test]
fn rename_input_drops_control_characters() {
    assert_eq!(rename_input_text("a\tb\x1b[31mc"), "ab[31mc");
    assert_eq!(rename_input_text(""), "");
    assert_eq!(rename_input_text("\n"), "");
}

// ── display_cols / truncation ─────────────────────────────────────────────────

#[test]
fn display_cols_counts_wide_characters_twice() {
    assert_eq!(display_cols("abc"), 3);
    assert_eq!(display_cols("日本"), 4);
    assert_eq!(display_cols("a🚀b"), 4);
    assert_eq!(display_cols(""), 0);
}

#[test]
fn truncate_end_leaves_short_text_alone() {
    assert_eq!(truncate_end("vim", 24), "vim");
    assert_eq!(truncate_end("exactly10c", 10), "exactly10c");
}

#[test]
fn truncate_end_cuts_and_adds_ellipsis_within_the_limit() {
    let out = truncate_end("a-very-long-process-title", 10);
    assert_eq!(out, "a-very-lo…");
    assert_eq!(display_cols(&out), 10);
}

#[test]
fn truncate_end_never_splits_a_wide_character() {
    // 5 wide chars = 10 columns; limit 6 fits two of them plus the ellipsis.
    let out = truncate_end("日本語日本", 6);
    assert_eq!(out, "日本…");
    assert!(display_cols(&out) <= 6);
}

#[test]
fn truncate_start_keeps_the_end_of_the_text() {
    assert_eq!(truncate_start("short", 24), "short");
    let out = truncate_start("0123456789abcdef", 8);
    assert_eq!(out, "…9abcdef");
    assert_eq!(display_cols(&out), 8);
}

#[test]
fn truncation_handles_degenerate_limits() {
    assert_eq!(truncate_end("abc", 1), "…");
    assert_eq!(truncate_end("abc", 0), "…");
    assert_eq!(truncate_start("abc", 1), "…");
}

#[test]
fn tab_label_shortens_long_names_and_titles() {
    let long = "x".repeat(60);
    for label in [
        tab_label(0, Some(&long), None, false, None),
        tab_label(0, None, Some(&long), false, None),
    ] {
        // "1: " prefix, the capped name, and one space of padding on each side.
        assert_eq!(display_cols(&label), MAX_TAB_NAME_COLS + 5);
        assert!(label.ends_with("… "));
    }
}

#[test]
fn tab_label_rename_prompt_keeps_the_typed_end_visible() {
    let long = format!("{}END", "x".repeat(60));
    let label = tab_label(0, None, None, true, Some(&long));
    assert!(label.starts_with(" …"));
    assert!(label.ends_with("END| "));
}

#[test]
fn tab_label_number_follows_the_position_not_the_name() {
    // The same named tab moved to another slot shows the new number.
    assert_eq!(tab_label(0, Some("api"), None, false, None), " 1: api ");
    assert_eq!(tab_label(3, Some("api"), None, false, None), " 4: api ");
    // Beyond 9 there is no shortcut, but the number still shows.
    assert_eq!(tab_label(11, Some("api"), None, true, None), " 12: api ");
}

#[test]
fn tab_label_rename_prompt_shows_only_the_text_being_typed() {
    assert_eq!(tab_label(4, Some("old"), None, true, Some("ne")), " ne| ");
}

// ── cwd_tab_name ──────────────────────────────────────────────────────────────

#[test]
fn cwd_tab_name_is_the_last_folder() {
    assert_eq!(
        cwd_tab_name("/Users/me/code/mmterm", "/Users/me").as_deref(),
        Some("mmterm")
    );
    assert_eq!(
        cwd_tab_name("/Users/me/code/mmterm/", "/Users/me").as_deref(),
        Some("mmterm")
    );
}

#[test]
fn cwd_tab_name_shows_home_as_tilde() {
    assert_eq!(cwd_tab_name("/Users/me", "/Users/me").as_deref(), Some("~"));
    assert_eq!(
        cwd_tab_name("/Users/me/", "/Users/me").as_deref(),
        Some("~")
    );
    // A folder that merely starts like the home path is not the home.
    assert_eq!(
        cwd_tab_name("/Users/meow", "/Users/me").as_deref(),
        Some("meow")
    );
}

#[test]
fn cwd_tab_name_handles_root_and_empty() {
    assert_eq!(cwd_tab_name("/", "/Users/me").as_deref(), Some("/"));
    assert_eq!(cwd_tab_name("", "/Users/me"), None);
    // Unknown home: nothing is treated as `~`.
    assert_eq!(cwd_tab_name("/srv/app", "").as_deref(), Some("app"));
}

#[test]
fn cwd_tab_name_keeps_folder_names_with_spaces_and_unicode() {
    assert_eq!(
        cwd_tab_name("/tmp/mis cosas/añadidos", "/Users/me").as_deref(),
        Some("añadidos")
    );
}

// ── tab bar mouse ─────────────────────────────────────────────────────────────

fn sample_layout() -> TabBarLayout {
    TabBarLayout {
        tabs: vec![(2, 30, 90), (3, 92, 150)],
        left_chevron: Some((4, 24)),
        right_chevron: Some((770, 790)),
    }
}

#[test]
fn hit_finds_the_tab_under_the_pointer() {
    let l = sample_layout();
    assert_eq!(l.hit(30), TabBarHit::Tab(2));
    assert_eq!(l.hit(89), TabBarHit::Tab(2));
    assert_eq!(l.hit(92), TabBarHit::Tab(3));
    assert_eq!(l.hit(149), TabBarHit::Tab(3));
}

#[test]
fn hit_treats_span_ends_as_exclusive_and_gaps_as_empty() {
    let l = sample_layout();
    assert_eq!(l.hit(90), TabBarHit::Empty); // 2 px gap between badges
    assert_eq!(l.hit(91), TabBarHit::Empty);
    assert_eq!(l.hit(150), TabBarHit::Empty);
    assert_eq!(l.hit(400), TabBarHit::Empty);
    assert_eq!(l.hit(0), TabBarHit::Empty);
}

#[test]
fn hit_finds_the_overflow_chevrons() {
    let l = sample_layout();
    assert_eq!(l.hit(4), TabBarHit::ScrollLeft);
    assert_eq!(l.hit(23), TabBarHit::ScrollLeft);
    assert_eq!(l.hit(24), TabBarHit::Empty);
    assert_eq!(l.hit(770), TabBarHit::ScrollRight);
    assert_eq!(l.hit(790), TabBarHit::Empty);
}

#[test]
fn hit_on_an_empty_layout_is_always_empty() {
    assert_eq!(TabBarLayout::default().hit(10), TabBarHit::Empty);
}

#[test]
fn left_click_selects_and_double_click_renames() {
    let tab = TabBarHit::Tab(3);
    assert_eq!(
        tab_bar_click(tab, TabBarButton::Left, 1),
        Some(TabBarCommand::Select(3))
    );
    assert_eq!(
        tab_bar_click(tab, TabBarButton::Left, 2),
        Some(TabBarCommand::Rename(3))
    );
    // A triple click is a plain selection again, not a second rename.
    assert_eq!(
        tab_bar_click(tab, TabBarButton::Left, 3),
        Some(TabBarCommand::Select(3))
    );
}

#[test]
fn middle_click_closes_only_when_it_lands_on_a_tab() {
    assert_eq!(
        tab_bar_click(TabBarHit::Tab(1), TabBarButton::Middle, 1),
        Some(TabBarCommand::Close(1))
    );
    for hit in [
        TabBarHit::Empty,
        TabBarHit::ScrollLeft,
        TabBarHit::ScrollRight,
    ] {
        assert_eq!(tab_bar_click(hit, TabBarButton::Middle, 1), None);
    }
}

#[test]
fn chevrons_step_through_tabs_with_the_left_button() {
    assert_eq!(
        tab_bar_click(TabBarHit::ScrollLeft, TabBarButton::Left, 1),
        Some(TabBarCommand::Prev)
    );
    assert_eq!(
        tab_bar_click(TabBarHit::ScrollRight, TabBarButton::Left, 2),
        Some(TabBarCommand::Next)
    );
}

#[test]
fn double_click_on_the_empty_bar_opens_a_tab() {
    assert_eq!(tab_bar_click(TabBarHit::Empty, TabBarButton::Left, 1), None);
    assert_eq!(
        tab_bar_click(TabBarHit::Empty, TabBarButton::Left, 2),
        Some(TabBarCommand::New)
    );
}

#[test]
fn other_buttons_do_nothing_on_the_tab_bar() {
    for hit in [
        TabBarHit::Tab(0),
        TabBarHit::Empty,
        TabBarHit::ScrollLeft,
        TabBarHit::ScrollRight,
    ] {
        assert_eq!(tab_bar_click(hit, TabBarButton::Other, 1), None);
    }
}

#[test]
fn wheel_over_the_bar_is_rate_limited() {
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    assert!(tab_wheel_ready(None, t0));
    assert!(!tab_wheel_ready(Some(t0), t0));
    assert!(!tab_wheel_ready(Some(t0), t0 + Duration::from_millis(50)));
    assert!(tab_wheel_ready(Some(t0), t0 + TAB_WHEEL_INTERVAL));
    assert!(tab_wheel_ready(Some(t0), t0 + Duration::from_secs(1)));
}

// ── tab_mark ──────────────────────────────────────────────────────────────────

#[test]
fn active_tab_never_has_a_mark() {
    assert_eq!(tab_mark(true, true, true, true), TabMark::None);
    assert_eq!(tab_mark(true, false, false, true), TabMark::None);
}

#[test]
fn inactive_tab_without_events_has_no_mark() {
    assert_eq!(tab_mark(false, false, false, false), TabMark::None);
}

#[test]
fn each_event_alone_gives_its_own_mark() {
    assert_eq!(tab_mark(false, false, false, true), TabMark::Activity);
    assert_eq!(tab_mark(false, false, true, false), TabMark::Failed);
    assert_eq!(tab_mark(false, true, false, false), TabMark::Bell);
}

#[test]
fn bell_outranks_failure_which_outranks_activity() {
    assert_eq!(tab_mark(false, true, true, true), TabMark::Bell);
    assert_eq!(tab_mark(false, false, true, true), TabMark::Failed);
    assert_eq!(tab_mark(false, true, false, true), TabMark::Bell);
}

// ── last used tab bookkeeping ─────────────────────────────────────────────────

#[test]
fn last_tab_is_forgotten_when_that_tab_is_removed() {
    assert_eq!(last_tab_after_remove(Some(2), 2), None);
    assert_eq!(last_tab_after_remove(None, 0), None);
}

#[test]
fn last_tab_shifts_only_when_a_tab_to_its_left_is_removed() {
    assert_eq!(last_tab_after_remove(Some(3), 1), Some(2));
    assert_eq!(last_tab_after_remove(Some(1), 3), Some(1));
    assert_eq!(last_tab_after_remove(Some(0), 1), Some(0));
}

#[test]
fn last_tab_follows_a_swap() {
    assert_eq!(last_tab_after_swap(Some(1), 1, 2), Some(2));
    assert_eq!(last_tab_after_swap(Some(2), 1, 2), Some(1));
    assert_eq!(last_tab_after_swap(Some(0), 1, 2), Some(0));
    assert_eq!(last_tab_after_swap(None, 1, 2), None);
}

#[test]
fn new_tab_opens_right_after_the_active_one() {
    assert_eq!(new_tab_index(0, 0), 0); // first tab ever
    assert_eq!(new_tab_index(0, 1), 1);
    assert_eq!(new_tab_index(1, 4), 2); // in the middle, not at the end
    assert_eq!(new_tab_index(3, 4), 4); // after the last one
}

// ── tab position ──────────────────────────────────────────────────────────────

#[test]
fn tab_position_reads_left_and_falls_back_to_top() {
    assert_eq!(tab_position_from_str("left"), TabPosition::Left);
    assert_eq!(tab_position_from_str("top"), TabPosition::Top);
    assert_eq!(tab_position_from_str(""), TabPosition::Top);
    assert_eq!(tab_position_from_str("Left"), TabPosition::Top);
    assert_eq!(tab_position_from_str("bottom"), TabPosition::Top);
}

#[test]
fn over_tab_bar_on_top_is_the_strip_along_the_top_edge() {
    let over = |x, y| over_tab_bar(TabPosition::Top, 22, 578, x, y);
    assert!(over(0.0, 0.0));
    assert!(over(790.0, 21.9));
    assert!(!over(10.0, 22.0));
    assert!(!over(10.0, 300.0));
    assert!(!over(10.0, -1.0));
}

#[test]
fn over_tab_bar_on_the_left_is_the_sidebar_above_the_status_bar() {
    let over = |x, y| over_tab_bar(TabPosition::Left, 180, 578, x, y);
    assert!(over(0.0, 0.0));
    assert!(over(179.9, 577.9));
    // Right of the sidebar: a pane, even at the very top of the window.
    assert!(!over(180.0, 5.0));
    // Below the sidebar: the status bar.
    assert!(!over(10.0, 578.0));
    assert!(!over(-1.0, 10.0));
}

// ── sidebar rows ──────────────────────────────────────────────────────────────

#[test]
fn side_tab_name_drops_the_number_prefix() {
    assert_eq!(side_tab_name(0, " 1: mmterm "), "mmterm");
    assert_eq!(side_tab_name(11, " 12: api server "), "api server");
    // The label tab_label builds for a named tab round-trips.
    let label = tab_label(2, Some("logs"), None, false, None);
    assert_eq!(side_tab_name(2, &label), "logs");
}

#[test]
fn side_tab_name_is_empty_for_a_tab_with_only_a_number() {
    assert_eq!(side_tab_name(4, " 5 "), "");
    let label = tab_label(4, None, None, false, None);
    assert_eq!(side_tab_name(4, &label), "");
}

#[test]
fn side_tab_name_keeps_a_label_that_is_not_numbered() {
    // The rename prompt.
    let label = tab_label(0, Some("old"), None, true, Some("new na"));
    assert_eq!(side_tab_name(0, &label), "new na|");
    // Another tab's number is not this tab's prefix.
    assert_eq!(side_tab_name(0, " 2: two "), "2: two");
    // A name that merely starts with the number.
    assert_eq!(side_tab_name(0, " 1st "), "1st");
    assert_eq!(side_tab_name(0, ""), "");
}

#[test]
fn hovered_tab_is_the_tab_under_the_pointer() {
    assert_eq!(hovered_tab(true, TabBarHit::Tab(3)), Some(3));
    // Pointer elsewhere, or over something that is not a tab.
    assert_eq!(hovered_tab(false, TabBarHit::Tab(3)), None);
    assert_eq!(hovered_tab(true, TabBarHit::Empty), None);
    assert_eq!(hovered_tab(true, TabBarHit::ScrollLeft), None);
    assert_eq!(hovered_tab(true, TabBarHit::ScrollRight), None);
}

#[test]
fn split_tab_label_separates_the_number_from_the_name() {
    assert_eq!(split_tab_label(1, " 2: two "), (" 2:", " two "));
    assert_eq!(split_tab_label(11, " 12: a: b "), (" 12:", " a: b "));
    // Only the number: all of it is the number.
    assert_eq!(split_tab_label(2, " 3 "), (" 3 ", ""));
    // The rename prompt, or a label that is not `tab_label`'s: all name.
    assert_eq!(split_tab_label(0, " new-name| "), ("", " new-name| "));
    assert_eq!(split_tab_label(0, " 2: two "), ("", " 2: two "));
    assert_eq!(split_tab_label(0, " 1st "), ("", " 1st "));
    assert_eq!(split_tab_label(0, ""), ("", ""));
    // Wide characters in the name are left alone.
    assert_eq!(split_tab_label(0, " 1: 日本 "), (" 1:", " 日本 "));
}

#[test]
fn split_tab_label_round_trips_what_tab_label_builds() {
    for (index, name) in [(0, Some("one")), (9, Some("ten")), (4, None)] {
        let label = tab_label(index, name, None, false, None);
        let (head, tail) = split_tab_label(index, &label);
        assert_eq!(format!("{head}{tail}"), label);
        assert!(head.contains(&(index + 1).to_string()));
        assert!(!tail.contains(&(index + 1).to_string()));
    }
}
