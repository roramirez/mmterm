use super::*;

/// Feature on with a 5 s threshold, command in a background tab of a focused
/// window: the case that notifies. Tests flip one field at a time.
fn ctx() -> NotifyContext {
    NotifyContext {
        threshold_secs: 5,
        shell_integration: true,
        desktop_notifications: true,
        tab_active: false,
        window_focused: true,
    }
}

fn secs(n: u64) -> Option<Duration> {
    Some(Duration::from_secs(n))
}

#[test]
fn notifies_for_a_long_command_in_a_background_tab() {
    assert!(should_notify_command(ctx(), secs(6)));
}

#[test]
fn threshold_is_inclusive() {
    assert!(should_notify_command(ctx(), secs(5)));
    assert!(!should_notify_command(
        ctx(),
        Some(Duration::from_millis(4999))
    ));
    assert!(!should_notify_command(ctx(), secs(0)));
}

#[test]
fn zero_threshold_turns_it_off() {
    let c = NotifyContext {
        threshold_secs: 0,
        ..ctx()
    };
    assert!(!should_notify_command(c, secs(0)));
    assert!(!should_notify_command(c, secs(3600)));
}

#[test]
fn needs_shell_integration_and_desktop_notifications() {
    let no_shell = NotifyContext {
        shell_integration: false,
        ..ctx()
    };
    assert!(!should_notify_command(no_shell, secs(60)));
    let no_notif = NotifyContext {
        desktop_notifications: false,
        ..ctx()
    };
    assert!(!should_notify_command(no_notif, secs(60)));
}

#[test]
fn never_notifies_for_the_active_tab_of_a_focused_window() {
    let c = NotifyContext {
        tab_active: true,
        window_focused: true,
        ..ctx()
    };
    assert!(!should_notify_command(c, secs(3600)));
}

#[test]
fn notifies_for_the_active_tab_when_the_window_lost_focus() {
    let c = NotifyContext {
        tab_active: true,
        window_focused: false,
        ..ctx()
    };
    assert!(should_notify_command(c, secs(6)));
}

#[test]
fn notifies_for_a_background_tab_of_an_unfocused_window() {
    let c = NotifyContext {
        tab_active: false,
        window_focused: false,
        ..ctx()
    };
    assert!(should_notify_command(c, secs(6)));
}

#[test]
fn unknown_duration_never_notifies() {
    assert!(!should_notify_command(ctx(), None));
}

#[test]
fn format_duration_seconds() {
    assert_eq!(format_duration(Duration::ZERO), "0s");
    assert_eq!(format_duration(Duration::from_millis(900)), "0s");
    assert_eq!(format_duration(Duration::from_secs(42)), "42s");
    assert_eq!(format_duration(Duration::from_secs(59)), "59s");
}

#[test]
fn format_duration_minutes() {
    assert_eq!(format_duration(Duration::from_secs(60)), "1m 00s");
    assert_eq!(format_duration(Duration::from_secs(192)), "3m 12s");
    assert_eq!(format_duration(Duration::from_secs(3599)), "59m 59s");
}

#[test]
fn format_duration_hours() {
    assert_eq!(format_duration(Duration::from_secs(3600)), "1h 00m");
    assert_eq!(format_duration(Duration::from_secs(3900 + 59)), "1h 05m");
    assert_eq!(format_duration(Duration::from_secs(26 * 3600)), "26h 00m");
}

#[test]
fn notification_for_a_successful_command() {
    let (title, body) = command_notification(0, 1, None, Duration::from_secs(42));
    assert_eq!(title, "Command finished");
    assert_eq!(body, "Tab 2: took 42s");
}

#[test]
fn notification_for_a_failed_command_names_the_exit_code() {
    let (title, body) = command_notification(2, 0, Some("build"), Duration::from_secs(192));
    assert_eq!(title, "Command failed (exit 2)");
    assert_eq!(body, "Tab 1 (build): took 3m 12s");
}

#[test]
fn notification_ignores_a_blank_tab_name() {
    let (_, body) = command_notification(0, 2, Some("  "), Duration::from_secs(7));
    assert_eq!(body, "Tab 3: took 7s");
}

#[test]
fn finished_command_notification_when_out_of_sight() {
    let got = finished_command_notification(ctx(), 2, 1, Some("build"), secs(192));
    assert_eq!(
        got,
        Some((
            "Command failed (exit 2)".to_string(),
            "Tab 2 (build): took 3m 12s".to_string()
        ))
    );
    let ok = finished_command_notification(ctx(), 0, 0, None, secs(5));
    assert_eq!(
        ok,
        Some(("Command finished".to_string(), "Tab 1: took 5s".to_string()))
    );
}

#[test]
fn finished_command_notification_stays_silent() {
    // Too short.
    assert_eq!(
        finished_command_notification(ctx(), 1, 0, None, secs(4)),
        None
    );
    // Start never seen.
    assert_eq!(finished_command_notification(ctx(), 1, 0, None, None), None);
    // In front of the user.
    let looking = NotifyContext {
        tab_active: true,
        ..ctx()
    };
    assert_eq!(
        finished_command_notification(looking, 1, 0, None, secs(600)),
        None
    );
}
