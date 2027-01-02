//! `mmterm ctl <command>`: the client side of remote control. Sends one
//! request to a running mmterm and prints its JSON reply.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Request, Response, SOCKET_ENV, SplitSide, encode_request};

/// Longest reply line read back (a `list` of many tabs is far below this).
const MAX_REPLY_BYTES: u64 = 4 * 1024 * 1024;
/// How long to wait for the reply.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

pub const USAGE: &str = "Usage: mmterm ctl [--socket <path>] <command>

Control a running mmterm whose config has `general.remote_control = true`.
The socket is taken from --socket, or from $MMTERM_SOCKET, which mmterm sets
in the shells it starts. The JSON reply is printed on stdout; the exit status
is 0 when the command succeeded.

Commands:
  list                         Tabs and panes: numbers, ids, names, cwd, active
  new-tab [--cwd <dir>]        Open a tab (in <dir> when given)
  focus-tab <n>                Bring tab <n> to the front (1 = first)
  split <right|down>           Split the active pane
  send-text [--pane <id>] [--] <text>
                               Type <text> into the active pane, or pane <id>,
                               as a paste would
  rename-tab <name>            Name the active tab (empty name removes it)";

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Help,
    Send {
        /// `--socket <path>`, when given.
        socket: Option<PathBuf>,
        request: Request,
    },
}

/// `true` when the process was started as `mmterm ctl ...`.
pub fn is_ctl(args: &[String]) -> bool {
    args.get(1).is_some_and(|a| a == "ctl")
}

/// Parse the arguments that follow `ctl`. `cwd` is the client's working
/// directory: a relative `--cwd` is resolved against it, because the server
/// has a different one.
pub fn parse_args(args: &[String], cwd: &Path) -> Result<Invocation, String> {
    let mut socket = None;
    let mut rest = args;
    // Options of `ctl` itself come before the command.
    loop {
        match rest.first().map(String::as_str) {
            Some("--help" | "-h") => return Ok(Invocation::Help),
            Some("--socket") => {
                let path = rest.get(1).ok_or("--socket needs a path")?;
                socket = Some(PathBuf::from(path));
                rest = &rest[2..];
            }
            Some(arg) if arg.starts_with("--socket=") => {
                socket = Some(PathBuf::from(&arg["--socket=".len()..]));
                rest = &rest[1..];
            }
            _ => break,
        }
    }
    let Some((command, operands)) = rest.split_first() else {
        return Err("missing command".to_string());
    };
    let request = match command.as_str() {
        "help" => return Ok(Invocation::Help),
        "list" => {
            no_operands("list", operands)?;
            Request::List
        }
        "new-tab" => parse_new_tab(operands, cwd)?,
        "focus-tab" => parse_focus_tab(operands)?,
        "split" => parse_split(operands)?,
        "send-text" => parse_send_text(operands)?,
        "rename-tab" => Request::RenameTab {
            name: text_operand(operands),
        },
        other => return Err(format!("unknown command: {other}")),
    };
    Ok(Invocation::Send { socket, request })
}

fn no_operands(command: &str, operands: &[String]) -> Result<(), String> {
    match operands.first() {
        None => Ok(()),
        Some(extra) => Err(format!("{command}: unexpected argument: {extra}")),
    }
}

fn parse_new_tab(operands: &[String], cwd: &Path) -> Result<Request, String> {
    let dir = match operands {
        [] => return Ok(Request::NewTab { cwd: None }),
        [flag, dir] if flag == "--cwd" => dir.as_str(),
        [arg] if arg.starts_with("--cwd=") => &arg["--cwd=".len()..],
        [flag] if flag == "--cwd" => return Err("new-tab: --cwd needs a directory".to_string()),
        [other, ..] => return Err(format!("new-tab: unexpected argument: {other}")),
    };
    if dir.is_empty() {
        return Err("new-tab: --cwd needs a directory".to_string());
    }
    let absolute = cwd.join(dir); // `join` keeps an absolute `dir` as it is
    Ok(Request::NewTab {
        cwd: Some(absolute.to_string_lossy().into_owned()),
    })
}

fn parse_focus_tab(operands: &[String]) -> Result<Request, String> {
    let [n] = operands else {
        return Err("focus-tab: expected one tab number".to_string());
    };
    match n.parse::<usize>() {
        Ok(tab) if tab >= 1 => Ok(Request::FocusTab { tab }),
        _ => Err(format!("focus-tab: not a tab number: {n}")),
    }
}

