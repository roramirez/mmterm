use super::*;

fn lines(items: &[&str]) -> Vec<String> {
    items.iter().map(|l| l.to_string()).collect()
}

fn stamp() -> String {
    let now = chrono::NaiveDate::from_ymd_opt(2027, 1, 2)
        .and_then(|d| d.and_hms_opt(3, 4, 5))
        .expect("valid date");
    export_stamp(now)
}

// ── naming and paths ──────────────────────────────────────────────────────────

#[test]
fn stamp_is_date_and_time_zero_padded() {
    assert_eq!(stamp(), "20270102T030405");
}

#[test]
fn file_name_carries_stamp_and_pane() {
    assert_eq!(
        export_file_name("20270102T030405", 7),
        "mmterm-scrollback-20270102T030405-pane7.txt"
    );
}

#[test]
fn file_names_sort_by_time() {
    let earlier = export_file_name("20270102T030405", 1);
    let later = export_file_name("20270102T030406", 1);
    assert!(earlier < later);
}

#[test]
fn save_path_uses_the_configured_log_dir() {
    assert_eq!(
        save_path("/var/logs/term", "20270102T030405", 3),
        PathBuf::from("/var/logs/term/mmterm-scrollback-20270102T030405-pane3.txt")
    );
}

#[test]
fn save_path_falls_back_to_the_default_log_dir() {
    let path = save_path("", "20270102T030405", 3);
    assert_eq!(
        path.parent(),
        Some(Path::new(&logging::resolve_log_dir("")))
    );
    assert!(path.parent().is_some_and(|d| d.ends_with(".mmterm")));
}

#[test]
fn temp_path_is_inside_the_temp_dir() {
    assert_eq!(
        temp_path(Path::new("/tmp/x"), "20270102T030405", 0),
        PathBuf::from("/tmp/x/mmterm-scrollback-20270102T030405-pane0.txt")
    );
}

// ── content ───────────────────────────────────────────────────────────────────

#[test]
fn text_ends_every_line_with_a_newline() {
    assert_eq!(export_text(&lines(&["one", "", "three"])), "one\n\nthree\n");
}

#[test]
fn no_lines_give_an_empty_file() {
    assert_eq!(export_text(&[]), "");
}

// ── editor command ────────────────────────────────────────────────────────────

#[test]
fn visual_wins_over_editor() {
    assert_eq!(
        editor_program(Some("nvim"), Some("nano")),
        Some("nvim".to_string())
    );
}

#[test]
fn editor_is_used_without_visual() {
    assert_eq!(editor_program(None, Some("nano")), Some("nano".to_string()));
}

#[test]
fn blank_visual_counts_as_unset() {
    assert_eq!(
        editor_program(Some("  "), Some(" vi ")),
        Some("vi".to_string())
    );
}

#[test]
fn no_editor_when_neither_is_set() {
    assert_eq!(editor_program(None, None), None);
    assert_eq!(editor_program(Some(""), Some("")), None);
}

#[test]
fn quoting_wraps_the_path_in_single_quotes() {
    assert_eq!(shell_quote(Path::new("/tmp/a b.txt")), "'/tmp/a b.txt'");
}

#[test]
fn quoting_escapes_single_quotes() {
    assert_eq!(shell_quote(Path::new("/tmp/it's")), r"'/tmp/it'\''s'");
}

#[test]
fn quoting_keeps_shell_metacharacters_literal() {
    assert_eq!(shell_quote(Path::new("/tmp/$(x);y")), "'/tmp/$(x);y'");
}

#[test]
fn editor_input_is_the_command_then_enter() {
    assert_eq!(
        editor_input("nvim", Path::new("/tmp/out.txt")),
        b"nvim '/tmp/out.txt'\r".to_vec()
    );
}

#[test]
fn editor_input_keeps_the_editor_arguments() {
    assert_eq!(
        editor_input("code -w", Path::new("/tmp/out.txt")),
        b"code -w '/tmp/out.txt'\r".to_vec()
    );
}

// ── writing ───────────────────────────────────────────────────────────────────

#[test]
fn write_creates_missing_directories_and_the_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("a/b/out.txt");
    write_atomic(&path, "hello\n").expect("write");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "hello\n");
}

#[test]
fn write_leaves_no_partial_file_behind() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("out.txt");
    write_atomic(&path, "hello\n").expect("write");
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .expect("read_dir")
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("out.txt")]);
}

#[test]
fn write_replaces_an_existing_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("out.txt");
    write_atomic(&path, "a long first version\n").expect("first write");
    write_atomic(&path, "second\n").expect("second write");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "second\n");
}

#[test]
fn write_fails_when_the_directory_cannot_be_created() {
    let dir = tempfile::tempdir().expect("tempdir");
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, "x").expect("write blocker");
    assert!(write_atomic(&blocker.join("out.txt"), "hello\n").is_err());
}

#[cfg(unix)]
#[test]
fn written_file_is_private_to_the_owner() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("out.txt");
    write_atomic(&path, "secret\n").expect("write");
    let mode = std::fs::metadata(&path)
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

// ── grid → file content ───────────────────────────────────────────────────────

fn make_grid(cols: usize, rows: usize) -> crate::terminal::grid::Grid {
    crate::terminal::grid::Grid::with_colors(
        cols,
        rows,
        crate::theme::default_theme().grid_colors(),
        1000,
    )
}

fn feed(grid: &mut crate::terminal::grid::Grid, text: &str) {
    crate::terminal::TerminalParser::new().process(text.as_bytes(), grid);
}

#[test]
fn export_holds_scrollback_then_the_screen() {
    let mut grid = make_grid(10, 2);
    feed(&mut grid, "one\r\ntwo\r\nthree\r\nfour");
    assert!(grid.scrollback_len() > 0);
    assert_eq!(
        export_text(&grid.scrollback_as_text()),
        "one\ntwo\nthree\nfour\n"
    );
}

#[test]
fn export_joins_a_wrapped_line() {
    let mut grid = make_grid(4, 3);
    feed(&mut grid, "abcdefghij\r\nend");
    assert_eq!(export_text(&grid.scrollback_as_text()), "abcdefghij\nend\n");
}
