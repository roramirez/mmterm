use super::*;
use std::path::PathBuf;

// ── session_path_for tests ────────────────────────────────────────────────────

#[test]
fn session_path_for_none_ends_with_default() {
    let p = session_path_for(None);
    assert!(
        p.ends_with("mmterm/session.toml"),
        "expected path ending with mmterm/session.toml, got: {}",
        p.display()
    );
}

#[test]
fn session_path_for_scope_work() {
    let p = session_path_for(Some("work"));
    assert!(
        p.ends_with("mmterm/sessions/work.toml"),
        "expected path ending with mmterm/sessions/work.toml, got: {}",
        p.display()
    );
}

#[test]
fn session_path_for_scope_with_dashes() {
    let p = session_path_for(Some("my-project"));
    assert!(
        p.ends_with("mmterm/sessions/my-project.toml"),
        "got: {}",
        p.display()
    );
}

// ── list_scopes_in tests ──────────────────────────────────────────────────────

#[test]
fn list_scopes_in_empty_dir_returns_empty() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    assert_eq!(list_scopes_in(&sessions), Vec::<String>::new());
}

#[test]
fn list_scopes_in_nonexistent_dir_returns_empty() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions_does_not_exist");
    assert_eq!(list_scopes_in(&sessions), Vec::<String>::new());
}

#[test]
fn list_scopes_in_returns_sorted_stems() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("c.toml"), "").unwrap();
    std::fs::write(sessions.join("a.toml"), "").unwrap();
    std::fs::write(sessions.join("b.toml"), "").unwrap();
    assert_eq!(list_scopes_in(&sessions), vec!["a", "b", "c"]);
}

#[test]
fn list_scopes_in_ignores_non_toml_files() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join("work.toml"), "").unwrap();
    std::fs::write(sessions.join("README.md"), "").unwrap();
    std::fs::write(sessions.join("tmp.bak"), "").unwrap();
    assert_eq!(list_scopes_in(&sessions), vec!["work"]);
}

#[test]
fn list_scopes_in_strips_only_trailing_toml() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    // "my.scope.toml" → stem should be "my.scope"
    std::fs::write(sessions.join("my.scope.toml"), "").unwrap();
    assert_eq!(list_scopes_in(&sessions), vec!["my.scope"]);
}

// ── scoped save/load round-trip ───────────────────────────────────────────────

#[test]
fn scoped_save_to_and_load_from_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    // Simulate ~/.config/mmterm/sessions/test-scope.toml
    let path = dir
        .path()
        .join("mmterm")
        .join("sessions")
        .join("test-scope.toml");
    let session = simple_session();
    save_to(&path, &session).expect("save_to failed");
    let loaded = load_from(&path).expect("load_from returned None");
    assert_eq!(loaded.active_tab, session.active_tab);
    assert_eq!(loaded.tabs[0].pane_cwds[0], PathBuf::from("/tmp"));
}

#[test]
fn scoped_save_creates_sessions_parent_dir() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mmterm").join("sessions").join("work.toml");
    // Parent doesn't exist yet — save_to must create it.
    assert!(!path.parent().unwrap().exists());
    save_to(&path, &simple_session()).expect("save_to should create parent dirs");
    assert!(path.exists());
}

#[test]
fn default_and_scoped_paths_are_different() {
    let default = session_path_for(None);
    let scoped = session_path_for(Some("work"));
    assert_ne!(default, scoped);
}

#[test]
fn two_scopes_produce_different_paths() {
    let a = session_path_for(Some("work"));
    let b = session_path_for(Some("personal"));
    assert_ne!(a, b);
}

fn leaf(slot: usize) -> SavedNode {
    SavedNode::Leaf { slot }
}

fn split(dir: SavedSplitDir, ratio: f32, a: SavedNode, b: SavedNode) -> SavedNode {
    SavedNode::Split {
        dir,
        ratio,
        a: Box::new(a),
        b: Box::new(b),
    }
}

