use super::*;

fn all_errors() -> Vec<FatalError> {
    vec![
        FatalError::event_loop("no display"),
        FatalError::window("os error 5"),
        FatalError::surface("unsupported platform"),
        FatalError::NoShell,
        FatalError::run("exit failure"),
    ]
}

#[test]
fn every_error_exits_non_zero() {
    for err in all_errors() {
        assert_ne!(err.exit_code(), 0, "{err:?}");
        assert_eq!(exit_status(&Err(err)), EXIT_FAILURE);
    }
}

#[test]
fn successful_run_exits_zero() {
    assert_eq!(exit_status(&Ok(())), 0);
}

#[test]
fn window_error_names_the_step_and_the_cause() {
    let err = FatalError::window("failed to open connection to the display");
    assert_eq!(
        err.to_string(),
        "could not create the window: failed to open connection to the display"
    );
}

#[test]
fn event_loop_and_surface_and_run_errors_keep_their_cause() {
    assert_eq!(
        FatalError::event_loop("no display").to_string(),
        "could not start the event loop: no display"
    );
    assert_eq!(
        FatalError::surface("unsupported platform").to_string(),
        "could not create the drawing surface: unsupported platform"
    );
    assert_eq!(
        FatalError::run("exit failure").to_string(),
        "the event loop failed: exit failure"
    );
}

#[test]
fn no_shell_error_points_at_the_shell_setting() {
    let msg = FatalError::NoShell.to_string();
    assert!(msg.contains("no shell could be spawned"), "{msg}");
    assert!(msg.contains("`shell`"), "{msg}");
    assert!(msg.contains("$SHELL"), "{msg}");
}

#[test]
fn stderr_line_is_prefixed_with_the_program_name_and_is_one_line() {
    for err in all_errors() {
        let line = stderr_line(&err);
        assert!(line.starts_with("mmterm: "), "{line}");
        assert!(!line.contains('\n'), "{line}");
    }
}

#[test]
fn constructors_accept_any_display_cause() {
    let io = std::io::Error::other("boom");
    assert_eq!(FatalError::window(&io), FatalError::Window("boom".into()));
    assert_eq!(
        FatalError::event_loop(42),
        FatalError::EventLoop("42".into())
    );
}

#[test]
fn different_steps_are_different_errors() {
    assert_ne!(FatalError::window("x"), FatalError::surface("x"));
    assert_ne!(FatalError::event_loop("x"), FatalError::run("x"));
}
