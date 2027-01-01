//! When a restored pane's session command is typed into its shell.
//!
//! A command written to the PTY right after the pane is spawned reaches the
//! terminal before the shell has started: it is echoed above the prompt and
//! again by the shell's line editor, and anything the shell's startup files
//! read from standard input can swallow it. So the command is held back until
//! the shell is ready, and typed exactly once.

use std::time::{Duration, Instant};

use crate::terminal::grid::ShellState;

use super::command_input;

/// How long a restored pane waits for its shell to become ready before its
/// session command is typed anyway, so a shell that prints nothing still
/// gets it.
pub const COMMAND_READY_TIMEOUT: Duration = Duration::from_secs(2);

/// Why a held command was released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyBy {
    /// The shell reported that its prompt is waiting for input (OSC 133 B).
    Prompt,
    /// The shell printed something and uses no shell integration marks.
    Output,
    /// Nothing told us the shell is ready before the deadline.
    Timeout,
}

/// What to do with a held command right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandDecision {
    /// The shell is not ready yet: keep holding.
    Wait,
    /// Type the command now.
    Send(ReadyBy),
    /// The pane is gone: never type it.
    Discard,
}

/// A session command waiting for its pane's shell to be ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCommand {
    command: String,
    deadline: Instant,
    output_seen: bool,
    exited: bool,
}

impl PendingCommand {
    /// Holds `command` for a pane spawned at `now`.
    pub fn new(command: &str, now: Instant) -> Self {
        Self {
            command: command.to_string(),
            deadline: now + COMMAND_READY_TIMEOUT,
            output_seen: false,
            exited: false,
        }
    }

    /// The pane's shell wrote something to the terminal. Text put on the
    /// screen by the session restore itself must not be reported here.
    pub fn note_output(&mut self) {
        self.output_seen = true;
    }

    /// The pane's shell exited.
    pub fn note_exited(&mut self) {
        self.exited = true;
    }

    /// The instant after which the command is typed even if the shell never
    /// showed it is ready.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// Decides what to do at `now`, given the pane's shell integration state.
    ///
    /// - An exited pane never gets its command.
    /// - A prompt mark releases it at once.
    /// - Without any mark, the first output releases it.
    /// - With marks but no prompt yet (the shell is still starting up or
    ///   drawing its prompt) it keeps waiting for the prompt mark.
    /// - Past the deadline it is released whatever the shell did.
    pub fn decide(&self, shell: ShellState, now: Instant) -> CommandDecision {
        if self.exited {
            return CommandDecision::Discard;
        }
        if shell == ShellState::Prompt {
            return CommandDecision::Send(ReadyBy::Prompt);
        }
        if self.output_seen && shell == ShellState::Unknown {
            return CommandDecision::Send(ReadyBy::Output);
        }
        if now >= self.deadline {
            return CommandDecision::Send(ReadyBy::Timeout);
        }
        CommandDecision::Wait
    }
}

/// Resolves a pane's held command at `now`. Returns the bytes to type into
/// the shell when it is time, and empties `slot` whenever the command is
/// settled (typed or discarded), so it can never be typed twice.
pub fn take_ready(
    slot: &mut Option<PendingCommand>,
    shell: ShellState,
    now: Instant,
) -> Option<(Vec<u8>, ReadyBy)> {
    match slot.as_ref()?.decide(shell, now) {
        CommandDecision::Wait => None,
        CommandDecision::Discard => {
            *slot = None;
            None
        }
        CommandDecision::Send(by) => slot.take().map(|p| (command_input(&p.command), by)),
    }
}

/// The next instant the event loop must wake at: `default`, or the earliest
/// deadline of a held command when that comes first.
pub fn next_command_wakeup(
    deadlines: impl IntoIterator<Item = Instant>,
    default: Instant,
) -> Instant {
    deadlines.into_iter().fold(default, Instant::min)
}

#[cfg(test)]
#[path = "startup_test.rs"]
mod tests;
