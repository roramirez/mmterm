use super::*;

fn existing_dir() -> PathBuf {
    std::env::temp_dir()
}

fn missing_dir() -> PathBuf {
    std::env::temp_dir().join("mmterm-new-window-test-no-such-dir")
}

// ── spawn arguments ───────────────────────────────────────────────────────────

#[test]
fn new_window_is_started_with_only_the_flag() {
    assert_eq!(spawn_args(), vec!["--new-window"]);
}

#[test]
fn spawn_args_never_carry_a_scope_or_window_mode() {
    for arg in spawn_args() {
        assert!(!arg.starts_with("--scope"), "{arg}");
        assert_ne!(arg, "-s");
        assert_ne!(arg, "--maximized");
        assert_ne!(arg, "--fullscreen");
        assert_ne!(arg, "--debug");
    }
}

#[test]
fn the_flag_is_what_the_command_line_parser_recognises() {
    let args =
        std::iter::once("mmterm".to_string()).chain(spawn_args().into_iter().map(str::to_string));
    assert!(crate::new_window_requested(args));
}

// ── spawn plan ────────────────────────────────────────────────────────────────

#[test]
fn plan_runs_the_given_executable() {
    let plan = spawn_plan(Path::new("/opt/mmterm/bin/mmterm"), None);
    assert_eq!(plan.program, PathBuf::from("/opt/mmterm/bin/mmterm"));
    assert_eq!(plan.args, spawn_args());
}

#[test]
fn plan_starts_in_the_pane_directory_when_it_exists() {
    let plan = spawn_plan(Path::new("mmterm"), Some(existing_dir()));
    assert_eq!(plan.cwd, Some(existing_dir()));
}

#[test]
fn plan_without_a_pane_directory_inherits_the_current_one() {
    let plan = spawn_plan(Path::new("mmterm"), None);
    assert_eq!(plan.cwd, None);
}

#[test]
fn plan_ignores_a_pane_directory_that_no_longer_exists() {
    // Starting a process in a missing directory fails; inherit instead.
    let plan = spawn_plan(Path::new("mmterm"), Some(missing_dir()));
    assert_eq!(plan.cwd, None);
}

// ── scope ─────────────────────────────────────────────────────────────────────

#[test]
fn a_new_window_has_no_scope_even_when_one_is_given() {
    assert_eq!(scope_for(true, Some("work".into())), None);
    assert_eq!(scope_for(true, None), None);
}

#[test]
fn a_normal_start_keeps_its_scope() {
    assert_eq!(scope_for(false, Some("work".into())), Some("work".into()));
    assert_eq!(scope_for(false, None), None);
}

// ── first tab directory ───────────────────────────────────────────────────────

#[test]
fn first_tab_of_a_new_window_opens_in_the_start_directory() {
    let mut initial = Some(existing_dir());
    assert_eq!(
        first_tab_cwd(None, true, &mut initial),
        Some(existing_dir())
    );
    assert_eq!(initial, None, "the start directory is used once");
}

#[test]
fn first_tab_of_a_normal_start_has_no_directory_override() {
    let mut initial = None;
    assert_eq!(first_tab_cwd(None, true, &mut initial), None);
}

#[test]
fn later_tabs_follow_the_focused_pane_not_the_start_directory() {
    let mut initial = Some(existing_dir());
    let pane = PathBuf::from("/some/pane/dir");
    assert_eq!(
        first_tab_cwd(Some(pane.clone()), false, &mut initial),
        Some(pane)
    );
    assert_eq!(first_tab_cwd(None, false, &mut initial), None);
    assert_eq!(initial, Some(existing_dir()), "left for the first tab");
}

#[test]
fn a_missing_start_directory_is_dropped() {
    let mut initial = Some(missing_dir());
    assert_eq!(first_tab_cwd(None, true, &mut initial), None);
    assert_eq!(initial, None);
}
