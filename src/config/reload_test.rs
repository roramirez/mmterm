use super::*;
use std::time::UNIX_EPOCH;

fn stamp(secs: u64, len: u64) -> FileStamp {
    FileStamp {
        modified: UNIX_EPOCH + Duration::from_secs(secs),
        len,
    }
}

/// A config file in a fresh temp dir plus a watcher that has already seen it.
fn watched(initial: &Config) -> (tempfile::TempDir, PathBuf, ConfigWatch, Instant) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    write(&path, &toml::to_string_pretty(initial).unwrap());
    let t0 = Instant::now();
    let watch = ConfigWatch::new(path.clone(), t0);
    (dir, path, watch, t0)
}

fn write(path: &Path, content: &str) {
    std::fs::write(path, content).unwrap();
}

/// Serialize `cfg` with a trailing comment so the file length always differs
/// from the previous version, whatever the filesystem's mtime granularity.
fn toml_with_marker(cfg: &Config, marker: &str) -> String {
    format!("{}\n# {marker}\n", toml::to_string_pretty(cfg).unwrap())
}

// ── reload_decision ──────────────────────────────────────────────────────────

#[test]
fn decision_unchanged_when_stamp_matches_last_seen() {
    let s = Some(stamp(10, 100));
    assert_eq!(
        reload_decision(s, s, None, false),
        ReloadDecision::Unchanged
    );
}

#[test]
fn decision_reload_when_mtime_changes() {
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), Some(stamp(11, 100)), None, false),
        ReloadDecision::Reload
    );
}

#[test]
fn decision_reload_when_only_length_changes() {
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), Some(stamp(10, 101)), None, false),
        ReloadDecision::Reload
    );
}

#[test]
fn decision_reload_when_file_appears() {
    assert_eq!(
        reload_decision(None, Some(stamp(10, 100)), None, false),
        ReloadDecision::Reload
    );
}

#[test]
fn decision_unchanged_when_file_is_missing() {
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), None, None, false),
        ReloadDecision::Unchanged
    );
    assert_eq!(
        reload_decision(None, None, None, false),
        ReloadDecision::Unchanged
    );
}

#[test]
fn decision_own_write_is_not_reloaded() {
    let own = Some(stamp(11, 120));
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), own, own, false),
        ReloadDecision::OwnWrite
    );
}

#[test]
fn decision_own_write_is_ignored_even_with_panel_open() {
    let own = Some(stamp(11, 120));
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), own, own, true),
        ReloadDecision::OwnWrite
    );
}

#[test]
fn decision_edit_after_own_write_reloads() {
    assert_eq!(
        reload_decision(
            Some(stamp(11, 120)),
            Some(stamp(12, 120)),
            Some(stamp(11, 120)),
            false
        ),
        ReloadDecision::Reload
    );
}

#[test]
fn decision_deferred_while_panel_open() {
    assert_eq!(
        reload_decision(Some(stamp(10, 100)), Some(stamp(11, 100)), None, true),
        ReloadDecision::Deferred
    );
}

#[test]
fn decision_unchanged_with_panel_open_and_no_edit() {
    let s = Some(stamp(10, 100));
    assert_eq!(reload_decision(s, s, None, true), ReloadDecision::Unchanged);
}

// ── ConfigWatch::poll ────────────────────────────────────────────────────────

#[test]
fn poll_returns_nothing_when_file_untouched() {
    let current = Config::default();
    let (_dir, _path, mut watch, t0) = watched(&current);
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
}

#[test]
fn poll_returns_edited_config() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let mut edited = current.clone();
    edited.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&edited, "edit"));

    let got = watch.poll(t0 + POLL_INTERVAL, false, &current, None);
    assert_eq!(got, Some(edited));
}

#[test]
fn poll_is_rate_limited_to_the_interval() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let mut edited = current.clone();
    edited.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&edited, "edit"));

    // Too soon: the file is not even looked at.
    let early = t0 + POLL_INTERVAL - Duration::from_millis(1);
    assert_eq!(watch.poll(early, false, &current, None), None);
    assert_eq!(watch.next_poll(), t0 + POLL_INTERVAL);
    // On time: the edit is picked up and the next check moves a full interval on.
    let due = t0 + POLL_INTERVAL;
    assert!(watch.poll(due, false, &current, None).is_some());
    assert_eq!(watch.next_poll(), due + POLL_INTERVAL);
}

#[test]
fn poll_reports_an_edit_only_once() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let mut edited = current.clone();
    edited.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&edited, "edit"));

    assert!(
        watch
            .poll(t0 + POLL_INTERVAL, false, &current, None)
            .is_some()
    );
    // Even if the caller had not applied it, the same file version is not
    // offered again: no reload loop.
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 2, false, &current, None),
        None
    );
}

