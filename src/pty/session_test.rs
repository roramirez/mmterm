use crossbeam_channel::unbounded;
use std::time::{Duration, Instant};

use super::{
    PtySession, ReadOutcome, classify_read, foreground_other_than_shell, login_flag,
    name_from_c_buffer, path_from_c_buffer, process_name,
};

/// Regression: the reader loop must distinguish a clean EOF (`Ok(0)`) from a
/// genuine I/O error (`Err(_)`). The previous `Ok(0) | Err(_) => break` arm
/// collapsed both, so the disconnection cause was lost. `classify_read` keeps
/// them as separate variants.
#[test]
fn classify_read_distinguishes_eof_error_and_data() {
    assert!(
        matches!(classify_read(Ok(0)), ReadOutcome::Eof),
        "zero-length read must be EOF, not an error"
    );
    assert!(
        matches!(classify_read(Ok(5)), ReadOutcome::Data(5)),
        "non-zero read must carry the byte count"
    );
    let err = std::io::Error::from_raw_os_error(libc_eio());
    match classify_read(Err(err)) {
        ReadOutcome::Error(_) => {}
        other => panic!("I/O error must classify as Error, got {other:?}"),
    }
}

/// EIO (5) — the error a crashed shell produces on the master fd. Hardcoded to
/// avoid a `libc` dependency just for the constant.
fn libc_eio() -> i32 {
    5
}

#[test]
fn spawn_with_shell_succeeds_with_bin_true() {
    let (tx, _rx) = unbounded();
    let session = PtySession::spawn_with_shell(80, 24, tx, "/bin/true", None, Box::new(|| {}));
    assert!(
        session.is_ok(),
        "spawn_with_shell failed: {:?}",
        session.err()
    );
}

#[test]
fn write_bytes_after_spawn_does_not_panic() {
    let (tx, _rx) = unbounded();
    let mut session = PtySession::spawn_with_shell(80, 24, tx, "/bin/sh", None, Box::new(|| {}))
        .expect("spawn failed");
    // Writing to a live shell; ignore errors (shell may exit before write).
    let _ = session.write_input(b"exit\n");
}

#[test]
fn resize_after_spawn_does_not_panic() {
    let (tx, _rx) = unbounded();
    let session = PtySession::spawn_with_shell(80, 24, tx, "/bin/sh", None, Box::new(|| {}))
        .expect("spawn failed");
    let result = session.resize(120, 40);
    assert!(result.is_ok(), "resize failed: {:?}", result.err());
}

#[test]
fn spawn_default_uses_env_shell() {
    let (tx, _rx) = unbounded();
    // spawn() derives the shell from $SHELL; allow failure when $SHELL is unset.
    let _ = PtySession::spawn(80, 24, tx);
}

#[test]
fn spawn_with_cwd_sets_working_directory() {
    let (tx, _rx) = unbounded();
    let cwd = std::path::PathBuf::from("/tmp");
    let result = PtySession::spawn_with_shell(80, 24, tx, "/bin/sh", Some(&cwd), Box::new(|| {}));
    assert!(result.is_ok(), "spawn with cwd failed: {:?}", result.err());
}

#[test]
fn cwd_returns_path_or_none_after_spawn() {
    let (tx, _rx) = unbounded();
    let session = PtySession::spawn_with_shell(80, 24, tx, "/bin/sh", None, Box::new(|| {}))
        .expect("spawn failed");
    // May return None on non-Linux; just assert no panic.
    let _ = session.cwd();
}

/// The reader thread must terminate (not hang) when the shell exits and the
/// PTY reaches EOF. We spawn `/bin/true` (exits immediately) keeping the
/// receiver alive, then drain it: the channel's senders are all owned by the
/// reader thread, so once that thread breaks out of its loop and drops the
/// sender, `recv` returns `Err`. Reaching that within the deadline proves the
/// loop exited on EOF rather than spinning or blocking.
#[test]
fn reader_thread_exits_on_pty_eof() {
    let (tx, rx) = unbounded::<Vec<u8>>();
    let session = PtySession::spawn_with_shell(80, 24, tx, "/bin/true", None, Box::new(|| {}))
        .expect("spawn failed");
    // Keep the session (and thus the master) alive until the child has exited.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(_) => {} // drain any startup bytes
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break, // reader thread ended
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                assert!(
                    Instant::now() < deadline,
                    "reader thread did not terminate after PTY EOF within 5s"
                );
            }
        }
    }
    drop(session);
}

