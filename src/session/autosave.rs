//! Scheduling of the periodic session save. Everything here is pure: the
//! caller passes the current `Instant` and does the actual write.

use std::time::{Duration, Instant};

/// The autosave period for the given settings, or `None` when the periodic
/// save is off: `secs == 0`, or sessions are not restored at all.
pub fn autosave_interval(restore_session: bool, secs: u32) -> Option<Duration> {
    (restore_session && secs > 0).then(|| Duration::from_secs(u64::from(secs)))
}

/// The earlier of the event loop's own next wake-up and the autosave deadline,
/// so an idle window still wakes in time without waking more often otherwise.
pub fn next_wakeup(default: Instant, deadline: Option<Instant>) -> Instant {
    match deadline {
        Some(d) if d < default => d,
        _ => default,
    }
}

/// When the next periodic save is due and what the last one wrote.
#[derive(Debug, Default)]
pub struct AutosaveTimer {
    interval: Option<Duration>,
    next_due: Option<Instant>,
    /// Serialized session of the last periodic write; `None` when unknown
    /// (nothing written yet, or another save replaced the file since).
    last_written: Option<String>,
}

impl AutosaveTimer {
    /// Applies the current setting. A changed interval (including switching
    /// the autosave on) restarts the countdown from `now`; an unchanged one
    /// leaves the pending deadline alone, so this can be called on every tick.
    pub fn configure(&mut self, interval: Option<Duration>, now: Instant) {
        if self.interval != interval {
            self.interval = interval;
            self.next_due = interval.map(|i| now + i);
        }
    }

    /// The instant the next save is due; `None` while the autosave is off.
    pub fn deadline(&self) -> Option<Instant> {
        self.next_due
    }

    /// Whether a save is due at `now`. Never while the autosave is off.
    pub fn is_due(&self, now: Instant) -> bool {
        self.next_due.is_some_and(|due| now >= due)
    }

    /// Starts the next period at `now`, whether or not anything was written
    /// (a skipped or failed save waits a full interval before the next try).
    pub fn rearm(&mut self, now: Instant) {
        self.next_due = self.interval.map(|i| now + i);
    }

    /// Whether `content` differs from what the last periodic save wrote.
    pub fn should_write(&self, content: &str) -> bool {
        self.last_written.as_deref() != Some(content)
    }

    /// Remembers what was just written, so an identical snapshot is skipped.
    pub fn record_written(&mut self, content: String) {
        self.last_written = Some(content);
    }

    /// Another save replaced the session file: the next periodic save must
    /// write even if its snapshot matches the last periodic one.
    pub fn forget_written(&mut self) {
        self.last_written = None;
    }
}

/// Per pane (in slot order), whether the scrollback file stored for that
/// position belongs to a different pane than the one there now.
///
/// `dumped` holds, in slot order, the pane whose scrollback was last written
/// for each position of this tab (`None` when nothing was written for the tab
/// or for that position). The files
/// are named by position, so a pane that moved, or a position that now holds
/// another pane, must not pick up the file on restore.
pub fn stale_scrollback_flags(dumped: Option<&[Option<usize>]>, current: &[usize]) -> Vec<bool> {
    current
        .iter()
        .enumerate()
        .map(|(slot, id)| dumped.and_then(|d| d.get(slot).copied().flatten()) != Some(*id))
        .collect()
}

/// Whether the scrollback file of `slot` must be ignored on restore. A missing
/// entry means the file is current (files written by a full save).
pub fn scrollback_is_stale(flags: &[bool], slot: usize) -> bool {
    flags.get(slot).copied().unwrap_or(false)
}

/// After restoring a tab: the pane that owns the scrollback file of each
/// position, in slot order. `pane_ids` are the panes that started.
///
/// The files match the restored panes only when the tab kept its position
/// (`same_position`) and all `expected` panes started; otherwise nothing is
/// trusted and a later periodic save flags every pane of the tab. A position
/// the session file already flagged stale stays without an owner.
pub fn restored_scrollback_owners(
    same_position: bool,
    expected: usize,
    stale: &[bool],
    pane_ids: &[usize],
) -> Vec<Option<usize>> {
    if !same_position || pane_ids.len() != expected {
        return Vec::new();
    }
    pane_ids
        .iter()
        .enumerate()
        .map(|(slot, &id)| (!scrollback_is_stale(stale, slot)).then_some(id))
        .collect()
}

/// `true` when no pane is flagged, so the field is left out of the file.
pub fn no_stale_scrollback(flags: &[bool]) -> bool {
    !flags.iter().any(|&f| f)
}

#[cfg(test)]
#[path = "autosave_test.rs"]
mod tests;
