use std::time::{Duration, Instant};

use super::*;

const MIN: Duration = Duration::from_secs(60);

#[test]
fn interval_zero_is_off() {
    assert_eq!(autosave_interval(true, 0), None);
}

#[test]
fn interval_is_off_when_sessions_are_not_restored() {
    assert_eq!(autosave_interval(false, 60), None);
    assert_eq!(autosave_interval(false, 0), None);
}

#[test]
fn interval_in_seconds_when_enabled() {
    assert_eq!(autosave_interval(true, 60), Some(MIN));
    assert_eq!(autosave_interval(true, 1), Some(Duration::from_secs(1)));
    assert_eq!(
        autosave_interval(true, u32::MAX),
        Some(Duration::from_secs(u64::from(u32::MAX)))
    );
}

#[test]
fn timer_off_is_never_due_and_has_no_deadline() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    assert!(!timer.is_due(t0));
    assert_eq!(timer.deadline(), None);
    timer.configure(None, t0);
    assert!(!timer.is_due(t0 + Duration::from_secs(1_000_000)));
    assert_eq!(timer.deadline(), None);
    timer.rearm(t0);
    assert_eq!(timer.deadline(), None, "rearming an off timer keeps it off");
}

#[test]
fn timer_is_due_only_once_the_interval_has_passed() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    timer.configure(Some(MIN), t0);
    assert_eq!(timer.deadline(), Some(t0 + MIN));
    assert!(!timer.is_due(t0), "not due right after being switched on");
    assert!(!timer.is_due(t0 + MIN - Duration::from_millis(1)));
    assert!(timer.is_due(t0 + MIN));
    assert!(timer.is_due(t0 + MIN * 3));
}

#[test]
fn rearm_starts_a_new_period_from_now() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    timer.configure(Some(MIN), t0);
    let late = t0 + MIN + Duration::from_secs(7);
    assert!(timer.is_due(late));
    timer.rearm(late);
    assert!(!timer.is_due(late));
    assert_eq!(timer.deadline(), Some(late + MIN));
    assert!(timer.is_due(late + MIN));
}

#[test]
fn configure_with_same_interval_keeps_the_pending_deadline() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    timer.configure(Some(MIN), t0);
    // Called on every event-loop tick: must not push the deadline forward.
    timer.configure(Some(MIN), t0 + Duration::from_secs(30));
    timer.configure(Some(MIN), t0 + Duration::from_secs(59));
    assert_eq!(timer.deadline(), Some(t0 + MIN));
}

#[test]
fn configure_with_new_interval_restarts_the_countdown() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    timer.configure(Some(MIN), t0);
    let t1 = t0 + Duration::from_secs(30);
    timer.configure(Some(Duration::from_secs(10)), t1);
    assert_eq!(timer.deadline(), Some(t1 + Duration::from_secs(10)));
}

#[test]
fn configure_off_clears_the_deadline_and_on_again_restarts_it() {
    let t0 = Instant::now();
    let mut timer = AutosaveTimer::default();
    timer.configure(Some(MIN), t0);
    timer.configure(None, t0 + MIN * 2);
    assert_eq!(timer.deadline(), None);
    assert!(!timer.is_due(t0 + MIN * 5));
    let t1 = t0 + MIN * 6;
    timer.configure(Some(MIN), t1);
    assert!(!timer.is_due(t1), "no save the instant it is switched on");
    assert_eq!(timer.deadline(), Some(t1 + MIN));
}

#[test]
fn unchanged_snapshot_is_skipped() {
    let mut timer = AutosaveTimer::default();
    assert!(timer.should_write("a"), "nothing written yet");
    timer.record_written("a".into());
    assert!(!timer.should_write("a"));
    assert!(timer.should_write("b"));
    timer.record_written("b".into());
    assert!(
        timer.should_write("a"),
        "going back to an older state writes"
    );
}