#[test]
fn roundtrip_single_pane() {
    let session = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/tmp")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: None,
        window_state: None,
    };
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.active_tab, 0);
    assert_eq!(back.tabs.len(), 1);
    assert_eq!(back.tabs[0].pane_cwds[0], PathBuf::from("/tmp"));
    assert!(matches!(back.tabs[0].layout, SavedNode::Leaf { slot: 0 }));
}

#[test]
fn roundtrip_h_split() {
    let session = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: Some("build".into()),
            active_pane: 1,
            pane_cwds: vec![PathBuf::from("/home"), PathBuf::from("/tmp")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: split(SavedSplitDir::H, 0.6, leaf(0), leaf(1)),
        }],
        theme: None,
        window_state: None,
    };
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.tabs[0].name.as_deref(), Some("build"));
    assert_eq!(back.tabs[0].active_pane, 1);
    if let SavedNode::Split { dir, ratio, a, b } = &back.tabs[0].layout {
        assert!(matches!(dir, SavedSplitDir::H));
        assert!((ratio - 0.6).abs() < 0.001);
        assert!(matches!(a.as_ref(), SavedNode::Leaf { slot: 0 }));
        assert!(matches!(b.as_ref(), SavedNode::Leaf { slot: 1 }));
    } else {
        panic!("expected Split");
    }
}

#[test]
fn roundtrip_three_pane_tree() {
    // Split(H, Split(V, Leaf(0), Leaf(1)), Leaf(2))
    let layout = split(
        SavedSplitDir::H,
        0.5,
        split(SavedSplitDir::V, 0.5, leaf(0), leaf(1)),
        leaf(2),
    );
    let session = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![
                PathBuf::from("/a"),
                PathBuf::from("/b"),
                PathBuf::from("/c"),
            ],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout,
        }],
        theme: None,
        window_state: None,
    };
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.tabs[0].pane_cwds.len(), 3);
    // spot-check the tree structure survives
    let SavedNode::Split { a, b, .. } = &back.tabs[0].layout else {
        panic!("expected outer Split");
    };
    assert!(matches!(a.as_ref(), SavedNode::Split { .. }));
    assert!(matches!(b.as_ref(), SavedNode::Leaf { slot: 2 }));
}

#[test]
fn roundtrip_multiple_tabs() {
    let session = SavedSession {
        active_tab: 1,
        tabs: vec![
            SavedTab {
                name: Some("one".into()),
                active_pane: 0,
                pane_cwds: vec![PathBuf::from("/a")],
                pane_commands: vec![],
                pane_scrollback_stale: vec![],
                layout: leaf(0),
            },
            SavedTab {
                name: Some("two".into()),
                active_pane: 0,
                pane_cwds: vec![PathBuf::from("/b"), PathBuf::from("/c")],
                pane_commands: vec![],
                pane_scrollback_stale: vec![],
                layout: split(SavedSplitDir::V, 0.4, leaf(0), leaf(1)),
            },
        ],
        theme: None,
        window_state: None,
    };
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.active_tab, 1);
    assert_eq!(back.tabs.len(), 2);
    assert_eq!(back.tabs[1].name.as_deref(), Some("two"));
}

#[test]
fn load_returns_none_on_missing_file() {
    // session_path() points to the real config dir; this test just checks
    // that load() doesn't panic when the file is absent.
    // We can't override the path without a refactor, so we verify via
    // toml::from_str failing gracefully.
    let result = toml::from_str::<SavedSession>("not valid toml ;;;");
    assert!(result.is_err());
}

#[test]
fn load_returns_none_on_corrupt_toml() {
    let raw = "active_tab = 0\n[[tabs]]\nnot_a_field = true";
    let result = toml::from_str::<SavedSession>(raw);
    // Missing required fields → deserialization error
    assert!(result.is_err());
}

// ── I/O tests using save_to / load_from ──────────────────────────────────────

