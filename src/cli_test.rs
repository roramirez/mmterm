use super::*;
use std::path::PathBuf;

fn args(list: &[&str]) -> impl Iterator<Item = String> {
    list.iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .into_iter()
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// ── launch_from_args ─────────────────────────────────────────────────────────

#[test]
fn no_launch_options_is_a_plain_launch() {
    let launch = launch_from_args(args(&["mmterm", "--scope", "work", "--maximized"])).unwrap();
    assert_eq!(launch, LaunchOptions::default());
    assert!(!launch.is_one_off());
}

#[test]
fn working_directory_takes_the_next_argument() {
    let launch = launch_from_args(args(&["mmterm", "--working-directory", "/tmp"])).unwrap();
    assert_eq!(launch.working_directory, Some(PathBuf::from("/tmp")));
    assert!(launch.command.is_empty());
    assert!(launch.is_one_off());
}

#[test]
fn working_directory_equals_form() {
    let launch = launch_from_args(args(&["mmterm", "--working-directory=/srv/my dir"])).unwrap();
    assert_eq!(launch.working_directory, Some(PathBuf::from("/srv/my dir")));
}

#[test]
fn working_directory_without_a_value_is_an_error() {
    assert_eq!(
        launch_from_args(args(&["mmterm", "--working-directory"])),
        Err(UsageError::MissingDirectory)
    );
}

#[test]
fn working_directory_with_an_empty_value_is_an_error() {
    assert_eq!(
        launch_from_args(args(&["mmterm", "--working-directory="])),
        Err(UsageError::MissingDirectory)
    );
    assert_eq!(
        launch_from_args(args(&["mmterm", "--working-directory", ""])),
        Err(UsageError::MissingDirectory)
    );
}

#[test]
fn working_directory_followed_by_the_command_flag_has_no_value() {
    assert_eq!(
        launch_from_args(args(&["mmterm", "--working-directory", "-e", "top"])),
        Err(UsageError::MissingDirectory)
    );
}

#[test]
fn a_directory_named_like_the_command_flag_needs_the_equals_form() {
    let launch = launch_from_args(args(&["mmterm", "--working-directory=-e"])).unwrap();
    assert_eq!(launch.working_directory, Some(PathBuf::from("-e")));
    assert!(launch.command.is_empty());
}

#[test]
fn last_working_directory_wins() {
    let launch = launch_from_args(args(&[
        "mmterm",
        "--working-directory",
        "/a",
        "--working-directory=/b",
    ]))
    .unwrap();
    assert_eq!(launch.working_directory, Some(PathBuf::from("/b")));
}

#[test]
fn a_longer_option_with_the_same_prefix_is_not_the_working_directory() {
    let launch = launch_from_args(args(&["mmterm", "--working-directory-x=/a"])).unwrap();
    assert_eq!(launch.working_directory, None);
}

#[test]
fn command_takes_everything_after_the_flag() {
    let launch = launch_from_args(args(&["mmterm", "-e", "ssh", "-p", "2222", "host"])).unwrap();
    assert_eq!(launch.command, strings(&["ssh", "-p", "2222", "host"]));
    assert!(launch.is_one_off());
}

#[test]
fn command_keeps_arguments_that_look_like_mmterm_options() {
    let launch = launch_from_args(args(&[
        "mmterm",
        "-e",
        "tool",
        "--help",
        "--scope",
        "x",
        "--working-directory=/nope",
        "-e",
        "inner",
    ]))
    .unwrap();
    assert_eq!(
        launch.command,
        strings(&[
            "tool",
            "--help",
            "--scope",
            "x",
            "--working-directory=/nope",
            "-e",
            "inner"
        ])
    );
    assert_eq!(launch.working_directory, None);
}

#[test]
fn command_without_a_program_is_an_error() {
    assert_eq!(
        launch_from_args(args(&["mmterm", "-e"])),
        Err(UsageError::MissingCommand)
    );
    assert_eq!(
        launch_from_args(args(&["mmterm", "--working-directory", "/tmp", "-e"])),
        Err(UsageError::MissingCommand)
    );
}

#[test]
fn working_directory_and_command_combine() {
    let launch = launch_from_args(args(&[
        "mmterm",
        "--working-directory",
        "/tmp",
        "-e",
        "vim",
        "notes.txt",
    ]))
    .unwrap();
    assert_eq!(launch.working_directory, Some(PathBuf::from("/tmp")));
    assert_eq!(launch.command, strings(&["vim", "notes.txt"]));
}

#[test]
fn usage_errors_name_the_option() {
    assert!(
        UsageError::MissingDirectory
            .to_string()
            .contains("--working-directory")
    );
    assert!(UsageError::MissingCommand.to_string().contains("`-e`"));
}

// ── own_args: what the other option parsers may look at ──────────────────────

#[test]
fn own_args_stop_at_the_command_flag() {
    let own = own_args(args(&["mmterm", "--scope", "work", "-e", "ls", "-h"]));
    assert_eq!(own, strings(&["mmterm", "--scope", "work"]));
}

#[test]
fn own_args_without_a_command_are_all_the_args() {
    let own = own_args(args(&["mmterm", "--debug", "-s", "x"]));
    assert_eq!(own, strings(&["mmterm", "--debug", "-s", "x"]));
}

#[test]
fn scope_before_the_command_is_kept() {
    let all = ["mmterm", "--scope", "work", "-e", "htop"];
    assert_eq!(
        scope_from_args(own_args(args(&all)).into_iter()),
        Some("work".to_string())
    );
    assert_eq!(
        launch_from_args(args(&all)).unwrap().command,
        strings(&["htop"])
    );
}

#[test]
fn scope_equals_and_short_forms_combine_with_working_directory() {
    let all = ["mmterm", "--working-directory=/tmp", "-s", "work"];
    assert_eq!(
        scope_from_args(own_args(args(&all)).into_iter()),
        Some("work".to_string())
    );
    assert_eq!(
        launch_from_args(args(&all)).unwrap().working_directory,
        Some(PathBuf::from("/tmp"))
    );
}

#[test]
fn options_of_the_command_are_not_read_as_mmterm_options() {
    let all = [
        "mmterm",
        "-e",
        "ssh",
        "-s",
        "subsystem",
        "-h",
        "-V",
        "--debug",
        "--list-scopes",
        "--fullscreen",
        "--new-theme",
        "x",
    ];
    let own = || own_args(args(&all)).into_iter();
    assert_eq!(scope_from_args(own()), None);
    assert!(!help_requested(own()));
    assert!(!version_requested(own()));
    assert!(!list_scopes_requested(own()));
    assert_eq!(startup_window_mode(own()), None);
    assert_eq!(new_theme_from_args(own()), None);
    assert_eq!(debug_log_path(own()), None);
}

// ── resolve_working_directory ────────────────────────────────────────────────

#[test]
fn an_existing_directory_resolves_to_an_absolute_path() {
    let dir = tempfile::tempdir().unwrap();
    let resolved = resolve_working_directory(dir.path()).unwrap();
    assert!(resolved.is_absolute());
    assert!(resolved.is_dir());
}

#[test]
fn a_missing_directory_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    assert_eq!(
        resolve_working_directory(&missing),
        Err("no such directory".to_string())
    );
}

#[test]
fn a_file_is_not_a_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file.txt");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(
        resolve_working_directory(&file),
        Err("not a directory".to_string())
    );
}

// ── help ─────────────────────────────────────────────────────────────────────

#[test]
fn help_documents_the_launch_options() {
    let text = help_text();
    assert!(text.contains("--working-directory <dir>"), "{text}");
    assert!(text.contains("--working-directory=<dir>"), "{text}");
    assert!(text.contains("-e <command> [args...]"), "{text}");
    assert!(text.contains("neither restored nor"), "{text}");
    // The options that were already there are still listed.
    for flag in [
        "--version",
        "--scope <name>",
        "--list-scopes",
        "--fullscreen",
    ] {
        assert!(text.contains(flag), "{flag} missing");
    }
}
