use super::*;
use std::io::Cursor;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o777
}

// ── paths ────────────────────────────────────────────────────────────────────

#[test]
fn socket_dir_prefers_the_runtime_dir() {
    assert_eq!(
        socket_dir(
            Some(Path::new("/run/user/1000")),
            Path::new("/home/u/.config")
        ),
        PathBuf::from("/run/user/1000/mmterm")
    );
}

#[test]
fn socket_dir_falls_back_to_the_config_dir() {
    assert_eq!(
        socket_dir(None, Path::new("/home/u/.config")),
        PathBuf::from("/home/u/.config/mmterm/run")
    );
    // A relative runtime dir is not trusted.
    assert_eq!(
        socket_dir(Some(Path::new("run")), Path::new("/home/u/.config")),
        PathBuf::from("/home/u/.config/mmterm/run")
    );
}

#[test]
fn socket_path_is_per_process() {
    assert_eq!(
        socket_path(Path::new("/d"), 4321),
        PathBuf::from("/d/mmterm-4321.sock")
    );
    assert_ne!(
        socket_path(Path::new("/d"), 1),
        socket_path(Path::new("/d"), 2)
    );
}

#[test]
fn pid_of_socket_reads_back_only_our_names() {
    assert_eq!(pid_of_socket("mmterm-4321.sock"), Some(4321));
    for other in [
        "mmterm-.sock",
        "mmterm-abc.sock",
        "mmterm-12.sock.bak",
        "mmterm-12",
        "other-12.sock",
        "mmterm--1.sock",
        "",
    ] {
        assert_eq!(pid_of_socket(other), None, "{other:?}");
    }
}

// ── prepare_dir ──────────────────────────────────────────────────────────────

#[test]
fn prepare_dir_creates_a_private_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("a").join("run");
    prepare_dir(&dir, current_uid()).unwrap();
    assert!(dir.is_dir());
    assert_eq!(mode(&dir), 0o700);
    // Again on the existing directory: still fine.
    prepare_dir(&dir, current_uid()).unwrap();
    assert_eq!(mode(&dir), 0o700);
}

#[test]
fn prepare_dir_tightens_a_directory_others_could_enter() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("run");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    prepare_dir(&dir, current_uid()).unwrap();
    assert_eq!(mode(&dir), 0o700);
}

#[test]
fn prepare_dir_refuses_a_directory_of_another_user() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("run");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let not_us = current_uid().wrapping_add(1);
    let err = prepare_dir(&dir, not_us).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    // Left exactly as it was.
    assert_eq!(mode(&dir), 0o755);
}

#[test]
fn prepare_dir_refuses_a_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let real = tmp.path().join("real");
    std::fs::create_dir(&real).unwrap();
    let link = tmp.path().join("run");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(prepare_dir(&link, current_uid()).is_err());
}

#[test]
fn prepare_dir_refuses_a_file() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("run");
    std::fs::write(&file, b"").unwrap();
    assert!(prepare_dir(&file, current_uid()).is_err());
}

// ── stale sockets ────────────────────────────────────────────────────────────

#[test]
fn stale_sockets_are_removed_and_the_rest_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for name in [
        "mmterm-100.sock",
        "mmterm-200.sock",
        "mmterm-300.sock",
        "notes.txt",
        "mmterm-x.sock",
    ] {
        std::fs::write(dir.join(name), b"").unwrap();
    }
    let removed = remove_stale_sockets(dir, |pid| pid == 200);
    assert_eq!(removed, 2);
    assert!(!dir.join("mmterm-100.sock").exists());
    assert!(dir.join("mmterm-200.sock").exists()); // its process is alive
    assert!(!dir.join("mmterm-300.sock").exists());
    assert!(dir.join("notes.txt").exists());
    assert!(dir.join("mmterm-x.sock").exists());
}

#[test]
fn stale_cleanup_of_a_missing_directory_is_a_no_op() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(remove_stale_sockets(&tmp.path().join("gone"), |_| false), 0);
}

#[test]
fn this_process_is_alive_and_pid_zero_is_not_a_process() {
    assert!(process_alive(std::process::id()));
    assert!(!process_alive(0));
    assert!(!process_alive(u32::MAX));
}

// ── peers ────────────────────────────────────────────────────────────────────

#[test]
fn only_the_owner_is_allowed() {
    assert!(peer_allowed(Some(501), 501));
    assert!(!peer_allowed(Some(502), 501));
    assert!(!peer_allowed(Some(0), 501)); // not even root: the owner only
    // Unknown peer: the file modes already limited it to the owner.
    assert!(peer_allowed(None, 501));
}

#[test]
fn peer_uid_of_a_local_pair_is_ours() {
    let (a, _b) = UnixStream::pair().unwrap();
    if let Some(uid) = peer_uid(&a) {
        assert_eq!(uid, current_uid());
    }
}

// ── read_request_line ────────────────────────────────────────────────────────

#[test]
fn reads_up_to_the_newline() {
    let mut input = Cursor::new(b"{\"cmd\":\"list\"}\nignored".to_vec());
    assert_eq!(
        read_request_line(&mut input).unwrap(),
        b"{\"cmd\":\"list\"}".to_vec()
    );
}