fn simple_session() -> SavedSession {
    SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/tmp")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: None,
        window_state: None,
    }
}

// ── theme field tests ─────────────────────────────────────────────────────────

#[test]
fn theme_field_roundtrips_through_toml() {
    let session = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/tmp")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: Some("ereader".into()),
        window_state: None,
    };
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.theme.as_deref(), Some("ereader"));
}

#[test]
fn theme_field_absent_deserializes_as_none() {
    // Old session files without a theme key must still load cleanly.
    let raw = r#"
active_tab = 0
[[tabs]]
active_pane = 0
pane_cwds = ["/tmp"]
[tabs.layout]
type = "Leaf"
slot = 0
"#;
    let session: SavedSession = toml::from_str(raw).expect("deserialize");
    assert!(session.theme.is_none());
}

#[test]
fn theme_field_skipped_when_none() {
    let session = simple_session(); // theme = None
    let toml = toml::to_string_pretty(&session).expect("serialize");
    assert!(
        !toml.contains("theme"),
        "theme key should be absent when None"
    );
}

// ── window_state field tests ──────────────────────────────────────────────────

#[test]
fn window_state_field_roundtrips_through_toml() {
    let mut session = simple_session();
    session.window_state = Some(SavedWindowState {
        maximized: true,
        fullscreen: false,
        width: 1280,
        height: 800,
    });
    let toml = toml::to_string_pretty(&session).expect("serialize");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(
        back.window_state,
        Some(SavedWindowState {
            maximized: true,
            fullscreen: false,
            width: 1280,
            height: 800,
        })
    );
}

#[test]
fn window_state_field_absent_deserializes_as_none() {
    // Old session files without a window_state key must still load cleanly.
    let raw = r#"
active_tab = 0
[[tabs]]
active_pane = 0
pane_cwds = ["/tmp"]
[tabs.layout]
type = "Leaf"
slot = 0
"#;
    let session: SavedSession = toml::from_str(raw).expect("deserialize");
    assert!(session.window_state.is_none());
}

#[test]
fn window_state_field_skipped_when_none() {
    let session = simple_session(); // window_state = None
    let toml = toml::to_string_pretty(&session).expect("serialize");
    assert!(
        !toml.contains("window_state"),
        "window_state key should be absent when None"
    );
}

#[test]
fn window_state_fullscreen_roundtrips_through_save_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    let mut session = simple_session();
    session.window_state = Some(SavedWindowState {
        maximized: false,
        fullscreen: true,
        width: 640,
        height: 480,
    });
    super::save_to(&path, &session).expect("save_to failed");
    let loaded = super::load_from(&path).expect("load_from returned None");
    assert_eq!(loaded.window_state.map(|w| w.fullscreen), Some(true));
}

#[test]
fn save_to_and_load_from_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    let session = simple_session();
    super::save_to(&path, &session).expect("save_to failed");
    let loaded = super::load_from(&path).expect("load_from returned None");
    assert_eq!(loaded.active_tab, session.active_tab);
    assert_eq!(loaded.tabs.len(), session.tabs.len());
    assert_eq!(loaded.tabs[0].pane_cwds[0], PathBuf::from("/tmp"));
}

#[test]
fn save_to_creates_parent_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("dirs").join("session.toml");
    super::save_to(&path, &simple_session()).expect("save_to failed");
    assert!(path.exists());
}

#[test]
fn save_to_uses_atomic_rename_no_tmp_leftover() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    super::save_to(&path, &simple_session()).expect("save_to failed");
    let tmp = path.with_extension("toml.tmp");
    assert!(!tmp.exists(), ".tmp file should not remain after save");
}

#[test]
fn load_from_missing_file_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nonexistent.toml");
    assert!(super::load_from(&path).is_none());
}

#[test]
fn load_from_corrupt_toml_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    std::fs::write(&path, b"not valid toml ;;;").unwrap();
    assert!(super::load_from(&path).is_none());
}

