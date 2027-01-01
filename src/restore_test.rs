use crate::config::Config;
use crate::session::{SavedNode, SavedSession, SavedTab};

use super::App;

/// Builds an EventLoop that works from any thread (needed for tests).
/// Returns `None` when no display is available (headless CI) so callers skip.
/// Mirrors the helper in `pane_ops_test.rs` / `main_test.rs`.
fn make_event_loop() -> Option<winit::event_loop::EventLoop<()>> {
    #[cfg(target_os = "linux")]
    {
        use winit::event_loop::EventLoop;
        use winit::platform::x11::EventLoopBuilderExtX11;
        EventLoop::builder().with_any_thread(true).build().ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        winit::event_loop::EventLoop::new().ok()
    }
}

/// Headless App with no window; `None` if no display is available.
fn make_app() -> Option<App> {
    let el = make_event_loop()?;
    let proxy = el.create_proxy();
    std::mem::forget(el);
    Some(App::new(Config::default(), proxy, None, None))
}

fn one_pane_tab(cwd: std::path::PathBuf) -> SavedTab {
    SavedTab {
        name: Some("t".into()),
        active_pane: 0,
        pane_cwds: vec![cwd],
        pane_commands: vec![],
        layout: SavedNode::Leaf { slot: 0 },
    }
}

#[test]
fn restore_session_falls_back_to_home_for_missing_cwd() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let missing = std::path::PathBuf::from("/nonexistent/path/should/not/exist");
    let saved = SavedSession {
        active_tab: 0,
        tabs: vec![one_pane_tab(missing)],
        theme: None,
        window_state: None,
    };
    // A non-existent CWD must not abort the restore; the pane spawns in $HOME.
    let ok = app.restore_session(saved, 800, 600);
    assert!(ok, "restore should succeed despite the missing CWD");
    assert_eq!(app.state.tabs.len(), 1, "the saved tab was restored");
    assert_eq!(
        app.state.tabs[0].panes.len(),
        1,
        "the pane spawned via the $HOME fallback"
    );
}

#[test]
fn restore_session_handles_empty_cwd_as_home() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    // An empty CWD string is the documented "fall back to $HOME" sentinel.
    let saved = SavedSession {
        active_tab: 0,
        tabs: vec![one_pane_tab(std::path::PathBuf::new())],
        theme: None,
        window_state: None,
    };
    assert!(app.restore_session(saved, 800, 600));
    assert_eq!(app.state.tabs[0].panes.len(), 1);
}

#[test]
fn build_saved_session_without_window_yields_no_window_state() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    // Seed one tab/pane so build_saved_session has something to walk.
    app.new_tab(800, 600);
    // No window has been created on the headless App, so the geometry is unknown.
    let saved = app.build_saved_session();
    assert!(
        saved.window_state.is_none(),
        "window_state must be None when there is no window to read geometry from"
    );
}

/// Unique scope name per test process so we never collide with a real
/// user scope; the caller is responsible for removing what it writes.
fn unique_scope(tag: &str) -> String {
    format!("__mmterm_shutdown_test_{tag}_{}", std::process::id())
}

fn cleanup_scope(scope: &str) {
    let _ = std::fs::remove_file(crate::session::session_path_for(Some(scope)));
    let _ = std::fs::remove_dir_all(crate::session::scrollback_dir_for(Some(scope)));
}

#[test]
fn save_session_on_shutdown_writes_when_restore_enabled() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let scope = unique_scope("enabled");
    cleanup_scope(&scope);
    app.scope = Some(scope.clone());
    app.state.config.general.restore_session = true;
    app.new_tab(800, 600);

    app.save_session_on_shutdown();

    let path = crate::session::session_path_for(Some(&scope));
    assert!(path.exists(), "session file written on shutdown");
    let loaded = crate::session::load_from(&path).expect("session round-trips");
    assert_eq!(loaded.tabs.len(), 1, "the single tab was persisted");
    cleanup_scope(&scope);
}