#[test]
fn poll_invalid_file_keeps_config_and_recovers_when_fixed() {
    let current = Config::default();
    let before = current.clone();
    let (_dir, path, mut watch, t0) = watched(&current);

    write(&path, "[window\ncursor_blink_ms = = nope");
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
    // Nothing to apply, so the running config is exactly what it was.
    assert_eq!(current, before);
    // The broken version is not retried (and not warned about) on every poll.
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 2, false, &current, None),
        None
    );

    let mut fixed = current.clone();
    fixed.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&fixed, "fixed"));
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 3, false, &current, None),
        Some(fixed)
    );
}

#[test]
fn poll_wrong_type_keeps_config() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let broken = toml::to_string_pretty(&current)
        .unwrap()
        .replace("cursor_blink_ms = 500", "cursor_blink_ms = \"fast\"");
    assert_ne!(broken, toml::to_string_pretty(&current).unwrap());
    write(&path, &broken);
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
}

#[test]
fn poll_deleted_file_keeps_config() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
}

#[test]
fn poll_ignores_own_write() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    // mmterm saves a config that differs from the one the caller passes as
    // current (as the scope theme isolation does) and marks the write.
    let mut saved = current.clone();
    saved.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&saved, "own"));
    watch.note_own_write();

    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 2, false, &current, None),
        None
    );
}

#[test]
fn poll_reloads_external_edit_made_after_own_write() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    write(&path, &toml_with_marker(&current, "own"));
    watch.note_own_write();
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);

    let mut edited = current.clone();
    edited.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&edited, "external edit"));
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 2, false, &current, None),
        Some(edited)
    );
}

#[test]
fn poll_waits_for_the_panel_to_close() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let mut edited = current.clone();
    edited.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&edited, "edit"));

    assert_eq!(watch.poll(t0 + POLL_INTERVAL, true, &current, None), None);
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 2, true, &current, None),
        None
    );
    // Panel closed without saving: the pending edit is applied now.
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL * 3, false, &current, None),
        Some(edited)
    );
}

#[test]
fn poll_skips_a_rewrite_with_identical_settings() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    write(&path, &toml_with_marker(&current, "only a comment changed"));
    assert_eq!(watch.poll(t0 + POLL_INTERVAL, false, &current, None), None);
}

#[test]
fn poll_keeps_the_scope_theme() {
    // Running with --scope: the live theme is the scope's, not the file's.
    let mut current = Config::default();
    current.theme.name = "scope-theme".into();
    let mut on_disk = current.clone();
    on_disk.theme.name = "global-theme".into();
    let (_dir, path, mut watch, t0) = watched(&on_disk);

    // Changing only the global theme changes nothing for the scope.
    on_disk.theme.name = "another-global-theme".into();
    write(&path, &toml_with_marker(&on_disk, "theme"));
    assert_eq!(
        watch.poll(t0 + POLL_INTERVAL, false, &current, Some("scope-theme")),
        None
    );

    // Another setting is applied, still with the scope's theme.
    on_disk.window.cursor_blink_ms = 150;
    write(&path, &toml_with_marker(&on_disk, "theme and blink"));
    let got = watch
        .poll(t0 + POLL_INTERVAL * 2, false, &current, Some("scope-theme"))
        .expect("blink change must be applied");
    assert_eq!(got.theme.name, "scope-theme");
    assert_eq!(got.window.cursor_blink_ms, 150);
}

#[test]
fn poll_without_scope_takes_the_file_theme() {
    let current = Config::default();
    let (_dir, path, mut watch, t0) = watched(&current);
    let mut edited = current.clone();
    edited.theme.name = "some-other-theme".into();
    write(&path, &toml_with_marker(&edited, "theme"));
    let got = watch
        .poll(t0 + POLL_INTERVAL, false, &current, None)
        .expect("theme change must be applied");
    assert_eq!(got.theme.name, "some-other-theme");
}

// ── read_config ──────────────────────────────────────────────────────────────

#[test]
fn read_config_applies_the_same_clamps_as_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut cfg = Config::default();
    cfg.terminal.scrollback_lines = 1;
    write(&path, &toml::to_string_pretty(&cfg).unwrap());
    assert_eq!(read_config(&path).unwrap().terminal.scrollback_lines, 100);
}

#[test]
fn read_config_reports_missing_and_invalid_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    assert!(read_config(&path).is_err());
    write(&path, "this is = not [valid toml");
    assert!(read_config(&path).is_err());
}
