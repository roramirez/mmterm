use super::*;

fn all_errors() -> Vec<FatalError> {
    vec![
        FatalError::event_loop("no display"),
        FatalError::window("os error 5"),
        FatalError::surface("unsupported platform"),
        FatalError::NoShell,
        FatalError::run("exit failure"),
        FatalError::usage("`-e` needs a command to run"),
        FatalError::working_directory(std::path::Path::new("/nope"), "no such directory"),
        FatalError::Command("nope".to_string()),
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

#[test]
fn usage_error_points_at_help() {
    assert_eq!(
        FatalError::usage("`-e` needs a command to run").to_string(),
        "`-e` needs a command to run — see `mmterm --help`"
    );
}

#[test]
fn working_directory_error_names_the_directory_and_the_cause() {
    let err = FatalError::working_directory(std::path::Path::new("/no/such"), "no such directory");
    assert_eq!(
        err.to_string(),
        "cannot use working directory `/no/such`: no such directory"
    );
}

#[test]
fn command_error_names_the_program() {
    let msg = FatalError::Command("nope".to_string()).to_string();
    assert!(msg.contains("`nope`"), "{msg}");
    assert!(msg.contains("`-e`"), "{msg}");
}

#[test]
fn no_pane_error_blames_the_command_when_one_was_given() {
    assert_eq!(
        no_pane_error(Some("htop")),
        FatalError::Command("htop".to_string())
    );
    assert_eq!(no_pane_error(None), FatalError::NoShell);
}

#[test]
fn every_error_is_a_single_line() {
    for err in all_errors() {
        assert!(!stderr_line(&err).contains('\n'), "{err:?}");
    }
}
