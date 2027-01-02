use std::sync::OnceLock;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Timelike};

/// How often the `%git` branch of a working directory is read again.
pub const GIT_REFRESH: Duration = Duration::from_secs(2);

/// The values the tokens of the right-side template stand for. A `None`
/// value removes its token (and one space before it) from the result.
#[derive(Debug, Default, Clone, Copy)]
pub struct StatusVars<'a> {
    /// `%pwd` — working directory of the active pane.
    pub cwd: Option<&'a str>,
    /// `%git` — branch checked out in that directory.
    pub git: Option<&'a str>,
    /// `%host` — short name of this machine.
    pub host: Option<&'a str>,
    /// `%cmd` — title the program in the active pane has set.
    pub cmd: Option<&'a str>,
}

/// Appends the value of an optional token (`%pwd`, `%git`, `%host`, `%cmd`)
/// to `result`; an absent value takes the space before the token with it.
pub(crate) fn apply_pwd_token(result: &mut String, value: Option<&str>) {
    match value {
        Some(p) => result.push_str(p),
        None => {
            if result.ends_with(' ') {
                result.pop();
            }
        }
    }
}

pub(crate) fn apply_date_token<'a>(
    result: &mut String,
    inner: &'a str,
    now: &DateTime<Local>,
) -> &'a str {
    if let Some(close) = inner.find('}') {
        result.push_str(&now.format(&inner[..close]).to_string());
        &inner[close + 1..]
    } else {
        result.push_str("%date{");
        inner
    }
}

/// The token `rest` starts with and the text after it, for the tokens that
/// stand for an optional value.
fn optional_token<'a, 'v>(
    rest: &'a str,
    vars: &StatusVars<'v>,
) -> Option<(Option<&'v str>, &'a str)> {
    let tokens = [
        ("%pwd", vars.cwd),
        ("%git", vars.git),
        ("%host", vars.host),
        ("%cmd", vars.cmd),
    ];
    tokens
        .into_iter()
        .find_map(|(name, value)| rest.strip_prefix(name).map(|after| (value, after)))
}

/// Builds the right-side status bar text from a format string.
///
/// Supported tokens (substituted in place):
/// - `%date{fmt}` — current time formatted with strftime-style `fmt`
/// - `%time`      — current time as `HH:MM`
/// - `%pwd`, `%git`, `%host`, `%cmd` — the matching field of `vars`, or
///   removed (with the space before it) when that field is `None`
///
/// Literal text and spaces between tokens are preserved as-is; a `%` that
/// starts no token is literal text. Returns `None` when `template` is empty or
/// resolves to an empty string.
pub fn resolve(template: &str, vars: &StatusVars, now: &DateTime<Local>) -> Option<String> {
    if template.is_empty() {
        return None;
    }
    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while !rest.is_empty() {
        if let Some((value, after)) = optional_token(rest, vars) {
            apply_pwd_token(&mut result, value);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("%time") {
            result.push_str(&now.format("%H:%M").to_string());
            rest = after;
        } else if let Some(inner) = rest.strip_prefix("%date{") {
            rest = apply_date_token(&mut result, inner, now);
        } else {
            // Literal text up to the next `%`; a `%` that starts no token is
            // itself literal, so the search begins after the first character.
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let next = rest[first..].find('%').map_or(rest.len(), |i| i + first);
            result.push_str(&rest[..next]);
            rest = &rest[next..];
        }
    }
    let trimmed = result.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Whether `template` shows the clock, so the bar must be redrawn when the
/// minute changes even if nothing else happens.
pub fn uses_clock(template: &str) -> bool {
    template.contains("%time") || template.contains("%date{")
}

/// Time left until the wall clock reaches the next full minute.
pub fn until_next_minute(now: &DateTime<Local>) -> Duration {
    let into_minute = Duration::new(
        u64::from(now.second().min(59)),
        now.nanosecond().min(999_999_999),
    );
    Duration::from_secs(60).saturating_sub(into_minute)
}

/// Schedules one redraw per minute for a template that shows the clock.
#[derive(Debug, Default)]
pub struct MinuteTick {
    next: Option<Instant>,
}

impl MinuteTick {
    /// Returns whether the minute changed since the last call (redraw now) and
    /// when to wake up next. `to_next_minute` is only asked for when a new
    /// deadline is needed. With `enabled` false nothing is scheduled.
    pub fn poll(
        &mut self,
        enabled: bool,
        now: Instant,
        to_next_minute: impl FnOnce() -> Duration,
    ) -> (bool, Option<Instant>) {
        if !enabled {
            self.next = None;
            return (false, None);
        }
        let due = self.next.is_some_and(|t| now >= t);
        if due || self.next.is_none() {
            self.next = Some(now + to_next_minute());
        }
        (due, self.next)
    }
}

/// The host name up to its first dot; `None` when it is empty.
pub fn short_host(name: &str) -> Option<&str> {
    let short = name.trim().split('.').next().unwrap_or("");
    (!short.is_empty()).then_some(short)
}

#[cfg(target_os = "macos")]
fn read_hostname() -> Option<String> {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is valid for `buf.len()` bytes; gethostname writes at most
    // that many and the result is read only up to the first NUL.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
    if rc != 0 {
        return None;
    }
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8(buf[..len].to_vec()).ok()
}

#[cfg(not(target_os = "macos"))]
fn read_hostname() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
}

/// Short name of this machine for `%host`, read once per run.
pub fn hostname() -> Option<&'static str> {
    static HOST: OnceLock<Option<String>> = OnceLock::new();
    HOST.get_or_init(|| read_hostname().and_then(|n| short_host(&n).map(str::to_string)))
        .as_deref()
}

/// Remembers the `%git` branch of one pane's working directory so the disk is
/// read at most once per [`GIT_REFRESH`], not on every frame.
#[derive(Debug, Default)]
pub struct BranchCache {
    entry: Option<(BranchKey, Instant, Option<String>)>,
}

/// What a cached branch belongs to: the pane and the directory it reported.
pub type BranchKey = (usize, Option<String>);

impl BranchCache {
    /// The branch for `key`. `lookup` runs only when `key` differs from the
    /// cached one or the cached value is older than [`GIT_REFRESH`].
    pub fn get(
        &mut self,
        key: BranchKey,
        now: Instant,
        lookup: impl FnOnce() -> Option<String>,
    ) -> Option<&str> {
        let fresh = self.entry.as_ref().is_some_and(|(k, at, _)| {
            *k == key && now.saturating_duration_since(*at) < GIT_REFRESH
        });
        if !fresh {
            self.entry = Some((key, now, lookup()));
        }
        self.entry.as_ref().and_then(|(_, _, b)| b.as_deref())
    }
}

/// Replaces a leading `$HOME` prefix in `path` with `~`.
/// Returns `path` unchanged when `home` is empty or `path` does not start with it.
pub fn shorten_home(path: &str, home: &str) -> String {
    if !home.is_empty() && path.starts_with(home) {
        format!("~{}", &path[home.len()..])
    } else {
        path.to_string()
    }
}

/// Returns the pane OSC title to display in the status bar, or `None` when it
/// should be suppressed.
///
/// The title is suppressed when `pwd_in_right` is true and the title matches
/// the current working directory (which is already shown on the right side).
pub fn pane_title_for_display<'a>(
    pane_title: Option<&'a str>,
    pwd_in_right: bool,
    cwd: Option<&str>,
) -> Option<&'a str> {
    pane_title.filter(|t| !(pwd_in_right && cwd.is_some_and(|c| *t == c)))
}

#[cfg(test)]
#[path = "statusbar_test.rs"]
mod tests;