#[test]
fn end_of_stream_ends_the_line() {
    let mut input = Cursor::new(b"{\"cmd\":\"list\"}".to_vec());
    assert_eq!(
        read_request_line(&mut input).unwrap(),
        b"{\"cmd\":\"list\"}".to_vec()
    );
    let mut empty = Cursor::new(Vec::new());
    assert!(read_request_line(&mut empty).unwrap().is_empty());
}

#[test]
fn a_line_at_the_limit_is_read_and_one_byte_more_is_refused() {
    let mut at_limit = vec![b'a'; MAX_REQUEST_BYTES];
    at_limit.push(b'\n');
    assert_eq!(
        read_request_line(&mut Cursor::new(at_limit)).unwrap().len(),
        MAX_REQUEST_BYTES
    );
    let mut over = vec![b'a'; MAX_REQUEST_BYTES + 1];
    over.push(b'\n');
    let err = read_request_line(&mut Cursor::new(over)).unwrap_err();
    assert!(err.contains("too large"), "{err}");
}

/// A reader that never ends: the limit must stop the read.
struct Endless;
impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        buf.fill(b'a');
        Ok(buf.len())
    }
}

#[test]
fn an_endless_request_is_cut_off_at_the_limit() {
    assert!(read_request_line(&mut Endless).is_err());
}

// ── Server ───────────────────────────────────────────────────────────────────

/// Send one line to the server and return its reply line.
fn ask(path: &Path, line: &str) -> String {
    use std::io::BufRead;
    let mut stream = UnixStream::connect(path).unwrap();
    stream.write_all(line.as_bytes()).unwrap();
    stream.write_all(b"\n").unwrap();
    let mut reply = String::new();
    std::io::BufReader::new(stream)
        .read_line(&mut reply)
        .unwrap();
    reply.trim_end().to_string()
}

/// Answer every queued request with `ok` and its tab set to `tab`, the way
/// the main thread does after a wakeup.
fn answer_all(server: &Server, tab: usize) -> Vec<Request> {
    server
        .take()
        .into_iter()
        .map(|pending| {
            let _ = pending.reply.send(Response::ok().with_tab(tab));
            pending.request
        })
        .collect()
}

#[test]
fn the_socket_is_private_and_removed_on_drop() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    let server = Server::start(path.clone(), || {}).unwrap();
    assert_eq!(server.path(), path);
    assert_eq!(mode(&path), 0o600);
    drop(server);
    assert!(!path.exists());
}

#[test]
fn a_leftover_file_at_the_socket_path_is_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    std::fs::write(&path, b"stale").unwrap();
    let server = Server::start(path.clone(), || {}).unwrap();
    assert_eq!(mode(&path), 0o600);
    drop(server);
}

#[test]
fn a_request_is_queued_the_loop_is_woken_and_the_reply_comes_back() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    let (woken_tx, woken_rx) = mpsc::channel();
    let server = Server::start(path.clone(), move || {
        let _ = woken_tx.send(());
    })
    .unwrap();

    let client_path = path.clone();
    let client = std::thread::spawn(move || ask(&client_path, r#"{"cmd":"focus-tab","tab":2}"#));
    // The listener thread only wakes us; the request is handled here.
    woken_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(answer_all(&server, 2), vec![Request::FocusTab { tab: 2 }]);
    assert_eq!(client.join().unwrap(), r#"{"ok":true,"tab":2}"#);
    assert!(server.take().is_empty());
}

#[test]
fn a_bad_request_is_answered_without_reaching_the_main_thread() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    let (woken_tx, woken_rx) = mpsc::channel();
    let server = Server::start(path.clone(), move || {
        let _ = woken_tx.send(());
    })
    .unwrap();

    let reply = ask(&path, r#"{"cmd":"exec","program":"/bin/sh"}"#);
    assert!(
        reply.starts_with(r#"{"ok":false,"error":"invalid request"#),
        "{reply}"
    );
    let reply = ask(&path, "not json");
    assert!(reply.starts_with(r#"{"ok":false"#), "{reply}");
    let reply = ask(&path, &"a".repeat(MAX_REQUEST_BYTES + 10));
    assert!(reply.contains("too large"), "{reply}");

    assert!(server.take().is_empty());
    assert!(woken_rx.try_recv().is_err());
}

#[test]
fn the_server_keeps_serving_after_a_client_that_sends_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    let (woken_tx, woken_rx) = mpsc::channel();
    let server = Server::start(path.clone(), move || {
        let _ = woken_tx.send(());
    })
    .unwrap();

    drop(UnixStream::connect(&path).unwrap()); // connects and hangs up

    let client_path = path.clone();
    let client = std::thread::spawn(move || ask(&client_path, r#"{"cmd":"list"}"#));
    woken_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(answer_all(&server, 1), vec![Request::List]);
    assert_eq!(client.join().unwrap(), r#"{"ok":true,"tab":1}"#);
}

#[test]
fn nothing_listens_after_the_server_is_dropped() {
    let tmp = tempfile::tempdir().unwrap();
    let path = socket_path(tmp.path(), 1);
    drop(Server::start(path.clone(), || {}).unwrap());
    assert!(UnixStream::connect(&path).is_err());
    // The path can be bound again (the option turned off and on).
    let again = Server::start(path.clone(), || {}).unwrap();
    assert_eq!(mode(&path), 0o600);
    drop(again);
}
