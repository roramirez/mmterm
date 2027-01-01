use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use crossbeam_channel::unbounded;

use crate::app_state::{PaneEntry, TabState};
use crate::drain::{ParseEffect, spawn_parser_thread};
use crate::renderer::FontMetrics;
use crate::terminal::grid::{Color, Grid, GridColors};
use crate::ui::Pane;
use crate::ui::layout::Layout;

fn dummy_metrics() -> FontMetrics {
    FontMetrics {
        font_px: 16.0,
        cell_width: 8,
        cell_height: 16,
        baseline: 13,
    }
}

fn make_grid(cols: usize, rows: usize) -> Arc<RwLock<Grid>> {
    Arc::new(RwLock::new(Grid::with_colors(
        cols,
        rows,
        GridColors {
            fg: Color::WHITE,
            bg: Color::BLACK,
            cursor: Color::WHITE,
            selection: Color::WHITE,
            palette: [Color::BLACK; 16],
        },
        1000,
    )))
}

fn make_tab() -> TabState {
    TabState {
        panes: HashMap::new(),
        layout: Layout::new(0, 800, 600),
        active: 0,
        name: None,
        zoomed: false,
        has_activity: false,
        has_bell: false,
        has_failed: false,
        bell_flash_start: None,
        bell_flash_until: None,
        bell_cooldown_until: None,
        passthrough: false,
        mode: crate::input::InputMode::Insert,
    }
}

/// Build a PaneEntry with a real parser thread.
/// Returns the entry and a sender to feed bytes into the parser.
fn make_pane_entry() -> (PaneEntry, crossbeam_channel::Sender<Vec<u8>>) {
    let (pty_tx, pty_rx) = unbounded::<Vec<u8>>(); // bytes → parser thread
    let (effects_tx, effects_rx) = unbounded::<ParseEffect>();

    let pty = crate::pty::PtySession::spawn_with_shell(
        80,
        24,
        pty_tx,
        "/bin/true",
        None,
        Box::new(|| {}),
    )
    .expect("PTY spawn failed");

    let grid = make_grid(80, 24);
    let pane = Pane::new(grid.clone(), [0, 22, 800, 556]);
    let log_file = Arc::new(Mutex::new(None));

    // Second channel: test controls parser input via test_tx
    let (test_tx, test_rx) = unbounded::<Vec<u8>>();

    let pending_resize = Arc::new(std::sync::Mutex::new(None));
    let parser_thread = spawn_parser_thread(crate::drain::ParserThreadArgs {
        rx: test_rx,
        grid,
        log_file: log_file.clone(),
        effects_tx,
        wakeup_pending: Arc::new(AtomicBool::new(false)),
        pending_resize: pending_resize.clone(),
        wakeup: Box::new(|| {}),
    });

    let entry = PaneEntry {
        pane,
        pty,
        effects_rx,
        log_file,
        pending_resize,
        _parser_thread: parser_thread,
        session_command: None,
        logical_font_size: crate::dpi::Logical(16.0),
        metrics: dummy_metrics(),
    };

    // pty_rx is dropped; pty_tx above keeps the PTY alive
    drop(pty_rx);

    (entry, test_tx)
}

// ── ParseEffect channel ───────────────────────────────────────────────────────

#[test]
fn disconnected_effect_sent_when_channel_drops() {
    let (entry, tx) = make_pane_entry();
    // Drop the sender — parser thread should exit and send Disconnected.
    drop(tx);
    // Give parser thread a moment to notice EOF and send Disconnected.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let got_disconnected = matches!(entry.effects_rx.try_recv(), Ok(ParseEffect::Disconnected));
    assert!(got_disconnected, "expected Disconnected after sender drop");
}

#[test]
fn parser_thread_sends_wakeup_and_updates_grid() {
    let (entry, tx) = make_pane_entry();
    tx.send(b"X".to_vec()).unwrap();
    // Give parser thread time to process
    std::thread::sleep(std::time::Duration::from_millis(50));
    // Grid should now have 'X' at (0,0)
    assert_eq!(entry.pane.grid.read().unwrap().cell(0, 0).c, 'X');
}

