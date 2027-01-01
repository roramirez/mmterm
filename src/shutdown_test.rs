use super::*;

const TERM: i32 = 15;
const HUP: i32 = 1;
const INT: i32 = 2;

#[test]
fn first_signal_requests_save_and_exit() {
    for signo in [TERM, HUP, INT] {
        assert_eq!(on_signal(None, signo), ShutdownAction::SaveAndExit);
    }
}

#[test]
fn same_signal_again_forces_exit_immediately() {
    for signo in [TERM, HUP, INT] {
        assert_eq!(
            on_signal(Some((signo, Duration::ZERO)), signo),
            ShutdownAction::ForceExit
        );
        assert_eq!(
            on_signal(Some((signo, Duration::from_secs(2))), signo),
            ShutdownAction::ForceExit
        );
    }
}

#[test]
fn different_signal_inside_burst_window_is_the_same_request() {
    assert_eq!(
        on_signal(Some((HUP, Duration::ZERO)), TERM),
        ShutdownAction::Wait
    );
    assert_eq!(
        on_signal(
            Some((TERM, SIGNAL_BURST_WINDOW - Duration::from_millis(1))),
            HUP
        ),
        ShutdownAction::Wait
    );
}

#[test]
fn different_signal_after_burst_window_forces_exit() {
    assert_eq!(
        on_signal(Some((HUP, SIGNAL_BURST_WINDOW)), TERM),
        ShutdownAction::ForceExit
    );
    assert_eq!(
        on_signal(Some((TERM, Duration::from_secs(1))), INT),
        ShutdownAction::ForceExit
    );
}

#[test]
fn watchdog_waits_until_the_deadline() {
    assert_eq!(on_tick(Duration::ZERO), ShutdownAction::Wait);
    assert_eq!(
        on_tick(FORCE_EXIT_AFTER - Duration::from_millis(1)),
        ShutdownAction::Wait
    );
}

#[test]
fn watchdog_forces_exit_at_and_after_the_deadline() {
    assert_eq!(on_tick(FORCE_EXIT_AFTER), ShutdownAction::ForceExit);
    assert_eq!(
        on_tick(FORCE_EXIT_AFTER + Duration::from_secs(60)),
        ShutdownAction::ForceExit
    );
}

#[test]
fn watchdog_never_asks_for_a_second_save() {
    for ms in [0, 100, 4_999, 5_000, 10_000] {
        assert_ne!(
            on_tick(Duration::from_millis(ms)),
            ShutdownAction::SaveAndExit
        );
    }
}

#[test]
fn timing_constants_are_ordered() {
    // The watchdog must be able to notice the deadline, and the burst window
    // must end well before it.
    assert!(POLL_INTERVAL < SIGNAL_BURST_WINDOW);
    assert!(SIGNAL_BURST_WINDOW < FORCE_EXIT_AFTER);
    assert!(FORCE_EXIT_AFTER <= Duration::from_secs(5));
}

#[test]
fn forced_exit_status_follows_the_shell_convention() {
    assert_eq!(forced_exit_status(HUP), 129);
    assert_eq!(forced_exit_status(INT), 130);
    assert_eq!(forced_exit_status(TERM), 143);
}