#[test]
fn load_from_empty_file_returns_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    std::fs::write(&path, b"").unwrap();
    assert!(super::load_from(&path).is_none());
}

#[test]
fn save_to_overwrites_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");

    let first = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: Some("first".into()),
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/a")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: None,
        window_state: None,
    };
    super::save_to(&path, &first).unwrap();

    let second = SavedSession {
        active_tab: 1,
        tabs: vec![
            SavedTab {
                name: None,
                active_pane: 0,
                pane_cwds: vec![PathBuf::from("/b")],
                pane_commands: vec![],
                pane_scrollback_stale: vec![],
                layout: leaf(0),
            },
            SavedTab {
                name: None,
                active_pane: 0,
                pane_cwds: vec![PathBuf::from("/c")],
                pane_commands: vec![],
                pane_scrollback_stale: vec![],
                layout: leaf(0),
            },
        ],
        theme: None,
        window_state: None,
    };
    super::save_to(&path, &second).unwrap();

    let loaded = super::load_from(&path).unwrap();
    assert_eq!(loaded.active_tab, 1);
    assert_eq!(loaded.tabs.len(), 2);
}

#[test]
fn roundtrip_with_empty_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    let session = SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: None,
        window_state: None,
    };
    super::save_to(&path, &session).unwrap();
    let loaded = super::load_from(&path).unwrap();
    assert_eq!(loaded.tabs[0].pane_cwds[0], PathBuf::from(""));
}

#[test]
fn roundtrip_active_tab_out_of_bounds_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    let session = SavedSession {
        active_tab: 99,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/tmp")],
            pane_commands: vec![],
            pane_scrollback_stale: vec![],
            layout: leaf(0),
        }],
        theme: None,
        window_state: None,
    };
    super::save_to(&path, &session).unwrap();
    let loaded = super::load_from(&path).unwrap();
    // save_to does not clamp — the index is stored as-is
    assert_eq!(loaded.active_tab, 99);
}

// ── scrollback_path_for ───────────────────────────────────────────────────────

#[test]
fn scrollback_path_for_none_scope() {
    let p = scrollback_path_for(None, 0, 0);
    assert!(
        p.ends_with(".mmterm/default/tab-0-pane-0.txt"),
        "{}",
        p.display()
    );
}

#[test]
fn scrollback_path_for_named_scope() {
    let p = scrollback_path_for(Some("work"), 1, 2);
    assert!(
        p.ends_with(".mmterm/work/tab-1-pane-2.txt"),
        "{}",
        p.display()
    );
}

// ── save_scrollback / load_scrollback ─────────────────────────────────────────

#[test]
fn scrollback_save_load_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tab-0-pane-0.txt");
    let lines = vec!["hello".to_string(), "world".to_string()];
    super::save_scrollback(&path, &lines).expect("save failed");
    let loaded = super::load_scrollback(&path);
    assert_eq!(loaded, lines);
}

#[test]
fn scrollback_load_missing_returns_empty() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nonexistent.txt");
    assert!(super::load_scrollback(&path).is_empty());
}

#[test]
fn scrollback_save_creates_parent_dir() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("work").join("tab-0-pane-0.txt");
    assert!(!path.parent().unwrap().exists());
    super::save_scrollback(&path, &["line".to_string()]).expect("save failed");
    assert!(path.exists());
}

#[test]
fn scrollback_save_atomic_no_tmp_leftover() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tab-0-pane-0.txt");
    super::save_scrollback(&path, &["x".to_string()]).unwrap();
    assert!(!path.with_extension("txt.tmp").exists());
}

#[test]
fn scrollback_save_empty_slice_produces_empty_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.txt");
    super::save_scrollback(&path, &[]).unwrap();
    assert!(super::load_scrollback(&path).is_empty());
}

// ── pane_commands ─────────────────────────────────────────────────────────────

