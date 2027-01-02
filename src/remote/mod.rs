//! Remote control: drive a running mmterm from a script.
//!
//! Off unless `general.remote_control = true`. When on, the app listens on a
//! Unix socket only its own user can open (`socket`), and `mmterm ctl`
//! (`ctl`) sends it one request per connection.
//!
//! Wire format: the client writes one line of JSON (a [`Request`]), the
//! server answers with one line of JSON (a [`Response`]) and closes.
//!
//! Trust model: whoever can open the socket is the user who owns the window.
//! No request runs a program: `send-text` writes text into a pane the way a
//! paste does, and the rest map onto commands the keyboard already has.

pub mod ctl;
pub mod socket;

use serde::{Deserialize, Serialize};

use crate::input::keybindings::Action;

/// Environment variable that carries the socket path to the shells started in
/// the panes, so `mmterm ctl` finds the window it runs in.
pub const SOCKET_ENV: &str = "MMTERM_SOCKET";

/// Largest request line accepted, newline excluded. A longer one is refused
/// without being parsed.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;

/// Which side of the active pane a split opens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SplitSide {
    Right,
    Down,
}

/// One command, as sent on the wire: `{"cmd":"focus-tab","tab":2}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
    /// Report every tab and pane.
    List,
    /// Open a tab, optionally starting its shell in `cwd` (absolute path).
    NewTab {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
    },
    /// Bring tab number `tab` (1-based, as shown on the tab bar) to the front.
    FocusTab { tab: usize },
    /// Split the active pane.
    Split { dir: SplitSide },
    /// Type `text` into the active pane, or into pane `pane`.
    SendText {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pane: Option<usize>,
    },
    /// Name the active tab; an empty name removes it.
    RenameTab { name: String },
}

/// One pane in a `list` reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneInfo {
    pub id: usize,
    /// Working directory of the pane's shell, when the platform reports it.
    pub cwd: Option<String>,
    /// The pane that has the focus inside its tab.
    pub active: bool,
}

/// One tab in a `list` reply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabInfo {
    /// 1-based position, the number `focus-tab` takes.
    pub tab: usize,
    /// The name given with a rename, if any.
    pub name: Option<String>,
    pub active: bool,
    pub panes: Vec<PaneInfo>,
}

/// The reply to a request. `ok` is always present; the other fields only when
/// they apply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// `list`: every tab, in tab-bar order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<TabInfo>>,
    /// The tab the command left in front (1-based).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<usize>,
    /// The pane the command created or typed into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<usize>,
}

impl Response {
    pub fn ok() -> Self {
        Self {
            ok: true,
            ..Self::default()
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(message.into()),
            ..Self::default()
        }
    }

    pub fn with_tab(mut self, tab: usize) -> Self {
        self.tab = Some(tab);
        self
    }

    pub fn with_pane(mut self, pane: usize) -> Self {
        self.pane = Some(pane);
        self
    }

    /// The reply as one line of JSON, without the newline.
    pub fn to_line(&self) -> String {
        serde_json::to_string(self)
            .unwrap_or_else(|_| r#"{"ok":false,"error":"reply could not be encoded"}"#.to_string())
    }
}

/// Decode one request line (newline already removed). Oversized, non-UTF-8,
/// malformed and unknown requests are all refused with a message for the
/// client; nothing is ever partially applied.
pub fn parse_request(line: &[u8]) -> Result<Request, String> {
    if line.len() > MAX_REQUEST_BYTES {
        return Err(format!(
            "request too large (limit {MAX_REQUEST_BYTES} bytes)"
        ));
    }
    let text = std::str::from_utf8(line).map_err(|_| "request is not UTF-8".to_string())?;
    if text.trim().is_empty() {
        return Err("empty request".to_string());
    }
    serde_json::from_str(text).map_err(|e| format!("invalid request: {e}"))
}

/// Encode a request as one line of JSON, without the newline.
pub fn encode_request(request: &Request) -> Result<String, String> {
    let line = serde_json::to_string(request).map_err(|e| format!("request not encoded: {e}"))?;
    if line.len() > MAX_REQUEST_BYTES {
        return Err(format!(
            "request too large (limit {MAX_REQUEST_BYTES} bytes)"
        ));
    }
    Ok(line)
}

/// What the main thread does for a request.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Answer with the tabs and panes; changes nothing.
    List,
    /// Run an existing command, exactly as its key would.
    Run(Action),
    /// Open a tab (`Action::NewTab`) whose shell starts in `cwd`.
    NewTab { cwd: Option<std::path::PathBuf> },
    /// Type text into a pane, encoded as a paste.
    SendText { pane: Option<usize>, text: String },
    /// Give the active tab a name.
    RenameTab(String),
}

/// Map a request onto what the app does for it. `tab_count` is the number of
/// open tabs. Pure: every refusal that does not need the live panes is
/// decided here.
pub fn plan(request: Request, tab_count: usize) -> Result<Step, String> {
    match request {
        Request::List => Ok(Step::List),
        Request::NewTab { cwd: None } => Ok(Step::Run(Action::NewTab)),
        Request::NewTab { cwd: Some(dir) } => {
            let path = std::path::PathBuf::from(dir);
            if !path.is_absolute() {
                return Err("cwd must be an absolute path".to_string());
            }
            Ok(Step::NewTab { cwd: Some(path) })
        }
        Request::FocusTab { tab } => {
            if tab == 0 || tab > tab_count {
                return Err(format!("no tab {tab} (tabs are 1 to {tab_count})"));
            }
            Ok(Step::Run(Action::GoToTab(tab - 1)))
        }
        Request::Split {
            dir: SplitSide::Right,
        } => Ok(Step::Run(Action::SplitH)),
        Request::Split {
            dir: SplitSide::Down,
        } => Ok(Step::Run(Action::SplitV)),
        Request::SendText { text, pane } => Ok(Step::SendText { pane, text }),
        Request::RenameTab { name } => Ok(Step::RenameTab(name)),
    }
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