fn parse_split(operands: &[String]) -> Result<Request, String> {
    let dir = match operands {
        [dir] if dir == "right" => SplitSide::Right,
        [dir] if dir == "down" => SplitSide::Down,
        _ => return Err("split: expected right or down".to_string()),
    };
    Ok(Request::Split { dir })
}

fn parse_send_text(operands: &[String]) -> Result<Request, String> {
    let mut pane = None;
    let mut rest = operands;
    loop {
        match rest.first().map(String::as_str) {
            Some("--pane") => {
                let id = rest.get(1).ok_or("send-text: --pane needs a pane id")?;
                pane = Some(parse_pane(id)?);
                rest = &rest[2..];
            }
            Some(arg) if arg.starts_with("--pane=") => {
                pane = Some(parse_pane(&arg["--pane=".len()..])?);
                rest = &rest[1..];
            }
            // Everything after `--` is text, even if it looks like an option.
            Some("--") => {
                rest = &rest[1..];
                break;
            }
            _ => break,
        }
    }
    if rest.is_empty() {
        return Err("send-text: missing text".to_string());
    }
    Ok(Request::SendText {
        text: text_operand(rest),
        pane,
    })
}

fn parse_pane(id: &str) -> Result<usize, String> {
    id.parse()
        .map_err(|_| format!("send-text: not a pane id: {id}"))
}

/// Several words are one text, joined by single spaces, as a shell's `echo`
/// would print them.
fn text_operand(words: &[String]) -> String {
    words.join(" ")
}

/// The socket to talk to: `--socket` wins over `$MMTERM_SOCKET`.
pub fn resolve_socket(flag: Option<PathBuf>, env: Option<PathBuf>) -> Result<PathBuf, String> {
    flag.or(env).filter(|p| !p.as_os_str().is_empty()).ok_or_else(|| {
        format!(
            "no socket: run inside an mmterm with general.remote_control = true (it sets ${SOCKET_ENV}), or pass --socket <path>"
        )
    })
}

/// Send one request and return the reply line (newline removed).
pub fn exchange(socket: &Path, request: &Request) -> Result<String, String> {
    let mut line = encode_request(request)?;
    line.push('\n');
    let mut stream = UnixStream::connect(socket)
        .map_err(|e| format!("cannot connect to {}: {e}", socket.display()))?;
    let _ = stream.set_read_timeout(Some(REPLY_TIMEOUT));
    let _ = stream.set_write_timeout(Some(REPLY_TIMEOUT));
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("request not sent: {e}"))?;
    let mut reply = String::new();
    BufReader::new(std::io::Read::take(stream, MAX_REPLY_BYTES))
        .read_line(&mut reply)
        .map_err(|e| format!("no reply: {e}"))?;
    let reply = reply.trim_end().to_string();
    if reply.is_empty() {
        return Err("no reply (connection closed)".to_string());
    }
    Ok(reply)
}

/// Exit status for a reply line: 0 when the server said `ok`, 1 otherwise.
pub fn exit_code_for_reply(reply: &str) -> u8 {
    match serde_json::from_str::<Response>(reply) {
        Ok(response) if response.ok => 0,
        _ => 1,
    }
}

/// Run `mmterm ctl` with the arguments that follow `ctl`. Returns the exit
/// status: 0 success, 1 the command failed, 2 bad usage.
pub fn run(args: &[String]) -> u8 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let (socket, request) = match parse_args(args, &cwd) {
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            return 0;
        }
        Ok(Invocation::Send { socket, request }) => (socket, request),
        Err(message) => {
            eprintln!("mmterm ctl: {message}\n\n{USAGE}");
            return 2;
        }
    };
    let env = std::env::var_os(SOCKET_ENV).map(PathBuf::from);
    let reply = resolve_socket(socket, env).and_then(|path| exchange(&path, &request));
    match reply {
        Ok(reply) => {
            println!("{reply}");
            exit_code_for_reply(&reply)
        }
        Err(message) => {
            eprintln!("mmterm ctl: {message}");
            1
        }
    }
}

#[cfg(test)]
#[path = "ctl_test.rs"]
mod tests;