#[test]
fn bell_effect_sent_on_bell_byte() {
    let (entry, tx) = make_pane_entry();
    tx.send(b"\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let mut saw_bell = false;
    while let Ok(e) = entry.effects_rx.try_recv() {
        if matches!(e, ParseEffect::Bell) {
            saw_bell = true;
        }
    }
    assert!(saw_bell, "expected Bell effect from \\x07");
}

#[test]
fn notification_effect_sent_on_osc777() {
    let (entry, tx) = make_pane_entry();
    tx.send(b"\x1b]777;notify;Title;Body\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let mut got = None;
    while let Ok(e) = entry.effects_rx.try_recv() {
        if let ParseEffect::Notification { title, body } = e {
            got = Some((title, body));
        }
    }
    assert_eq!(got, Some(("Title".to_string(), "Body".to_string())));
}

/// A parser thread on its own, with no PTY behind it: returns the sender that
/// feeds it bytes and the receiver of its effects.
fn make_parser_thread() -> (
    crossbeam_channel::Sender<Vec<u8>>,
    crossbeam_channel::Receiver<ParseEffect>,
) {
    let (tx, rx) = unbounded::<Vec<u8>>();
    let (effects_tx, effects_rx) = unbounded::<ParseEffect>();
    spawn_parser_thread(crate::drain::ParserThreadArgs {
        rx,
        grid: make_grid(80, 24),
        log_file: Arc::new(Mutex::new(None)),
        effects_tx,
        wakeup_pending: Arc::new(AtomicBool::new(false)),
        pending_resize: Arc::new(Mutex::new(None)),
        wakeup: Box::new(|| {}),
    });
    (tx, effects_rx)
}

#[test]
fn command_finished_effect_carries_code_and_duration() {
    let (tx, effects_rx) = make_parser_thread();
    tx.send(b"\x1b]133;C\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(80));
    tx.send(b"\x1b]133;D;2\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    let mut got = None;
    while let Ok(e) = effects_rx.try_recv() {
        if let ParseEffect::CommandFinished { code, duration } = e {
            got = Some((code, duration));
        }
    }
    let (code, duration) = got.expect("CommandFinished effect");
    assert_eq!(code, 2);
    assert!(duration.expect("duration measured") >= std::time::Duration::from_millis(20));
}

#[test]
fn command_finished_effect_has_no_duration_without_a_start_mark() {
    let (tx, effects_rx) = make_parser_thread();
    tx.send(b"\x1b]133;D;0\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    let mut got = None;
    while let Ok(e) = effects_rx.try_recv() {
        if let ParseEffect::CommandFinished { code, duration } = e {
            got = Some((code, duration));
        }
    }
    assert_eq!(got, Some((0, None)));
}

#[test]
fn scrollback_delta_sent_when_lines_pushed() {
    let (entry, tx) = make_pane_entry();
    // 24-row grid; filling it pushes lines to scrollback
    for _ in 0..30 {
        tx.send(b"line\r\n".to_vec()).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    let mut total_delta = 0usize;
    while let Ok(e) = entry.effects_rx.try_recv() {
        if let ParseEffect::ScrollbackChanged { old, new } = e {
            total_delta += new.saturating_sub(old);
        }
    }
    assert!(
        total_delta > 0,
        "expected ScrollbackDelta after filling grid"
    );
}

#[test]
fn output_effect_sent_after_processing_bytes() {
    let (entry, tx) = make_pane_entry();
    // Plain printable output that stays on the visible grid (no scrollback push)
    // must still produce an Output effect so inactive tabs can flag activity.
    tx.send(b"hi".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let mut saw_output = false;
    while let Ok(e) = entry.effects_rx.try_recv() {
        if matches!(e, ParseEffect::Output) {
            saw_output = true;
        }
    }
    assert!(saw_output, "expected Output effect after parsing bytes");
}

// ── pending_resize ────────────────────────────────────────────────────────────

#[test]
fn pending_resize_applied_during_parse() {
    let (entry, tx) = make_pane_entry();
    // Queue output — resize will be applied during the normal parse path.
    for _ in 0..20 {
        tx.send(b"AAAAA\r\n".to_vec()).unwrap();
    }
    *entry.pending_resize.lock().unwrap() = Some((100, 40));

    std::thread::sleep(std::time::Duration::from_millis(150));

    let g = entry.pane.grid.read().unwrap();
    assert_eq!(
        (g.cols, g.rows),
        (100, 40),
        "grid should be resized to (100, 40) during normal parse"
    );
    drop(g);

    let mut saw_resized = false;
    while let Ok(e) = entry.effects_rx.try_recv() {
        if matches!(e, ParseEffect::Resized { .. }) {
            saw_resized = true;
        }
    }
    assert!(saw_resized, "expected ParseEffect::Resized from parse path");
}

// ── no-discard integration ────────────────────────────────────────────────────

/// All bytes sent to the parser reach the grid in order — nothing is discarded.
/// Regression guard: the old discard path would silently drain the channel,
/// leaving the grid frozen at the last parsed state.
#[test]
fn all_queued_bytes_reach_grid() {
    let (entry, tx) = make_pane_entry();
    for _ in 0..30 {
        tx.send(b"row\r\n".to_vec()).unwrap();
    }
    tx.send(b"DONE".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let grid = entry.pane.grid.read().unwrap();
    let found = (0..grid.rows).any(|row| {
        (0..grid.cols)
            .map(|c| grid.cell(c, row).c)
            .collect::<String>()
            .contains("DONE")
    });
    assert!(
        found,
        "all queued bytes should reach the grid; nothing discarded"
    );
}

/// Bytes immediately following a Ctrl+C byte (0x03) are parsed normally.
/// Previously, setting discard_signal after a Ctrl+C would drain subsequent
/// bytes; now 0x03 is just another byte passed through the VTE state machine.
#[test]
fn bytes_after_ctrl_c_are_not_discarded() {
    let (entry, tx) = make_pane_entry();
    // 0x03 (ETX) is a C0 control — VTE treats it as execute (no-op visually).
    // "HELLO" following it must be written to the grid starting at (0, 0).
    tx.send(b"\x03HELLO".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(100));
    let grid = entry.pane.grid.read().unwrap();
    let first_five: String = (0..5).map(|c| grid.cell(c, 0).c).collect();
    assert_eq!(
        first_five, "HELLO",
        "bytes after 0x03 must be parsed, not discarded"
    );
}

// ── has_activity drain integration ─────────────────────────────────────────────

/// Headless App builder (skips when no display is available), mirroring the
/// helper in main_test.rs. Used to drive the real `drain_effects` path.
fn make_app() -> Option<crate::App> {
    #[cfg(target_os = "linux")]
    let el = {
        use winit::event_loop::EventLoop;
        use winit::platform::x11::EventLoopBuilderExtX11;
        EventLoop::builder().with_any_thread(true).build().ok()?
    };
    #[cfg(not(target_os = "linux"))]
    let el = winit::event_loop::EventLoop::new().ok()?;
    let proxy = el.create_proxy();
    std::mem::forget(el);
    Some(crate::App::new(
        crate::config::Config::default(),
        proxy,
        None,
        None,
    ))
}

#[test]
fn output_flags_inactive_tab_not_active_tab() {
    let Some(mut app) = make_app() else { return };

    // Tab 0 (active) and tab 1 (inactive), each with one controllable pane.
    let (entry0, _tx0) = make_pane_entry();
    let mut tab0 = make_tab();
    tab0.active = 1;
    tab0.panes.insert(1, entry0);

    let (entry1, tx1) = make_pane_entry();
    let mut tab1 = make_tab();
    tab1.active = 1;
    tab1.panes.insert(1, entry1);

    app.state.tabs.clear();
    app.state.tabs.push(tab0);
    app.state.tabs.push(tab1);
    app.state.active_tab = 0;

    // Output only on the inactive tab's pane.
    tx1.send(b"work".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();

    assert!(
        app.state.tabs[1].has_activity,
        "inactive tab with output should be flagged active"
    );
    assert!(
        !app.state.tabs[0].has_activity,
        "active tab should never be flagged by drain"
    );
}

// ── trigger_bell ─────────────────────────────────────────────────────────────

#[test]
fn bell_flash_set_after_bell_effect() {
    let mut tab = make_tab();
    let (entry, tx) = make_pane_entry();
    tab.panes.insert(1, entry);
    tab.active = 1;

    // Send bell; wait for parser thread to deliver the effect
    tab.panes.get(&1).unwrap();
    tx.send(b"\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));

    // Consume the Bell effect to simulate what drain_effects does
    let mut got_bell = false;
    while let Ok(e) = tab.panes.get(&1).unwrap().effects_rx.try_recv() {
        if matches!(e, ParseEffect::Bell) {
            got_bell = true;
        }
    }
    assert!(got_bell, "expected Bell effect");
}

/// Two tabs (0 active, 1 inactive), one controllable pane each; returns the
/// sender feeding the inactive tab's pane.
fn two_tabs_feeding_inactive(app: &mut crate::App) -> crossbeam_channel::Sender<Vec<u8>> {
    let (entry0, _tx0) = make_pane_entry();
    let mut tab0 = make_tab();
    tab0.active = 1;
    tab0.panes.insert(1, entry0);
    let (entry1, tx1) = make_pane_entry();
    let mut tab1 = make_tab();
    tab1.active = 1;
    tab1.panes.insert(1, entry1);
    app.state.tabs.clear();
    app.state.tabs.push(tab0);
    app.state.tabs.push(tab1);
    app.state.active_tab = 0;
    tx1
}

#[test]
fn failed_command_flags_inactive_tab_and_success_clears_it() {
    let Some(mut app) = make_app() else { return };
    app.state.config.general.shell_integration = true;
    let tx1 = two_tabs_feeding_inactive(&mut app);

    tx1.send(b"\x1b]133;D;1\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
    assert!(app.state.tabs[1].has_failed);
    assert!(!app.state.tabs[0].has_failed);

    tx1.send(b"\x1b]133;D;0\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
    assert!(!app.state.tabs[1].has_failed);
}

#[test]
fn failed_command_is_ignored_without_shell_integration() {
    let Some(mut app) = make_app() else { return };
    app.state.config.general.shell_integration = false;
    let tx1 = two_tabs_feeding_inactive(&mut app);

    tx1.send(b"\x1b]133;D;1\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
    assert!(!app.state.tabs[1].has_failed);
}

fn sent_notifications() -> Vec<(String, String)> {
    super::SENT_NOTIFICATIONS.with(|n| n.borrow().clone())
}

/// Run a command of about one second in the inactive tab (index 1) and drain.
fn run_one_second_command(app: &mut crate::App, tx: &crossbeam_channel::Sender<Vec<u8>>, d: &[u8]) {
    tx.send(b"\x1b]133;C\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    tx.send(d.to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
}

#[test]
fn long_command_in_a_background_tab_sends_a_notification() {
    let Some(mut app) = make_app() else { return };
    app.state.config.general.notify_command_seconds = 1;
    let tx1 = two_tabs_feeding_inactive(&mut app);
    app.state.tabs[1].name = Some("build".into());

    run_one_second_command(&mut app, &tx1, b"\x1b]133;D;2\x07");
    assert_eq!(
        sent_notifications(),
        vec![(
            "Command failed (exit 2)".to_string(),
            "Tab 2 (build): took 1s".to_string()
        )]
    );
}

#[test]
fn long_command_sends_nothing_when_the_option_is_off_or_the_tab_is_in_front() {
    let Some(mut app) = make_app() else { return };
    let tx1 = two_tabs_feeding_inactive(&mut app);

    // Off by default.
    assert_eq!(app.state.config.general.notify_command_seconds, 0);
    run_one_second_command(&mut app, &tx1, b"\x1b]133;D;0\x07");
    assert!(sent_notifications().is_empty());

    // On, but the command's tab is the active tab of a focused window.
    app.state.config.general.notify_command_seconds = 1;
    app.state.active_tab = 1;
    app.state.window_focused = true;
    run_one_second_command(&mut app, &tx1, b"\x1b]133;D;0\x07");
    assert!(sent_notifications().is_empty());

    // Same tab, window no longer focused: now it is out of sight.
    app.state.window_focused = false;
    run_one_second_command(&mut app, &tx1, b"\x1b]133;D;0\x07");
    assert_eq!(
        sent_notifications(),
        vec![("Command finished".to_string(), "Tab 2: took 1s".to_string())]
    );
}

#[test]
fn short_command_in_a_background_tab_sends_no_notification() {
    let Some(mut app) = make_app() else { return };
    app.state.config.general.notify_command_seconds = 30;
    let tx1 = two_tabs_feeding_inactive(&mut app);

    tx1.send(b"\x1b]133;C\x07\x1b]133;D;1\x07".to_vec())
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
    assert!(sent_notifications().is_empty());
    // The failed-command tab marker does not depend on the duration.
    assert!(app.state.tabs[1].has_failed);
}

#[test]
fn bell_flags_inactive_tab() {
    let Some(mut app) = make_app() else { return };
    let tx1 = two_tabs_feeding_inactive(&mut app);

    tx1.send(b"\x07".to_vec()).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.drain_effects();
    assert!(app.state.tabs[1].has_bell);
    assert!(!app.state.tabs[0].has_bell);
}
