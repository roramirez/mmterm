//! "New Window": another mmterm window, run as a separate process of the same
//! executable. `App` owns exactly one window, surface and `AppState`, so a
//! second window is a second instance; it is started with `--new-window`,
//! which gives it one new tab and keeps it out of session persistence.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::App;

/// The command-line flag a window opened by "New Window" is started with.
pub(crate) const FLAG: &str = "--new-window";

/// What to run to open a new window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpawnPlan {
    pub program: PathBuf,
    pub args: Vec<&'static str>,
    /// Directory to start the process in; `None` inherits this process's.
    pub cwd: Option<PathBuf>,
}

/// The arguments of the new window's process. Only the flag: the scope, the
/// startup window mode and `--debug` of this instance are deliberately not
/// passed on, so the new window starts from the plain defaults.
pub(crate) fn spawn_args() -> Vec<&'static str> {
    vec![FLAG]
}

/// Plan the process for a new window: this executable, started in the focused
/// pane's working directory when that is known and still exists.
pub(crate) fn spawn_plan(exe: &Path, pane_cwd: Option<PathBuf>) -> SpawnPlan {
    SpawnPlan {
        program: exe.to_path_buf(),
        args: spawn_args(),
        cwd: pane_cwd.filter(|dir| dir.is_dir()),
    }
}

/// The session scope a process runs with: a `--new-window` process has none,
/// even if `--scope` was also given, because it takes no part in sessions.
pub(crate) fn scope_for(new_window: bool, scope: Option<String>) -> Option<String> {
    if new_window { None } else { scope }
}

/// The working directory for a tab about to be created. `pane_cwd` (the
/// focused pane's directory) wins; the very first tab of a `--new-window`
/// process has no pane to inherit from and takes `initial` instead, once.
pub(crate) fn first_tab_cwd(
    pane_cwd: Option<PathBuf>,
    no_tabs_yet: bool,
    initial: &mut Option<PathBuf>,
) -> Option<PathBuf> {
    if !no_tabs_yet {
        return pane_cwd;
    }
    let initial = initial.take().filter(|dir| dir.is_dir());
    pane_cwd.or(initial)
}

fn spawn(plan: &SpawnPlan) -> std::io::Result<()> {
    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args).stdin(Stdio::null());
    if let Some(dir) = &plan.cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn()?;
    // Reap the child when it exits so it does not linger as a zombie while
    // this window stays open. The new window does not depend on this one.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

impl App {
    pub(crate) fn do_new_window(&mut self) {
        let pane_cwd = self
            .state
            .tabs
            .get(self.state.active_tab)
            .and_then(|t| t.panes.get(&t.active))
            .and_then(|e| e.pty.cwd());
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => {
                log::warn!("new window: cannot find the mmterm executable: {e}");
                return;
            }
        };
        let plan = spawn_plan(&exe, pane_cwd);
        if let Err(e) = spawn(&plan) {
            log::warn!("new window: cannot start {}: {e}", plan.program.display());
        }
    }
}

#[cfg(test)]
#[path = "new_window_test.rs"]
mod tests;
