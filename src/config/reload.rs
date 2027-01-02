//! Picks up edits made to `config.toml` outside mmterm.
//!
//! There is no file watcher: the event loop already wakes up periodically for
//! the cursor blink, so `ConfigWatch::poll` stats the file at most once per
//! `POLL_INTERVAL` and hands back a new `Config` when the file really changed.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::Config;

/// Minimum time between two `stat` calls on the config file.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Identity of one version of the file on disk. The length is part of it so
/// that two writes within the filesystem's mtime granularity still differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub modified: SystemTime,
    pub len: u64,
}

impl FileStamp {
    /// `None` when the file does not exist or cannot be inspected.
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok()?,
            len: meta.len(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadDecision {
    /// Nothing new on disk (or the file is gone): do nothing.
    Unchanged,
    /// The file is the one mmterm wrote itself: remember it, do not reload.
    OwnWrite,
    /// The file changed but the config panel is open: look again later.
    Deferred,
    /// The file changed outside mmterm: read and apply it.
    Reload,
}

/// Decide what to do with the config file given the stamp last dealt with
/// (`last_seen`), the stamp on disk now (`current`), the stamp left by
/// mmterm's own last write (`own_write`) and whether the config panel is open.
pub fn reload_decision(
    last_seen: Option<FileStamp>,
    current: Option<FileStamp>,
    own_write: Option<FileStamp>,
    panel_open: bool,
) -> ReloadDecision {
    let Some(current) = current else {
        // A missing file never resets the running config.
        return ReloadDecision::Unchanged;
    };
    if last_seen == Some(current) {
        ReloadDecision::Unchanged
    } else if own_write == Some(current) {
        ReloadDecision::OwnWrite
    } else if panel_open {
        ReloadDecision::Deferred
    } else {
        ReloadDecision::Reload
    }
}

/// Polling state for one config file.
#[derive(Debug)]
pub struct ConfigWatch {
    path: PathBuf,
    last_seen: Option<FileStamp>,
    own_write: Option<FileStamp>,
    last_poll: Instant,
}

impl ConfigWatch {
    /// Start watching `path`; whatever is on disk now counts as already seen.
    pub fn new(path: PathBuf, now: Instant) -> Self {
        let last_seen = FileStamp::of(&path);
        Self {
            path,
            last_seen,
            own_write: None,
            last_poll: now,
        }
    }

    /// Call right after mmterm itself wrote the file, so that write is not
    /// mistaken for an external edit.
    pub fn note_own_write(&mut self) {
        self.own_write = FileStamp::of(&self.path);
    }

    /// When the next `poll` will actually look at the file.
    pub fn next_poll(&self) -> Instant {
        self.last_poll + POLL_INTERVAL
    }

    /// Returns the config to apply when the file was edited outside mmterm and
    /// differs from `current`. `keep_theme` (the scope's theme, when running
    /// with `--scope`) replaces the file's theme name: a scope's theme is
    /// independent of the global file.
    ///
    /// A file that does not parse yields `None` and a warning — once per
    /// broken version, not on every poll.
    pub fn poll(
        &mut self,
        now: Instant,
        panel_open: bool,
        current: &Config,
        keep_theme: Option<&str>,
    ) -> Option<Config> {
        if now.saturating_duration_since(self.last_poll) < POLL_INTERVAL {
            return None;
        }
        self.last_poll = now;
        let stamp = FileStamp::of(&self.path);
        match reload_decision(self.last_seen, stamp, self.own_write, panel_open) {
            ReloadDecision::Unchanged | ReloadDecision::Deferred => None,
            ReloadDecision::OwnWrite => {
                self.last_seen = stamp;
                None
            }
            ReloadDecision::Reload => {
                self.last_seen = stamp;
                let mut cfg = match read_config(&self.path) {
                    Ok(cfg) => cfg,
                    Err(e) => {
                        log::warn!(
                            "config reload: {} is not valid ({e}) — keeping the current configuration",
                            self.path.display()
                        );
                        return None;
                    }
                };
                if let Some(theme) = keep_theme {
                    cfg.theme.name = theme.to_string();
                }
                (cfg != *current).then_some(cfg)
            }
        }
    }
}

/// Read and parse a config file; the error is a human-readable reason.
pub fn read_config(path: &Path) -> Result<Config, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    Config::parse(&raw).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "reload_test.rs"]
mod tests;
