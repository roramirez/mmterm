//! Decision logic for termination signals (SIGTERM / SIGHUP / SIGINT).
//!
//! The first signal asks the main thread to save the session and exit. That
//! request is only a flag plus an event-loop wakeup, so a main thread that is
//! stuck (blocked on a lock, a hung PTY write, a long save) would never act on
//! it. The functions here decide when the signal-watcher thread stops waiting
//! and terminates the process by itself. They are pure so they can be tested
//! without sending real signals.

use std::time::Duration;

/// Longest the process may stay alive after the first termination signal.
/// Past this the watcher thread terminates it, so a system shutdown or logout
/// is never held up by a stuck main thread.
pub(crate) const FORCE_EXIT_AFTER: Duration = Duration::from_secs(5);

/// A *different* termination signal arriving this soon after the first is
/// taken as part of the same request, not as a second one: session teardown
/// commonly delivers SIGHUP and SIGTERM back to back, and that must not cut
/// the session save short. The same signal repeated always counts.
pub(crate) const SIGNAL_BURST_WINDOW: Duration = Duration::from_millis(500);

/// How often the watcher thread re-checks for signals and the deadline once a
/// shutdown is in progress.
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// What the signal-watcher thread does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShutdownAction {
    /// Nothing to do yet; keep waiting for the main thread to exit.
    Wait,
    /// Ask the main thread to save the session and exit.
    SaveAndExit,
    /// Terminate the process now, without the main thread.
    ForceExit,
}

/// Decide what a newly received signal `signo` means.
///
/// `first` is the signal that started the shutdown in progress together with
/// the time elapsed since it arrived, or `None` when no shutdown is in
/// progress.
pub(crate) fn on_signal(first: Option<(i32, Duration)>, signo: i32) -> ShutdownAction {
    match first {
        None => ShutdownAction::SaveAndExit,
        Some((first_signo, elapsed)) if first_signo != signo && elapsed < SIGNAL_BURST_WINDOW => {
            ShutdownAction::Wait
        }
        Some(_) => ShutdownAction::ForceExit,
    }
}

/// Decide whether the watchdog fires, given the time elapsed since the signal
/// that started the shutdown.
pub(crate) fn on_tick(since_first: Duration) -> ShutdownAction {
    if since_first >= FORCE_EXIT_AFTER {
        ShutdownAction::ForceExit
    } else {
        ShutdownAction::Wait
    }
}

/// Exit status used when the process cannot be terminated by re-raising the
/// signal: the shell convention for "killed by signal `signo`".
pub(crate) fn forced_exit_status(signo: i32) -> i32 {
    128 + signo
}

#[cfg(test)]
#[path = "shutdown_test.rs"]
mod tests;
