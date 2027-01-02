//! The listening side of remote control: where the socket lives, who may
//! open it, and the thread that reads requests and hands them to the main
//! thread.
//!
//! Access is limited to the user who owns the window, three times over: the
//! directory is `0700`, the socket is `0600`, and the uid of each peer is
//! checked where the platform reports it.

use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use super::{MAX_REQUEST_BYTES, Request, Response, parse_request};

/// How long a client may take to send its request line.
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// How long the listener waits for the main thread to answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

const SOCKET_PREFIX: &str = "mmterm-";
const SOCKET_SUFFIX: &str = ".sock";

/// Directory that holds the sockets: `<runtime_dir>/mmterm` when the session
/// has a runtime directory (`$XDG_RUNTIME_DIR`, absolute), otherwise
/// `<config_dir>/mmterm/run`.
pub fn socket_dir(runtime_dir: Option<&Path>, config_dir: &Path) -> PathBuf {
    match runtime_dir {
        Some(dir) if dir.is_absolute() => dir.join("mmterm"),
        _ => config_dir.join("mmterm").join("run"),
    }
}

/// The socket directory for this process, from the environment.
pub fn default_socket_dir() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let config = dirs_next::config_dir().unwrap_or_else(|| PathBuf::from("."));
    socket_dir(runtime.as_deref(), &config)
}

/// One socket per process: `mmterm-<pid>.sock`.
pub fn socket_path(dir: &Path, pid: u32) -> PathBuf {
    dir.join(format!("{SOCKET_PREFIX}{pid}{SOCKET_SUFFIX}"))
}

/// The pid in a socket file name, or `None` when the file is not one of ours.
pub fn pid_of_socket(file_name: &str) -> Option<u32> {
    file_name
        .strip_prefix(SOCKET_PREFIX)?
        .strip_suffix(SOCKET_SUFFIX)?
        .parse()
        .ok()
}

/// The effective uid of this process.
pub fn current_uid() -> u32 {
    // SAFETY: geteuid has no arguments, no failure mode and no side effects.
    unsafe { libc::geteuid() }
}

/// Make sure `dir` exists as a real directory owned by `uid` that nobody
/// else can enter. A directory created here is `0700`; an existing one that
/// is ours but looser is tightened; one that is a symlink, not a directory
/// or owned by someone else is refused.
pub fn prepare_dir(dir: &Path, uid: u32) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let meta = std::fs::symlink_metadata(dir)?;
    if !meta.file_type().is_dir() {
        return Err(io::Error::other(format!(
            "{} is not a directory",
            dir.display()
        )));
    }
    if meta.uid() != uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} belongs to another user", dir.display()),
        ));
    }
    if meta.mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Delete the sockets in `dir` whose process is gone (a crash or a kill
/// leaves the file behind). Files that are not `mmterm-<pid>.sock` are left
/// alone. Returns how many were removed.
pub fn remove_stale_sockets(dir: &Path, alive: impl Fn(u32) -> bool) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(pid_of_socket)
                .is_some_and(|pid| !alive(pid))
        })
        .filter(|entry| std::fs::remove_file(entry.path()).is_ok())
        .count()
}

/// Whether a process with this pid exists (ours or not).
pub fn process_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // SAFETY: signal 0 sends nothing; kill only checks that the pid exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// The uid of the process on the other end, where the platform reports it.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn peer_uid(stream: &UnixStream) -> Option<u32> {
    use std::os::unix::io::AsRawFd;
    let mut cred = std::mem::MaybeUninit::<libc::ucred>::zeroed();
    let mut len = libc::socklen_t::try_from(std::mem::size_of::<libc::ucred>()).ok()?;
    // SAFETY: `cred` is a writable buffer of `len` bytes; the kernel writes
    // at most `len` bytes and updates `len`.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            cred.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return None;
    }
    // SAFETY: zero-initialised and filled by the kernel on success.
    Some(unsafe { cred.assume_init() }.uid)
}

/// The uid of the process on the other end, where the platform reports it.
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
pub fn peer_uid(stream: &UnixStream) -> Option<u32> {
    use std::os::unix::io::AsRawFd;
    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    // SAFETY: both pointers are valid for writes for the duration of the call.
    let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    (rc == 0).then_some(uid)
}

/// No way to ask on this platform: the file modes are the only guard.
#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
)))]
pub fn peer_uid(_stream: &UnixStream) -> Option<u32> {
    None
}

/// Whether a connection is served. Only the user who owns the window; a peer
/// whose uid the platform cannot report got through the `0700` directory and
/// the `0600` socket, which only that user can.
pub fn peer_allowed(peer: Option<u32>, owner: u32) -> bool {
    peer.is_none_or(|uid| uid == owner)
}