fn tab_with_commands(cwds: usize, commands: &[&str]) -> SavedTab {
    SavedTab {
        name: None,
        active_pane: 0,
        pane_cwds: (0..cwds).map(|_| PathBuf::from("/tmp")).collect(),
        pane_commands: commands.iter().map(|c| c.to_string()).collect(),
        pane_scrollback_stale: vec![],
        layout: leaf(0),
    }
}

fn session_of(tab: SavedTab) -> SavedSession {
    SavedSession {
        active_tab: 0,
        tabs: vec![tab],
        theme: None,
        window_state: None,
    }
}

#[test]
fn pane_commands_survive_a_round_trip() {
    let session = session_of(tab_with_commands(3, &["htop", "", "cargo watch -x test"]));
    let toml = toml::to_string_pretty(&session).expect("serialize");
    assert!(toml.contains("pane_commands"), "{toml}");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(
        back.tabs[0].pane_commands,
        vec!["htop", "", "cargo watch -x test"]
    );
}

#[test]
fn pane_commands_are_left_out_of_the_file_when_no_pane_has_one() {
    for commands in [&[][..], &["", ""][..], &["  ", "\t"][..]] {
        let session = session_of(tab_with_commands(2, commands));
        let toml = toml::to_string_pretty(&session).expect("serialize");
        assert!(!toml.contains("pane_commands"), "{commands:?}: {toml}");
    }
}

#[test]
fn a_session_file_without_pane_commands_still_loads() {
    let toml = toml::to_string_pretty(&session_of(tab_with_commands(2, &[]))).expect("serialize");
    assert!(!toml.contains("pane_commands"));
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert!(back.tabs[0].pane_commands.is_empty());
    assert_eq!(back.tabs[0].pane_cwds.len(), 2);
}

#[test]
fn command_for_slot_treats_blank_and_missing_entries_as_a_plain_shell() {
    let commands = vec!["htop".to_string(), String::new(), "   ".to_string()];
    assert_eq!(command_for_slot(&commands, 0), Some("htop"));
    assert_eq!(command_for_slot(&commands, 1), None);
    assert_eq!(command_for_slot(&commands, 2), None);
    assert_eq!(command_for_slot(&commands, 3), None);
    assert_eq!(command_for_slot(&[], 0), None);
}

#[test]
fn command_input_is_the_command_followed_by_enter() {
    assert_eq!(command_input("ls -la"), b"ls -la\r");
    assert_eq!(command_input("echo ñ"), "echo ñ\r".as_bytes());
}

#[test]
fn every_pane_runs_when_all_of_them_started() {
    assert_eq!(panes_running_commands(3, &[10, 11, 12]), &[10, 11, 12]);
}

#[test]
fn only_the_visible_survivor_runs_after_a_partial_spawn_failure() {
    assert_eq!(panes_running_commands(3, &[11, 12]), &[11]);
    assert_eq!(panes_running_commands(3, &[12]), &[12]);
}

#[test]
fn nothing_runs_when_no_pane_started() {
    assert!(panes_running_commands::<usize>(3, &[]).is_empty());
    assert!(panes_running_commands::<usize>(0, &[]).is_empty());
}

#[test]
fn commands_go_to_the_pane_saved_in_their_slot() {
    let commands = vec!["a".to_string(), String::new(), "c".to_string()];
    let spawned = [(0, 10), (1, 11), (2, 12)];
    assert_eq!(
        commands_to_run(&commands, 3, &spawned),
        vec![(10, "a"), (12, "c")]
    );
}

#[test]
fn a_failed_spawn_does_not_shift_commands_onto_another_pane() {
    let commands = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    // Slot 0 failed: the survivor shown is slot 1, which runs its own command.
    assert_eq!(
        commands_to_run(&commands, 3, &[(1, 11), (2, 12)]),
        vec![(11, "b")]
    );
    // The survivor has no command of its own: nothing runs.
    let commands = vec!["a".to_string(), String::new(), "c".to_string()];
    assert!(commands_to_run(&commands, 3, &[(1, 11), (2, 12)]).is_empty());
}

