use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// ── decide ───────────────────────────────────────────────────────────────────

#[test]
fn waits_while_the_shell_is_silent() {
    let t0 = Instant::now();
    let p = PendingCommand::new("nvim .", t0);
    assert_eq!(p.decide(ShellState::Unknown, t0), CommandDecision::Wait);
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT - ms(1)),
        CommandDecision::Wait
    );
}

#[test]
fn first_output_releases_the_command() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("nvim .", t0);
    p.note_output();
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + ms(40)),
        CommandDecision::Send(ReadyBy::Output)
    );
}

#[test]
fn timeout_releases_the_command_of_a_silent_shell() {
    let t0 = Instant::now();
    let p = PendingCommand::new("nvim .", t0);
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT),
        CommandDecision::Send(ReadyBy::Timeout)
    );
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT + ms(500)),
        CommandDecision::Send(ReadyBy::Timeout)
    );
}

#[test]
fn deadline_is_the_timeout_after_the_spawn() {
    let t0 = Instant::now();
    assert_eq!(
        PendingCommand::new("ls", t0).deadline(),
        t0 + COMMAND_READY_TIMEOUT
    );
}

#[test]
fn prompt_mark_releases_the_command() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("nvim .", t0);
    p.note_output();
    assert_eq!(
        p.decide(ShellState::Prompt, t0 + ms(40)),
        CommandDecision::Send(ReadyBy::Prompt)
    );
}

#[test]
fn shell_with_marks_waits_for_its_prompt() {
    // Output arrived, but the marks say the prompt is not ready for input yet.
    let t0 = Instant::now();
    let mut p = PendingCommand::new("nvim .", t0);
    p.note_output();
    for state in [
        ShellState::PromptStart,
        ShellState::Running,
        ShellState::Finished,
    ] {
        assert_eq!(
            p.decide(state, t0 + ms(40)),
            CommandDecision::Wait,
            "{state:?}"
        );
    }
}

#[test]
fn shell_with_marks_still_times_out() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("nvim .", t0);
    p.note_output();
    assert_eq!(
        p.decide(ShellState::PromptStart, t0 + COMMAND_READY_TIMEOUT),
        CommandDecision::Send(ReadyBy::Timeout)
    );
}

#[test]
fn exited_pane_never_gets_its_command() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("nvim .", t0);
    p.note_exited();
    assert_eq!(p.decide(ShellState::Unknown, t0), CommandDecision::Discard);
    // Not even when it printed something first, showed a prompt or timed out.
    p.note_output();
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + ms(10)),
        CommandDecision::Discard
    );
    assert_eq!(
        p.decide(ShellState::Prompt, t0 + ms(10)),
        CommandDecision::Discard
    );
    assert_eq!(
        p.decide(ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT * 2),
        CommandDecision::Discard
    );
}

// ── take_ready ───────────────────────────────────────────────────────────────

#[test]
fn take_ready_keeps_a_waiting_command() {
    let t0 = Instant::now();
    let mut slot = Some(PendingCommand::new("nvim .", t0));
    assert_eq!(take_ready(&mut slot, ShellState::Unknown, t0 + ms(5)), None);
    assert!(slot.is_some());
}

#[test]
fn take_ready_types_the_command_followed_by_enter() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("cargo watch -x test", t0);
    p.note_output();
    let mut slot = Some(p);
    assert_eq!(
        take_ready(&mut slot, ShellState::Unknown, t0 + ms(5)),
        Some((b"cargo watch -x test\r".to_vec(), ReadyBy::Output))
    );
}

#[test]
fn take_ready_sends_exactly_once() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("ls", t0);
    p.note_output();
    let mut slot = Some(p);
    assert!(take_ready(&mut slot, ShellState::Unknown, t0 + ms(5)).is_some());
    assert_eq!(slot, None);
    // More output, a prompt, the deadline: nothing is typed again.
    assert_eq!(take_ready(&mut slot, ShellState::Unknown, t0 + ms(6)), None);
    assert_eq!(take_ready(&mut slot, ShellState::Prompt, t0 + ms(7)), None);
    assert_eq!(
        take_ready(
            &mut slot,
            ShellState::Unknown,
            t0 + COMMAND_READY_TIMEOUT * 2
        ),
        None
    );
}

#[test]
fn take_ready_sends_on_timeout() {
    let t0 = Instant::now();
    let mut slot = Some(PendingCommand::new("ls", t0));
    assert_eq!(
        take_ready(&mut slot, ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT),
        Some((b"ls\r".to_vec(), ReadyBy::Timeout))
    );
    assert_eq!(slot, None);
}

#[test]
fn take_ready_drops_the_command_of_an_exited_pane() {
    let t0 = Instant::now();
    let mut p = PendingCommand::new("ls", t0);
    p.note_exited();
    let mut slot = Some(p);
    assert_eq!(take_ready(&mut slot, ShellState::Unknown, t0), None);
    assert_eq!(slot, None);
    // Gone for good: the deadline does not bring it back.
    assert_eq!(
        take_ready(&mut slot, ShellState::Unknown, t0 + COMMAND_READY_TIMEOUT),
        None
    );
}

#[test]
fn take_ready_on_an_empty_slot_is_a_no_op() {
    let mut slot = None;
    assert_eq!(
        take_ready(&mut slot, ShellState::Prompt, Instant::now()),
        None
    );
    assert_eq!(slot, None);
}

// ── next_command_wakeup ──────────────────────────────────────────────────────

#[test]
fn wakeup_is_the_default_without_held_commands() {
    let default = Instant::now() + ms(500);
    assert_eq!(next_command_wakeup([], default), default);
}

#[test]
fn wakeup_is_the_earliest_deadline_before_the_default() {
    let t0 = Instant::now();
    let default = t0 + ms(500);
    assert_eq!(
        next_command_wakeup([t0 + ms(300), t0 + ms(100), t0 + ms(900)], default),
        t0 + ms(100)
    );
}

#[test]
fn wakeup_ignores_deadlines_after_the_default() {
    let t0 = Instant::now();
    let default = t0 + ms(500);
    assert_eq!(next_command_wakeup([t0 + ms(2000)], default), default);
}