/// Read the request line: everything up to the first newline (or the end of
/// the stream), at most [`MAX_REQUEST_BYTES`]. A longer line is an error and
/// the rest is not read.
pub fn read_request_line(reader: &mut impl Read) -> Result<Vec<u8>, String> {
    let mut line = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => return Ok(line),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("request not read: {e}")),
        };
        let chunk = &buf[..n];
        let (part, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(end) => (&chunk[..end], true),
            None => (chunk, false),
        };
        if line.len() + part.len() > MAX_REQUEST_BYTES {
            return Err(format!(
                "request too large (limit {MAX_REQUEST_BYTES} bytes)"
            ));
        }
        line.extend_from_slice(part);
        if done {
            return Ok(line);
        }
    }
}

/// A request waiting for the main thread.
pub struct Pending {
    pub request: Request,
    /// Where the main thread sends the reply.
    pub reply: mpsc::Sender<Response>,
    /// Set by the listener when it stopped waiting; the main thread then
    /// skips the request instead of running it after the client was told it
    /// timed out.
    pub abandoned: Arc<AtomicBool>,
}

type Queue = Arc<Mutex<Vec<Pending>>>;

/// The listening socket and its thread. Dropping it stops the thread and
/// removes the socket file.
pub struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
    queue: Queue,
}

impl Server {
    /// Bind `path` (mode `0600`) and start accepting. `wake` is called from
    /// the listener thread after each request is queued; it must only nudge
    /// the event loop.
    pub fn start(path: PathBuf, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        // A file left at our own path belongs to a dead process that had the
        // same pid.
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let listener = UnixListener::bind(&path)?;
        if let Err(e) = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)) {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let queue: Queue = Arc::new(Mutex::new(Vec::new()));
        let owner = current_uid();
        let (thread_stop, thread_queue) = (stop.clone(), queue.clone());
        std::thread::Builder::new()
            .name("remote-control".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if thread_stop.load(Ordering::Acquire) {
                        break;
                    }
                    match stream {
                        Ok(stream) => serve(stream, owner, &thread_queue, &wake),
                        Err(e) => log::debug!("remote control: accept failed: {e}"),
                    }
                }
            })
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&path);
            })?;
        Ok(Self { path, stop, queue })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Remove and return the requests queued since the last call, oldest
    /// first.
    pub fn take(&self) -> Vec<Pending> {
        self.queue
            .lock()
            .map(|mut pending| std::mem::take(&mut *pending))
            .unwrap_or_default()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Wake the thread out of `accept` so it sees the flag and ends.
        let _ = UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Serve one connection: check the peer, read one request, queue it for the
/// main thread, write the reply.
fn serve(mut stream: UnixStream, owner: u32, queue: &Queue, wake: &impl Fn()) {
    if !peer_allowed(peer_uid(&stream), owner) {
        log::warn!("remote control: connection from another user refused");
        return;
    }
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
    let response = match read_request_line(&mut stream).and_then(|line| parse_request(&line)) {
        Ok(request) => dispatch(request, queue, wake),
        Err(message) => Response::error(message),
    };
    let mut line = response.to_line();
    line.push('\n');
    if let Err(e) = stream.write_all(line.as_bytes()) {
        log::debug!("remote control: reply not written: {e}");
    }
}

/// Queue a request, wake the main thread and wait for its reply.
fn dispatch(request: Request, queue: &Queue, wake: &impl Fn()) -> Response {
    let (reply, rx) = mpsc::channel();
    let abandoned = Arc::new(AtomicBool::new(false));
    match queue.lock() {
        Ok(mut pending) => pending.push(Pending {
            request,
            reply,
            abandoned: abandoned.clone(),
        }),
        Err(_) => return Response::error("remote control is unavailable"),
    }
    wake();
    rx.recv_timeout(REPLY_TIMEOUT).unwrap_or_else(|_| {
        abandoned.store(true, Ordering::Release);
        Response::error("mmterm did not answer in time")
    })
}

/// The socket path handed to the shells of new panes as `MMTERM_SOCKET`;
/// `None` while remote control is off.
static EXPORTED: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_exported_socket(path: Option<PathBuf>) {
    if let Ok(mut exported) = EXPORTED.lock() {
        *exported = path;
    }
}

pub fn exported_socket() -> Option<PathBuf> {
    EXPORTED.lock().ok().and_then(|exported| exported.clone())
}

#[cfg(test)]
#[path = "socket_test.rs"]
mod tests;