#[test]
fn more_commands_than_panes_ignores_the_extra_ones() {
    let commands = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    assert_eq!(
        commands_to_run(&commands, 2, &[(0, 10), (1, 11)]),
        vec![(10, "a"), (11, "b")]
    );
}

#[test]
fn fewer_commands_than_panes_leaves_the_rest_as_plain_shells() {
    let commands = vec!["a".to_string()];
    assert_eq!(
        commands_to_run(&commands, 3, &[(0, 10), (1, 11), (2, 12)]),
        vec![(10, "a")]
    );
    assert!(commands_to_run(&[], 2, &[(0, 10), (1, 11)]).is_empty());
}

// ── periodic save: stale scrollback flags and serialized writes ──────────────

fn two_pane_session(stale: Vec<bool>) -> SavedSession {
    SavedSession {
        active_tab: 0,
        tabs: vec![SavedTab {
            name: None,
            active_pane: 0,
            pane_cwds: vec![PathBuf::from("/tmp"), PathBuf::from("/var")],
            pane_commands: vec![],
            pane_scrollback_stale: stale,
            layout: split(SavedSplitDir::H, 0.5, leaf(0), leaf(1)),
        }],
        theme: None,
        window_state: None,
    }
}

#[test]
fn stale_scrollback_is_left_out_of_the_file_when_no_pane_is_flagged() {
    for flags in [vec![], vec![false, false]] {
        let toml = serialize(&two_pane_session(flags)).expect("serialize");
        assert!(!toml.contains("pane_scrollback_stale"), "{toml}");
    }
}

#[test]
fn stale_scrollback_flags_round_trip() {
    let toml = serialize(&two_pane_session(vec![false, true])).expect("serialize");
    assert!(toml.contains("pane_scrollback_stale"), "{toml}");
    let back: SavedSession = toml::from_str(&toml).expect("deserialize");
    assert_eq!(back.tabs[0].pane_scrollback_stale, vec![false, true]);
    assert!(matches!(back.tabs[0].layout, SavedNode::Split { .. }));
}

#[test]
fn session_file_without_stale_flags_loads_with_all_scrollback_current() {
    let toml = r#"
active_tab = 0

[[tabs]]
active_pane = 0
pane_cwds = ["/tmp"]

[tabs.layout]
type = "Leaf"
slot = 0
"#;
    let back: SavedSession = toml::from_str(toml).expect("deserialize");
    assert!(back.tabs[0].pane_scrollback_stale.is_empty());
    assert!(!autosave::scrollback_is_stale(
        &back.tabs[0].pane_scrollback_stale,
        0
    ));
}

#[test]
fn serialize_matches_what_save_to_writes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("session.toml");
    let session = two_pane_session(vec![true, false]);
    save_to(&path, &session).expect("save");
    let on_disk = std::fs::read_to_string(&path).expect("read");
    assert_eq!(on_disk, serialize(&session).expect("serialize"));
}

#[test]
fn write_serialized_replaces_the_file_and_leaves_no_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("session.toml");
    let first = serialize(&two_pane_session(vec![])).expect("serialize");
    write_serialized(&path, &first).expect("first write");
    let second = serialize(&two_pane_session(vec![true, true])).expect("serialize");
    write_serialized(&path, &second).expect("second write");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), second);
    assert!(!path.with_extension("toml.tmp").exists());
    assert!(load_from(&path).is_some(), "the written file loads back");
}

#[test]
fn identical_snapshots_serialize_identically() {
    // The periodic save compares serialized content to skip a no-op write.
    let a = serialize(&two_pane_session(vec![false, true])).expect("serialize");
    let b = serialize(&two_pane_session(vec![false, true])).expect("serialize");
    assert_eq!(a, b);
    let c = serialize(&two_pane_session(vec![true, true])).expect("serialize");
    assert_ne!(a, c);
}
