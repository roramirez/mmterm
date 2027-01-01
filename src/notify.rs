//! Desktop notification for a long command that finished out of sight.
//!
//! Pure decision and text helpers; the delivery itself lives in `drain.rs`
//! (`dispatch_notification`, shared with OSC 777).

use std::time::Duration;

#[cfg(test)]
#[path = "notify_test.rs"]
mod tests;

/// Everything the decision depends on besides the command itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyContext {
    /// `general.notify_command_seconds`; `0` turns the feature off.
    pub threshold_secs: u64,
    /// `general.shell_integration`.
    pub shell_integration: bool,
    /// `general.desktop_notifications`.
    pub desktop_notifications: bool,
    /// The command ran in the tab that is in front.
    pub tab_active: bool,
    /// The mmterm window has OS focus.
    pub window_focused: bool,
}

/// Whether a command that ran for `duration` deserves a desktop notification.
///
/// It does when the feature is on (threshold > 0, shell integration and
/// desktop notifications enabled), the command ran at least the threshold, and
/// the user is not looking at it: its tab is in the background or the window
/// has no focus. `duration` is `None` when the start of the command was never
/// seen (no OSC 133 `C`), which never notifies.
pub fn should_notify_command(ctx: NotifyContext, duration: Option<Duration>) -> bool {
    if ctx.threshold_secs == 0 || !ctx.shell_integration || !ctx.desktop_notifications {
        return false;
    }
    let Some(duration) = duration else {
        return false;
    };
    if duration < Duration::from_secs(ctx.threshold_secs) {
        return false;
    }
    !(ctx.tab_active && ctx.window_focused)
}

/// Compact duration: `42s`, `3m 12s`, `1h 05m`. Fractions of a second are
/// dropped; from one hour on the seconds are dropped too.
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// Title and body of the notification for a finished command.
///
/// `tab_idx` is zero-based; the body shows the one-based position used by the
/// tab bar, followed by the tab's own name when it has one.
pub fn command_notification(
    code: i32,
    tab_idx: usize,
    tab_name: Option<&str>,
    duration: Duration,
) -> (String, String) {
    let title = if code == 0 {
        "Command finished".to_string()
    } else {
        format!("Command failed (exit {code})")
    };
    let took = format_duration(duration);
    let pos = tab_idx + 1;
    let body = match tab_name.map(str::trim).filter(|n| !n.is_empty()) {
        Some(name) => format!("Tab {pos} ({name}): took {took}"),
        None => format!("Tab {pos}: took {took}"),
    };
    (title, body)
}

/// The notification to send for a command that just finished in tab
/// `tab_idx`, or `None` when it should stay silent (see
/// [`should_notify_command`]).
pub fn finished_command_notification(
    ctx: NotifyContext,
    code: i32,
    tab_idx: usize,
    tab_name: Option<&str>,
    duration: Option<Duration>,
) -> Option<(String, String)> {
    if !should_notify_command(ctx, duration) {
        return None;
    }
    Some(command_notification(code, tab_idx, tab_name, duration?))
}
