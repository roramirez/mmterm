use super::super::{install_bundled_themes, load_theme};
use super::*;
use std::fs;
use tempfile::tempdir;

// ── create_theme ─────────────────────────────────────────────────────────────

#[test]
fn create_theme_copies_the_base_theme_under_the_new_name() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let path = create_theme("mine", "dracula", dir.path()).unwrap();
    assert_eq!(path, dir.path().join("mine.toml"));
    let mine = load_theme("mine", dir.path()).unwrap();
    let base = load_theme("dracula", dir.path()).unwrap();
    assert_eq!(mine.background, base.background);
    assert_eq!(mine.palette, base.palette);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("name        = \"mine\""));
    assert!(!text.contains("\"dracula\""));
}

#[test]
fn create_theme_never_overwrites_an_existing_theme() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    fs::write(dir.path().join("mine.toml"), "sentinel").unwrap();
    let err = create_theme("mine", "dracula", dir.path()).unwrap_err();
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(
        fs::read_to_string(dir.path().join("mine.toml")).unwrap(),
        "sentinel"
    );
}

#[test]
fn create_theme_falls_back_to_the_bundled_default_for_an_unknown_base() {
    let dir = tempdir().unwrap();
    create_theme("mine", "no-such-theme", dir.path()).unwrap();
    assert!(load_theme("mine", dir.path()).is_ok());
}

#[test]
fn create_theme_creates_the_themes_directory() {
    let dir = tempdir().unwrap();
    let themes = dir.path().join("nested").join("themes");
    let path = create_theme("mine", "default", &themes).unwrap();
    assert!(path.exists());
}

#[test]
fn create_theme_rejects_names_that_are_not_plain_file_names() {
    let dir = tempdir().unwrap();
    for bad in ["", "../evil", "a/b", "a\\b", ".hidden", "with space"] {
        assert!(
            create_theme(bad, "default", dir.path()).is_err(),
            "accepted {bad:?}"
        );
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn with_name_adds_the_name_when_the_base_has_none() {
    let out = with_name("foreground = \"#ffffff\"\n", "mine");
    assert_eq!(out, "name        = \"mine\"\nforeground = \"#ffffff\"\n");
}

#[test]
fn with_name_only_touches_the_name_key() {
    let out = with_name("name = \"old\"\nbadge = \"#000000\" # name = x\n", "mine");
    assert_eq!(
        out,
        "name        = \"mine\"\nbadge = \"#000000\" # name = x\n"
    );
}

// ── ThemeWatch ───────────────────────────────────────────────────────────────

fn touch(path: &std::path::Path, secs_from_now: u64) {
    let when = SystemTime::now() + Duration::from_secs(secs_from_now);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

#[test]
fn watch_reports_nothing_while_the_file_is_untouched() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("nord", dir.path(), t0);
    assert_eq!(w.name(), "nord");
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL));
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL * 2));
}

#[test]
fn watch_reports_an_edit_exactly_once() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("nord", dir.path(), t0);
    touch(&dir.path().join("nord.toml"), 10);
    assert!(w.changed(dir.path(), t0 + WATCH_INTERVAL));
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL * 2));
}

#[test]
fn watch_does_not_look_at_the_file_more_often_than_the_interval() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("nord", dir.path(), t0);
    touch(&dir.path().join("nord.toml"), 10);
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL / 2));
    assert!(w.changed(dir.path(), t0 + WATCH_INTERVAL));
}

#[test]
fn watch_ignores_edits_to_other_themes() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("nord", dir.path(), t0);
    touch(&dir.path().join("dracula.toml"), 10);
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL));
}

#[test]
fn watch_treats_a_deleted_file_as_no_edit_and_its_return_as_one() {
    let dir = tempdir().unwrap();
    install_bundled_themes(dir.path());
    let path = dir.path().join("nord.toml");
    let content = fs::read_to_string(&path).unwrap();
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("nord", dir.path(), t0);
    fs::remove_file(&path).unwrap();
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL));
    fs::write(&path, content).unwrap();
    assert!(w.changed(dir.path(), t0 + WATCH_INTERVAL * 2));
}

#[test]
fn watch_of_a_missing_theme_reports_its_creation() {
    let dir = tempdir().unwrap();
    let t0 = Instant::now();
    let mut w = ThemeWatch::new("mine", dir.path(), t0);
    assert!(!w.changed(dir.path(), t0 + WATCH_INTERVAL));
    create_theme("mine", "default", dir.path()).unwrap();
    assert!(w.changed(dir.path(), t0 + WATCH_INTERVAL * 2));
}