/// Verify that a child process does not become a zombie after it exits.
///
/// Without the reaper thread in `spawn_with_shell`, every shell spawned for a
/// tab or pane split would remain in state Z (zombie) in the kernel's process
/// table until mmterm itself exited.  This test spawns `/bin/true` (exits
/// immediately), then polls `/proc/<pid>/status` until the entry disappears or
/// up to a 2-second deadline.  Finding state `Z` at any point is a failure;
/// a missing `/proc` entry means the process was fully reaped.
///
/// Only meaningful on Linux where `/proc` is available; the test is a no-op on
/// other platforms.
#[test]
#[cfg(target_os = "linux")]
fn no_zombie_after_child_exits() {
    let (tx, _rx) = unbounded();
    let session = PtySession::spawn_with_shell(80, 24, tx, "/bin/true", None, Box::new(|| {}))
        .expect("spawn failed");

    let pid = match session.pid() {
        Some(p) => p,
        None => return, // PID unavailable — skip
    };

    let status_path = format!("/proc/{pid}/status");
    let deadline = Instant::now() + Duration::from_secs(2);

    // Poll until the /proc entry disappears (fully reaped) or the deadline.
    // A transient Z state while the reaper thread is being scheduled is
    // acceptable; we only fail if the process is still a zombie at deadline.
    loop {
        let last_zombie = match std::fs::read_to_string(&status_path) {
            Err(_) => return, // /proc entry gone — process fully reaped, test passes.
            Ok(contents) => contents
                .lines()
                .find(|l| l.starts_with("State:"))
                .map(|l| l.contains('Z'))
                .unwrap_or(false),
        };

        if Instant::now() >= deadline {
            assert!(
                !last_zombie,
                "child process {pid} is still a zombie after 2 seconds — reaper thread did not call wait()"
            );
            return;
        }

        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The shell's working directory must be readable on every supported platform:
/// new panes inherit it and session restore saves it. macOS has no `/proc`, so
/// it used to come back `None` there and every pane reopened in `$HOME`.
#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cwd_reports_the_directory_the_shell_started_in() {
    let dir = tempfile::tempdir().expect("tempdir");
    let expected = dir.path().canonicalize().expect("canonicalize");
    let (tx, _rx) = unbounded();
    let session =
        PtySession::spawn_with_shell(80, 24, tx, "/bin/sh", Some(&expected), Box::new(|| {}))
            .expect("spawn failed");

    // The child chdirs between fork and exec, so poll briefly.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let cwd = session.cwd().and_then(|p| p.canonicalize().ok());
        if cwd.as_deref() == Some(expected.as_path()) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "cwd() returned {cwd:?}, expected {expected:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn cwd_is_none_for_a_process_that_does_not_exist() {
    // No process has this PID; neither backend can resolve it.
    assert_eq!(super::process_cwd(u32::MAX), None);
}

#[test]
fn path_from_c_buffer_stops_at_the_first_nul() {
    let mut buf = [0u8; 32];
    buf[..4].copy_from_slice(b"/tmp");
    buf[10] = b'x'; // stale bytes after the terminator must be ignored
    assert_eq!(
        path_from_c_buffer(&buf),
        Some(std::path::PathBuf::from("/tmp"))
    );
}

#[test]
fn path_from_c_buffer_rejects_an_empty_path() {
    assert_eq!(path_from_c_buffer(&[0u8; 16]), None);
}

#[test]
fn path_from_c_buffer_accepts_a_buffer_without_terminator() {
    assert_eq!(
        path_from_c_buffer(b"/a/b"),
        Some(std::path::PathBuf::from("/a/b"))
    );
}

// ── Login shell ──────────────────────────────────────────────────────────────

#[test]
fn login_flag_is_added_for_known_shells() {
    for shell in [
        "/bin/zsh",
        "/bin/bash",
        "/bin/sh",
        "/opt/homebrew/bin/fish",
        "/usr/local/bin/nu",
        "zsh",
    ] {
        assert_eq!(login_flag(shell, true), Some("-l"), "{shell}");
    }
}

#[test]
fn login_flag_is_skipped_when_login_shells_are_off() {
    assert_eq!(login_flag("/bin/zsh", false), None);
    assert_eq!(login_flag("/bin/bash", false), None);
}

#[test]
fn login_flag_is_skipped_for_programs_that_may_reject_it() {
    // Not shells, or shells with no `-l`: passing the flag could make them exit.
    for program in [
        "/usr/bin/true",
        "/usr/bin/python3",
        "/usr/local/bin/elvish",
        "",
        "/",
    ] {
        assert_eq!(login_flag(program, true), None, "{program:?}");
    }
    // Only the file name counts, not a directory that happens to match.
    assert_eq!(login_flag("/opt/zsh/bin/htop", true), None);
}

/// End to end on macOS: the spawned shell must report itself as a login shell.
#[test]
#[cfg(target_os = "macos")]
fn shell_starts_as_a_login_shell_on_macos() {
    let (tx, rx) = unbounded::<Vec<u8>>();
    let mut session = PtySession::spawn_with_shell(80, 24, tx, "/bin/bash", None, Box::new(|| {}))
        .expect("spawn failed");
    // The quotes keep the marker out of the echoed command line.
    session
        .write_input(b"shopt -q login_shell && echo \"is-\"login || echo \"not-\"login\n")
        .expect("write failed");

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut seen = String::new();
    while Instant::now() < deadline {
        if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(100)) {
            seen.push_str(&String::from_utf8_lossy(&chunk));
        }
        if seen.contains("is-login") {
            return;
        }
        assert!(!seen.contains("not-login"), "shell is not a login shell");
    }
    panic!("no answer from the shell; output so far: {seen:?}");
}

