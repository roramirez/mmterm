use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

// ── autosave_interval ────────────────────────────────────────────────────────

#[test]
fn interval_zero_means_off() {
    assert_eq!(autosave_interval(0, true), None);
}

#[test]
fn interval_off_when_sessions_are_not_restored() {
    assert_eq!(autosave_interval(30, false), None);
    assert_eq!(autosave_interval(0, false), None);
}

#[test]
fn interval_uses_the_configured_seconds() {
    assert_eq!(autosave_interval(30, true), Some(secs(30)));
    assert_eq!(autosave_interval(3600, true), Some(secs(3600)));
}

#[test]
fn interval_clamps_tiny_values_to_the_minimum() {
    for tiny in 1..MIN_AUTOSAVE_SECS {
        assert_eq!(
            autosave_interval(tiny, true),
            Some(secs(MIN_AUTOSAVE_SECS)),
            "{tiny}s must be raised to the minimum"
        );
    }
    assert_eq!(
        autosave_interval(MIN_AUTOSAVE_SECS, true),
        Some(secs(MIN_AUTOSAVE_SECS))
    );
    assert_eq!(
        autosave_interval(MIN_AUTOSAVE_SECS + 1, true),
        Some(secs(MIN_AUTOSAVE_SECS + 1))
    );
}

#[test]
fn interval_accepts_the_largest_value() {
    assert_eq!(autosave_interval(u64::MAX, true), Some(secs(u64::MAX)));
}

// ── autosave_due ─────────────────────────────────────────────────────────────

#[test]
fn never_due_when_off() {
    let last = Instant::now();
    assert!(!autosave_due(last + secs(10_000), last, None));
}

#[test]
fn not_due_before_the_interval() {
    let last = Instant::now();
    assert!(!autosave_due(last, last, Some(secs(10))));
    assert!(!autosave_due(
        last + Duration::from_millis(9_999),
        last,
        Some(secs(10))
    ));
}

#[test]
fn due_at_and_after_the_interval() {
    let last = Instant::now();
    assert!(autosave_due(last + secs(10), last, Some(secs(10))));
    assert!(autosave_due(last + secs(11), last, Some(secs(10))));
}

#[test]
fn not_due_when_now_is_before_last() {
    // A `now` captured before `last` must not underflow or trigger a save.
    let now = Instant::now();
    assert!(!autosave_due(now, now + secs(1), Some(secs(10))));
}

#[test]
fn due_respects_the_clamped_interval() {
    let last = Instant::now();
    let interval = autosave_interval(1, true);
    assert!(!autosave_due(last + secs(1), last, interval));
    assert!(autosave_due(last + secs(MIN_AUTOSAVE_SECS), last, interval));
}

// ── next_autosave_wakeup ─────────────────────────────────────────────────────

#[test]
fn wakeup_is_default_when_off() {
    let last = Instant::now();
    let default = last + secs(1);
    assert_eq!(next_autosave_wakeup(last, None, default), default);
}

#[test]
fn wakeup_is_the_deadline_when_it_comes_first() {
    let last = Instant::now();
    let default = last + secs(600);
    assert_eq!(
        next_autosave_wakeup(last, Some(secs(10)), default),
        last + secs(10)
    );
}

#[test]
fn wakeup_is_default_when_default_comes_first() {
    let last = Instant::now();
    let default = last + Duration::from_millis(500);
    assert_eq!(next_autosave_wakeup(last, Some(secs(10)), default), default);
}

#[test]
fn wakeup_survives_an_unrepresentable_deadline() {
    let last = Instant::now();
    let default = last + secs(1);
    assert_eq!(
        next_autosave_wakeup(last, Some(secs(u64::MAX)), default),
        default
    );
}

#[test]
fn wakeup_deadline_is_one_at_which_the_save_is_due() {
    // The loop must not wake up early and find nothing to do (busy loop).
    let last = Instant::now();
    let interval = Some(secs(10));
    let wake = next_autosave_wakeup(last, interval, last + secs(600));
    assert!(autosave_due(wake, last, interval));
}

// ── session_changed ──────────────────────────────────────────────────────────

#[test]
fn first_save_of_a_run_always_writes() {
    assert!(session_changed(None, "active_tab = 0\n"));
    assert!(session_changed(None, ""));
}

#[test]
fn identical_session_is_not_rewritten() {
    assert!(!session_changed(
        Some("active_tab = 0\n"),
        "active_tab = 0\n"
    ));
}

#[test]
fn different_session_is_rewritten() {
    assert!(session_changed(
        Some("active_tab = 0\n"),
        "active_tab = 1\n"
    ));
}
