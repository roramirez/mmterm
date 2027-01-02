//! Timing of blinking text (SGR 5 / 6).
//!
//! The phase is a pure function of the time elapsed since a fixed epoch, so it
//! never drifts and does not depend on how often frames are drawn: text is
//! shown for one `interval`, hidden for the next, and so on.

use std::time::Duration;

#[cfg(test)]
#[path = "blink_test.rs"]
mod tests;

/// Whether blinking text is in its shown phase `elapsed` after the epoch.
/// A zero `interval` means "no blinking": the text is always shown.
pub fn phase_visible(elapsed: Duration, interval: Duration) -> bool {
    if interval.is_zero() {
        return true;
    }
    (elapsed.as_nanos() / interval.as_nanos()).is_multiple_of(2)
}

/// Time left until the phase flips. `None` when `interval` is zero.
pub fn until_next_toggle(elapsed: Duration, interval: Duration) -> Option<Duration> {
    if interval.is_zero() {
        return None;
    }
    let into_phase = elapsed.as_nanos() % interval.as_nanos();
    let left = interval.as_nanos() - into_phase;
    Some(Duration::from_nanos(
        u64::try_from(left).unwrap_or(u64::MAX),
    ))
}

/// What the event loop has to do for blinking text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tick {
    /// The phase on screen is stale: draw a frame now.
    pub redraw: bool,
    /// Sleep at most this long, so the next flip is drawn on time.
    pub wake_in: Duration,
}

/// Decides whether blinking text needs the event loop at all.
///
/// `None` — nothing to do, schedule no wakeup: blinking is disabled, the
/// interval is zero, or no blinking cell was on screen in the last frame
/// (`on_screen`). Otherwise `shown` is the phase the last frame drew.
pub fn tick(
    enabled: bool,
    on_screen: bool,
    shown: bool,
    elapsed: Duration,
    interval: Duration,
) -> Option<Tick> {
    if !enabled || !on_screen {
        return None;
    }
    let wake_in = until_next_toggle(elapsed, interval)?;
    Some(Tick {
        redraw: phase_visible(elapsed, interval) != shown,
        wake_in,
    })
}
