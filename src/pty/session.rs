use crossbeam_channel::Sender;
use portable_pty::{CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread;

pub struct PtySession {
    pub writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child_pid: Option<u32>,
}

/// Classification of a single `Read::read` result from the PTY master.
///
/// The reader loop must distinguish a clean EOF (the shell exited normally and
/// closed its end of the PTY) from a genuine I/O error (e.g. EIO when the shell
/// crashed, EBADF on a closed fd). Collapsing both into a bare `break` discards
/// the cause and makes disconnections invisible under `RUST_LOG`.
#[derive(Debug)]
enum ReadOutcome {
    /// `read` returned 0 bytes — the shell closed the PTY (normal exit).
    Eof,
    /// `read` returned an I/O error — abnormal termination.
    Error(std::io::Error),
    /// `read` returned `n > 0` bytes to forward to the parser.
    Data(usize),
}

/// Maps a raw `read` result to a [`ReadOutcome`]. Pure and side-effect free so
/// the EOF-vs-error distinction can be unit-tested without a live PTY.
fn classify_read(r: std::io::Result<usize>) -> ReadOutcome {
    match r {
        Ok(0) => ReadOutcome::Eof,
        Ok(n) => ReadOutcome::Data(n),
        Err(e) => ReadOutcome::Error(e),
    }
}

/// Body of the PTY reader thread: forward bytes to the parser until EOF, an I/O
/// error, or a closed output channel — logging the cause of every termination.
fn pty_reader_loop(
    mut reader: Box<dyn Read + Send>,
    output_tx: Sender<Vec<u8>>,
    wakeup: Box<dyn Fn() + Send + 'static>,
) {
    let mut buf = [0u8; 4096];
    loop {
        match classify_read(reader.read(&mut buf)) {
            ReadOutcome::Eof => return log::debug!("PTY EOF (shell exited)"),
            ReadOutcome::Error(e) => return log::debug!("PTY read failed: {e}"),
            ReadOutcome::Data(n) if output_tx.send(buf[..n].to_vec()).is_ok() => wakeup(),
            ReadOutcome::Data(_) => return log::debug!("PTY output channel closed"),
        }
    }
}

/// Linux: the kernel exposes each process's CWD as the `/proc/<pid>/cwd` link.
#[cfg(target_os = "linux")]
fn process_cwd(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// macOS has no `/proc`; `proc_pidinfo(PROC_PIDVNODEPATHINFO)` reports the
/// CWD of a process owned by the same user.
#[cfg(target_os = "macos")]
fn process_cwd(pid: u32) -> Option<PathBuf> {
    let mut info = std::mem::MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_vnodepathinfo>()).ok()?;
    // SAFETY: `info` is a writable buffer of exactly `size` bytes, and the
    // kernel writes at most `size` bytes into it.
    let written = unsafe {
        libc::proc_pidinfo(
            libc::c_int::try_from(pid).ok()?,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if written != size {
        return None; // process gone, or not ours to inspect
    }
    // SAFETY: the kernel filled the whole struct (`written == size`), and the
    // buffer was zero-initialised, so every byte is initialised.
    let info = unsafe { info.assume_init() };
    let path = &info.pvi_cdir.vip_path;
    // SAFETY: `vip_path` is one contiguous MAXPATHLEN byte buffer (libc models
    // it as a nested array); reading it as bytes stays inside the field.
    let bytes = unsafe {
        std::slice::from_raw_parts(path.as_ptr().cast::<u8>(), std::mem::size_of_val(path))
    };
    path_from_c_buffer(bytes)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn process_cwd(_pid: u32) -> Option<PathBuf> {
    None
}

/// Decode a NUL-terminated path from a fixed-size kernel buffer. An empty
/// path (the kernel reported nothing) is `None`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn path_from_c_buffer(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&bytes[..len])))
}

/// A program other than the shell that owns the foreground of a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundProgram {
    /// Its process name, when the platform reports one.
    pub name: Option<String>,
}

/// The process group in the foreground of the terminal, when it is not the
/// shell's own. The shell leads its session, so its process group id is its
/// pid: while it waits at the prompt the foreground group is that pid, and a
/// job it starts runs in a group of its own. `None` when either side is
/// unknown, so a failed lookup never reports a running program.
fn foreground_other_than_shell(
    shell_pid: Option<u32>,
    foreground_pgid: Option<libc::pid_t>,
) -> Option<libc::pid_t> {
    let shell = libc::pid_t::try_from(shell_pid?).ok()?;
    let foreground = foreground_pgid.filter(|&pgid| pgid > 0)?;
    (foreground != shell).then_some(foreground)
}

/// Linux: `/proc/<pid>/comm` holds the process name followed by a newline.
#[cfg(target_os = "linux")]
fn process_name(pid: libc::pid_t) -> Option<String> {
    let comm = std::fs::read(format!("/proc/{pid}/comm")).ok()?;
    name_from_c_buffer(&comm)
}

/// macOS: `proc_name` reports the name of a process owned by the same user.
#[cfg(target_os = "macos")]
fn process_name(pid: libc::pid_t) -> Option<String> {
    let mut buf = [0u8; 256];
    let size = u32::try_from(buf.len()).ok()?;
    // SAFETY: `buf` is a writable buffer of exactly `size` bytes, and the
    // kernel writes at most `size` bytes into it.
    let written = unsafe { libc::proc_name(pid, buf.as_mut_ptr().cast(), size) };
    let len = usize::try_from(written).ok()?.min(buf.len());
    name_from_c_buffer(&buf[..len])
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn process_name(_pid: libc::pid_t) -> Option<String> {
    None
}

/// Decode a process name from a kernel buffer: it ends at the first NUL or
/// newline. Control characters are dropped (the name is drawn in a dialog) and
/// an empty name is `None`.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
fn name_from_c_buffer(bytes: &[u8]) -> Option<String> {
    let len = bytes
        .iter()
        .position(|&b| b == 0 || b == b'\n')
        .unwrap_or(bytes.len());
    let name: String = String::from_utf8_lossy(&bytes[..len])
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Shells known to accept `-l` as "start as a login shell".
const LOGIN_FLAG_SHELLS: &[&str] = &[
    "zsh", "bash", "sh", "dash", "ksh", "mksh", "fish", "tcsh", "csh", "nu", "xonsh",
];

/// Whether panes start their shell as a login shell. macOS terminals do: a GUI
/// app inherits launchd's bare environment, and the user's `PATH` (Homebrew
/// included) is set up in login files such as `~/.zprofile`. On Linux the
/// session's login already ran them, so shells stay non-login there.
fn starts_login_shells() -> bool {
    cfg!(target_os = "macos")
}

/// The flag that makes `shell` a login shell, or `None` when `login` is off or
/// the program is not a shell known to take `-l` (it might reject the flag).
fn login_flag(shell: &str, login: bool) -> Option<&'static str> {
    if !login {
        return None;
    }
    let name = std::path::Path::new(shell).file_name()?.to_str()?;
    LOGIN_FLAG_SHELLS.contains(&name).then_some("-l")
}

impl PtySession {
    #[allow(dead_code)]
    pub fn spawn(cols: u16, rows: u16, output_tx: Sender<Vec<u8>>) -> anyhow::Result<Self> {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self::spawn_with_shell(cols, rows, output_tx, &shell, None, Box::new(|| {}))
    }

    pub fn spawn_with_shell(
        cols: u16,
        rows: u16,
        output_tx: Sender<Vec<u8>>,
        shell: &str,
        cwd: Option<&PathBuf>,
        wakeup: Box<dyn Fn() + Send + 'static>,
    ) -> anyhow::Result<Self> {
        let pty_system = NativePtySystem::default();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let portable_pty::PtyPair { master, slave } = pair;

        let mut cmd = CommandBuilder::new(shell);
        if let Some(flag) = login_flag(shell, starts_login_shells()) {
            cmd.arg(flag);
        }
        cmd.env("TERM", "xterm-256color");
        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }

        let mut child = slave.spawn_command(cmd)?;
        let child_pid = child.process_id();

        // Drop the slave fd now — once the shell process exits and closes its
        // copy, the master reader will get EIO/EOF, which lets us detect exit.
        drop(slave);

        // --- Zombie reaper ---
        // A process becomes a zombie (state Z in /proc/<pid>/status) when it
        // exits but its parent has not yet called waitpid(2) to collect the
        // exit status.  The kernel keeps the process table entry alive until
        // the parent reaps it, so an un-reaped child occupies a PID slot
        // indefinitely.
        //
        // In mmterm each tab and each pane split spawns one child shell.
        // Without an explicit wait the shells linger as zombies for the entire
        // lifetime of the application.
        //
        // We cannot call wait() on the main thread (it would block the event
        // loop) and we do not own a SIGCHLD handler, so we dedicate one
        // lightweight thread per session whose only job is to block on
        // child.wait() and then exit.  The thread is cheap — it spends almost
        // all of its life parked in the kernel — and it guarantees the child
        // is reaped promptly when the shell exits for any reason (user `exit`,
        // Ctrl-D, pane close, tab close, or crash).
        thread::spawn(move || {
            let _ = child.wait();
        });

        let reader = master.try_clone_reader()?;
        thread::spawn(move || pty_reader_loop(reader, output_tx, wakeup));

        let writer = master.take_writer()?;

        Ok(Self {
            writer,
            master,
            child_pid,
        })
    }

    /// Returns the OS PID of the child shell, if known.
    pub fn pid(&self) -> Option<u32> {
        self.child_pid
    }

    /// Returns the CWD of the shell process, if the platform can report it.
    pub fn cwd(&self) -> Option<PathBuf> {
        process_cwd(self.child_pid?)
    }

    /// The program running in the foreground of this pane, when it is not the
    /// shell itself: an editor, a build, a remote session. `None` while the
    /// shell waits at its prompt, and when the foreground cannot be determined.
    pub fn foreground_program(&self) -> Option<ForegroundProgram> {
        let pgid = foreground_other_than_shell(self.child_pid, self.master.process_group_leader())?;
        Some(ForegroundProgram {
            name: process_name(pgid),
        })
    }

    pub fn write_input(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(data)?;
        self.writer.flush()
    }

    pub fn resize(&self, cols: u16, rows: u16) -> anyhow::Result<()> {
        self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "session_test.rs"]
mod tests;
