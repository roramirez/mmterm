//! Periodic session autosave: the pure decisions behind
//! `general.session_autosave_seconds`. The event loop owns the clock and the
//! disk; everything here is plain data in, plain data out.

use std::time::{Duration, Instant};

/// Shortest interval honoured between two autosaves. A smaller non-zero
/// setting (a typo such as `1`) is raised to this so mmterm never writes the
/// session file continuously.
pub const MIN_AUTOSAVE_SECS: u64 = 5;

/// The effective autosave interval, or `None` when autosave is off: the
/// option is `0`, or sessions are not restored at all
/// (`general.restore_session = false`), in which case a saved file would
/// never be read back.
pub fn autosave_interval(seconds: u64, restore_session: bool) -> Option<Duration> {
    if seconds == 0 || !restore_session {
        return None;
    }
    Some(Duration::from_secs(seconds.max(MIN_AUTOSAVE_SECS)))
}

/// Whether an autosave is due at `now`, given when the last one ran (or when
/// the app started) and the interval from [`autosave_interval`].
pub fn autosave_due(now: Instant, last: Instant, interval: Option<Duration>) -> bool {
    match interval {
        Some(interval) => now.saturating_duration_since(last) >= interval,
        None => false,
    }
}

/// The instant the event loop must wake up at: the earlier of `default` (the
/// wake-up it already planned) and the next autosave deadline. With autosave
/// off, or when the deadline cannot be represented, `default` is returned.
pub fn next_autosave_wakeup(
    last: Instant,
    interval: Option<Duration>,
    default: Instant,
) -> Instant {
    match interval.and_then(|i| last.checked_add(i)) {
        Some(deadline) if deadline < default => deadline,
        _ => default,
    }
}

/// Whether the session has to be written: nothing was written yet in this
/// run, or the serialized session differs from the one last written.
pub fn session_changed(last_written: Option<&str>, current: &str) -> bool {
    last_written != Some(current)
}

#[cfg(test)]
#[path = "autosave_test.rs"]
mod tests;
