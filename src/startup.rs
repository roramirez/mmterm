//! Fatal errors that end the process before (or instead of) a usable window.
//!
//! Everything here is pure so it can be tested without a window system: the
//! caller builds a [`FatalError`], `main` reports it once and turns it into the
//! process exit status.

use std::fmt;

/// Exit status of a run that ended with a [`FatalError`].
pub(crate) const EXIT_FAILURE: u8 = 1;

/// A failure mmterm cannot recover from. The payload is the underlying cause,
/// already rendered to text (the window-system error types are not `Clone` and
/// differ per platform).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FatalError {
    /// The winit event loop could not be built (no display server, …).
    EventLoop(String),
    /// The window could not be created.
    Window(String),
    /// The software surface the frames are drawn into could not be created.
    Surface(String),
    /// No pane could be spawned, so there is no terminal to show.
    NoShell,
    /// The event loop stopped with an error while running.
    Run(String),
    /// The command line cannot be acted on (an option without its value).
    Usage(String),
    /// `--working-directory` names something a pane cannot start in.
    WorkingDirectory { dir: String, cause: String },
    /// The program given to `-e` could not be started.
    Command(String),
}

impl FatalError {
    pub(crate) fn event_loop(cause: impl fmt::Display) -> Self {
        Self::EventLoop(cause.to_string())
    }

    pub(crate) fn window(cause: impl fmt::Display) -> Self {
        Self::Window(cause.to_string())
    }

    pub(crate) fn surface(cause: impl fmt::Display) -> Self {
        Self::Surface(cause.to_string())
    }

    pub(crate) fn run(cause: impl fmt::Display) -> Self {
        Self::Run(cause.to_string())
    }

    pub(crate) fn usage(cause: impl fmt::Display) -> Self {
        Self::Usage(cause.to_string())
    }

    pub(crate) fn working_directory(dir: &std::path::Path, cause: impl fmt::Display) -> Self {
        Self::WorkingDirectory {
            dir: dir.display().to_string(),
            cause: cause.to_string(),
        }
    }

    /// Process exit status for this error; never zero.
    pub(crate) fn exit_code(&self) -> u8 {
        EXIT_FAILURE
    }
}

impl fmt::Display for FatalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(cause) => write!(f, "could not start the event loop: {cause}"),
            Self::Window(cause) => write!(f, "could not create the window: {cause}"),
            Self::Surface(cause) => write!(f, "could not create the drawing surface: {cause}"),
            Self::NoShell => write!(
                f,
                "no shell could be spawned — check your `shell` setting or $SHELL"
            ),
            Self::Run(cause) => write!(f, "the event loop failed: {cause}"),
            Self::Usage(cause) => write!(f, "{cause} — see `mmterm --help`"),
            Self::WorkingDirectory { dir, cause } => {
                write!(f, "cannot use working directory `{dir}`: {cause}")
            }
            Self::Command(program) => write!(
                f,
                "could not run `{program}` — check the command given to `-e`"
            ),
        }
    }
}

/// Why startup ended with no pane: the `-e` program when one was asked for,
/// the shell otherwise.
pub(crate) fn no_pane_error(program: Option<&str>) -> FatalError {
    match program {
        Some(program) => FatalError::Command(program.to_string()),
        None => FatalError::NoShell,
    }
}

/// The line printed to stderr for `err`.
pub(crate) fn stderr_line(err: &FatalError) -> String {
    format!("mmterm: {err}")
}

/// Exit status for a finished run: zero on success, the error's code otherwise.
pub(crate) fn exit_status(result: &Result<(), FatalError>) -> u8 {
    match result {
        Ok(()) => 0,
        Err(err) => err.exit_code(),
    }
}

/// Reports `err` once on stderr, and in the debug log file when there is one.
///
/// The logger already writes errors to stderr at the default level, so the
/// plain `mmterm: …` line is only printed when logging would hide the error
/// (`RUST_LOG=off`) — never both.
pub(crate) fn report(err: &FatalError) {
    if log::log_enabled!(log::Level::Error) {
        log::error!("{err}; exiting");
    } else {
        eprintln!("{}", stderr_line(err));
    }
}

#[cfg(test)]
#[path = "startup_test.rs"]
mod tests;