#[test]
fn forget_written_forces_the_next_write() {
    let mut timer = AutosaveTimer::default();
    timer.record_written("a".into());
    timer.forget_written();
    assert!(timer.should_write("a"));
}

#[test]
fn next_wakeup_takes_the_earlier_instant() {
    let t0 = Instant::now();
    let blink = t0 + Duration::from_millis(500);
    assert_eq!(next_wakeup(blink, None), blink);
    assert_eq!(next_wakeup(blink, Some(t0 + MIN)), blink);
    let soon = t0 + Duration::from_millis(100);
    assert_eq!(next_wakeup(blink, Some(soon)), soon);
    assert_eq!(next_wakeup(blink, Some(blink)), blink);
}

#[test]
fn stale_flags_all_set_when_nothing_was_dumped() {
    assert_eq!(stale_scrollback_flags(None, &[4, 5]), vec![true, true]);
}

#[test]
fn stale_flags_clear_for_panes_still_in_their_slot() {
    assert_eq!(
        stale_scrollback_flags(Some(&[Some(4), Some(5)]), &[4, 5]),
        vec![false, false]
    );
}

#[test]
fn stale_flags_mark_moved_new_and_shifted_panes() {
    // Pane 5 was closed and 9 opened in its slot.
    assert_eq!(
        stale_scrollback_flags(Some(&[Some(4), Some(5)]), &[4, 9]),
        vec![false, true]
    );
    // First pane closed: the survivor shifted into slot 0.
    assert_eq!(
        stale_scrollback_flags(Some(&[Some(4), Some(5)]), &[5]),
        vec![true]
    );
    // A pane was added after the dump.
    assert_eq!(
        stale_scrollback_flags(Some(&[Some(4)]), &[4, 7]),
        vec![false, true]
    );
    assert_eq!(stale_scrollback_flags(Some(&[]), &[]), Vec::<bool>::new());
}

#[test]
fn stale_flags_stay_set_for_a_position_with_no_known_owner() {
    // Restored from a file that already flagged slot 0: still not trusted.
    assert_eq!(
        stale_scrollback_flags(Some(&[None, Some(5)]), &[4, 5]),
        vec![true, false]
    );
}

#[test]
fn missing_flag_means_current_scrollback() {
    assert!(!scrollback_is_stale(&[], 0));
    assert!(!scrollback_is_stale(&[false, true], 0));
    assert!(scrollback_is_stale(&[false, true], 1));
    assert!(!scrollback_is_stale(&[false, true], 2));
}

#[test]
fn no_stale_scrollback_only_when_no_flag_is_set() {
    assert!(no_stale_scrollback(&[]));
    assert!(no_stale_scrollback(&[false, false]));
    assert!(!no_stale_scrollback(&[false, true]));
}

#[test]
fn restored_owners_are_the_restored_panes_when_everything_lined_up() {
    assert_eq!(
        restored_scrollback_owners(true, 2, &[], &[10, 11]),
        vec![Some(10), Some(11)]
    );
}

#[test]
fn restored_owners_skip_positions_flagged_stale_in_the_file() {
    assert_eq!(
        restored_scrollback_owners(true, 2, &[true, false], &[10, 11]),
        vec![None, Some(11)]
    );
}

#[test]
fn restored_owners_empty_when_a_pane_failed_to_start_or_the_tab_moved() {
    assert!(restored_scrollback_owners(true, 3, &[], &[10, 11]).is_empty());
    assert!(restored_scrollback_owners(false, 2, &[], &[10, 11]).is_empty());
    assert!(restored_scrollback_owners(true, 0, &[], &[]).is_empty());
}

#[test]
fn a_crash_restore_keeps_flagging_the_same_pane_until_a_full_save() {
    // Periodic save flagged slot 1; after restoring that file the new pane in
    // slot 1 still has no scrollback file of its own.
    let owners = restored_scrollback_owners(true, 2, &[false, true], &[20, 21]);
    assert_eq!(
        stale_scrollback_flags(Some(&owners), &[20, 21]),
        vec![false, true]
    );
}