// ── foreground program ────────────────────────────────────────────────────────

#[test]
fn shell_in_the_foreground_is_not_a_running_program() {
    assert_eq!(foreground_other_than_shell(Some(4242), Some(4242)), None);
}

#[test]
fn another_process_group_in_the_foreground_is_a_running_program() {
    assert_eq!(
        foreground_other_than_shell(Some(4242), Some(4300)),
        Some(4300)
    );
}

#[test]
fn unknown_foreground_or_shell_never_reports_a_running_program() {
    assert_eq!(foreground_other_than_shell(Some(4242), None), None);
    assert_eq!(foreground_other_than_shell(None, Some(4300)), None);
    assert_eq!(foreground_other_than_shell(None, None), None);
    // tcgetpgrp reports failure as -1, and 0 is not a process group.
    assert_eq!(foreground_other_than_shell(Some(4242), Some(-1)), None);
    assert_eq!(foreground_other_than_shell(Some(4242), Some(0)), None);
    // A pid that does not fit the platform's pid type cannot be compared.
    assert_eq!(foreground_other_than_shell(Some(u32::MAX), Some(7)), None);
}

#[test]
fn name_from_c_buffer_stops_at_nul_or_newline() {
    assert_eq!(name_from_c_buffer(b"vim\0garbage"), Some("vim".to_string()));
    assert_eq!(name_from_c_buffer(b"cargo\n"), Some("cargo".to_string()));
    assert_eq!(name_from_c_buffer(b"top"), Some("top".to_string()));
}

#[test]
fn name_from_c_buffer_rejects_an_empty_name() {
    assert_eq!(name_from_c_buffer(b""), None);
    assert_eq!(name_from_c_buffer(b"\0vim"), None);
    assert_eq!(name_from_c_buffer(b"  \n"), None);
}

#[test]
fn name_from_c_buffer_drops_control_characters() {
    assert_eq!(
        name_from_c_buffer(b"my\x1b[31mprog\x07"),
        Some("my[31mprog".to_string())
    );
}

#[test]
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn process_name_reports_a_name_for_a_live_process() {
    let pid = libc::pid_t::try_from(std::process::id()).expect("pid fits pid_t");
    let name = process_name(pid).expect("the test process has a name");
    assert!(!name.is_empty());
}

#[test]
fn process_name_is_none_for_a_process_that_does_not_exist() {
    assert_eq!(process_name(libc::pid_t::MAX), None);
}