#[test]
fn save_session_on_shutdown_is_noop_when_restore_disabled() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let scope = unique_scope("disabled");
    cleanup_scope(&scope);
    app.scope = Some(scope.clone());
    app.state.config.general.restore_session = false;
    app.new_tab(800, 600);

    app.save_session_on_shutdown();

    let path = crate::session::session_path_for(Some(&scope));
    assert!(
        !path.exists(),
        "nothing must be written when restore_session is disabled"
    );
    cleanup_scope(&scope);
}

#[test]
fn save_session_on_shutdown_honors_scope_path() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let scope = unique_scope("scoped");
    cleanup_scope(&scope);
    app.scope = Some(scope.clone());
    app.state.config.general.restore_session = true;
    app.new_tab(800, 600);

    app.save_session_on_shutdown();

    // The save must land at the scoped path, not the default session file.
    let scoped = crate::session::session_path_for(Some(&scope));
    assert!(scoped.exists(), "scoped session file written");
    assert_ne!(
        scoped,
        crate::session::session_path_for(None),
        "scoped path differs from the default session path"
    );
    cleanup_scope(&scope);
}

#[test]
fn restore_session_empty_tabs_is_noop() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let saved = SavedSession {
        active_tab: 0,
        tabs: vec![],
        theme: None,
        window_state: None,
    };
    // Nothing to restore: returns false and leaves the app with no tabs.
    assert!(!app.restore_session(saved, 800, 600));
    assert!(app.state.tabs.is_empty());
}

#[test]
fn saving_a_session_writes_back_the_command_a_pane_was_restored_with() {
    let Some(mut app) = make_app() else {
        return; // no display — skip
    };
    let mut tab = one_pane_tab(std::env::temp_dir());
    tab.pane_commands = vec!["true".into()];
    let saved = SavedSession {
        active_tab: 0,
        tabs: vec![tab],
        theme: None,
        window_state: None,
    };
    assert!(app.restore_session(saved, 800, 600));
    let again = app.build_saved_session();
    assert_eq!(again.tabs[0].pane_commands, vec!["true".to_string()]);
}

// ── snapshot_tab ──────────────────────────────────────────────────────────────

/// A tab with a layout but no live panes: enough to check what the snapshot
/// reads from the tab itself, without starting a shell.
fn bare_tab(layout: crate::ui::Layout, active: usize, name: Option<&str>) -> crate::TabState {
    crate::TabState {
        panes: std::collections::HashMap::new(),
        layout,
        active,
        name: name.map(str::to_string),
        zoomed: true,
        has_activity: false,
        has_bell: false,
        has_failed: false,
        bell_flash_start: None,
        bell_flash_until: None,
        bell_cooldown_until: None,
        passthrough: false,
        mode: crate::InputMode::Insert,
    }
}

#[test]
fn snapshot_tab_keeps_name_layout_and_focused_pane() {
    let mut layout = crate::ui::Layout::new(7, 800, 600);
    layout.split(7, 9, crate::ui::SplitDir::H);
    let tab = bare_tab(layout, 9, Some("build"));
    let (saved, ids) = App::snapshot_tab(&tab);
    assert_eq!(ids, vec![7, 9], "pane ids in slot order");
    assert_eq!(saved.name.as_deref(), Some("build"));
    assert_eq!(saved.active_pane, 1, "slot of the focused pane, not its id");
    assert_eq!(saved.pane_cwds.len(), 2, "one directory per pane");
    assert!(matches!(saved.layout, SavedNode::Split { .. }));
}

#[test]
fn snapshot_tab_of_an_unnamed_single_pane_tab() {
    let tab = bare_tab(crate::ui::Layout::new(3, 800, 600), 3, None);
    let (saved, ids) = App::snapshot_tab(&tab);
    assert_eq!(ids, vec![3]);
    assert_eq!(saved.name, None);
    assert_eq!(saved.active_pane, 0);
    assert!(matches!(saved.layout, SavedNode::Leaf { slot: 0 }));
    // No pane has a session command, so none is recorded.
    assert!(saved.pane_commands.iter().all(|c| c.is_empty()));
}

#[test]
fn snapshot_tab_with_a_stale_focus_falls_back_to_the_first_pane() {
    let tab = bare_tab(crate::ui::Layout::new(3, 800, 600), 99, None);
    let (saved, _) = App::snapshot_tab(&tab);
    assert_eq!(saved.active_pane, 0);
}
