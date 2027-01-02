//! Remote control on the main thread: starts and stops the listener with the
//! config, and runs the requests it queued. Requests never get their own code
//! path into the terminal: they become the `Action`s the keyboard produces.

use winit::event_loop::ActiveEventLoop;

use crate::app_state::AppState;
use crate::input::keybindings::Action;
use crate::input_ops::bracketed_paste_encode;
use crate::remote::socket::{self, Server};
use crate::remote::{PaneInfo, Response, Step, TabInfo, plan};

use super::App;

/// Tabs and panes as `list` reports them: tabs in tab-bar order, panes by id.
pub(crate) fn tabs_info(state: &AppState) -> Vec<TabInfo> {
    state
        .tabs
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let mut panes: Vec<PaneInfo> = tab
                .panes
                .iter()
                .map(|(&id, entry)| PaneInfo {
                    id,
                    cwd: entry.pty.cwd().map(|p| p.to_string_lossy().into_owned()),
                    active: id == tab.active,
                })
                .collect();
            panes.sort_by_key(|p| p.id);
            TabInfo {
                tab: i + 1,
                name: tab.name.clone(),
                active: i == state.active_tab,
                panes,
            }
        })
        .collect()
}

/// `(tabs, panes)` open right now; comparing it around an action tells
/// whether the action opened something.
pub(crate) fn open_counts(state: &AppState) -> (usize, usize) {
    (
        state.tabs.len(),
        state.tabs.iter().map(|t| t.panes.len()).sum(),
    )
}

/// Whether a command that changes tabs or panes may run now. The same rule
/// as the menu bar: not while a dialog, the config panel or a text prompt
/// owns the keyboard.
pub(crate) fn action_allowed(state: &AppState, action: &Action) -> bool {
    let dialog_open = state.quit_pending
        || state.close_tab_pending
        || state.pending_paste.is_some()
        || state.config_panel.is_some();
    crate::ui::menu::command_allowed(action, state.mode(), dialog_open)
}

/// The reply for an action that ran. `before` / `after` are [`open_counts`]
/// around it; `tab` (1-based) and `pane` are the focus afterwards.
pub(crate) fn action_reply(
    action: &Action,
    before: (usize, usize),
    after: (usize, usize),
    tab: usize,
    pane: usize,
) -> Response {
    let focus = Response::ok().with_tab(tab);
    match action {
        Action::NewTab if after.0 > before.0 => focus.with_pane(pane),
        Action::NewTab => Response::error("the tab could not be opened"),
        Action::SplitH | Action::SplitV if after.1 > before.1 => focus.with_pane(pane),
        Action::SplitH | Action::SplitV => Response::error("the pane could not be split"),
        _ => focus,
    }
}

/// Bind the socket for this process under the per-user directory.
fn start_server(wake: impl Fn() + Send + 'static) -> std::io::Result<Server> {
    let dir = socket::default_socket_dir();
    socket::prepare_dir(&dir, socket::current_uid())?;
    socket::remove_stale_sockets(&dir, socket::process_alive);
    Server::start(socket::socket_path(&dir, std::process::id()), wake)
}

impl App {
    /// Make the listener match `general.remote_control`: started when the
    /// option is on, stopped (socket removed) when it is off. Panes opened
    /// from then on get, or stop getting, `MMTERM_SOCKET`.
    pub(crate) fn sync_remote_control(&mut self) {
        if !self.state.config.general.remote_control {
            if self.remote.take().is_some() {
                socket::set_exported_socket(None);
                log::info!("remote control stopped");
            }
            return;
        }
        if self.remote.is_some() {
            return;
        }
        let proxy = self.proxy.clone();
        // The listener thread only wakes the event loop; `user_event` runs
        // the request on the main thread.
        match start_server(move || {
            let _ = proxy.send_event(());
        }) {
            Ok(server) => {
                log::info!("remote control on {}", server.path().display());
                socket::set_exported_socket(Some(server.path().to_path_buf()));
                self.remote = Some(server);
            }
            Err(e) => log::warn!("remote control not started: {e}"),
        }
    }

    /// Run the requests the listener queued since the last wakeup and answer
    /// each one.
    pub(crate) fn run_remote_requests(&mut self, event_loop: &ActiveEventLoop) {
        let Some(server) = &self.remote else {
            return;
        };
        for pending in server.take() {
            if pending.abandoned.load(std::sync::atomic::Ordering::Acquire) {
                continue; // the client was already told it timed out
            }
            let response = if self.state.tabs.is_empty() {
                Response::error("mmterm is closing") // an exit is pending
            } else {
                self.handle_remote_request(pending.request, event_loop)
            };
            let _ = pending.reply.send(response);
        }
    }

    fn handle_remote_request(
        &mut self,
        request: crate::remote::Request,
        event_loop: &ActiveEventLoop,
    ) -> Response {
        let step = match plan(request, self.state.tabs.len()) {
            Ok(step) => step,
            Err(message) => return Response::error(message),
        };
        match step {
            Step::List => Response {
                tabs: Some(tabs_info(&self.state)),
                ..Response::ok()
            },
            Step::Run(action) => self.run_remote_action(action, event_loop),
            Step::NewTab { cwd } => {
                if !cwd.as_deref().is_none_or(std::path::Path::is_dir) {
                    return Response::error("cwd is not a directory");
                }
                self.state.new_tab_cwd = cwd;
                let response = self.run_remote_action(Action::NewTab, event_loop);
                self.state.new_tab_cwd = None; // not consumed when refused
                response
            }
            Step::SendText { pane, text } => self.remote_send_text(pane, &text, event_loop),
            Step::RenameTab(name) => {
                self.state
                    .name_active_tab(&crate::ui::tabs::rename_input_text(&name));
                self.request_redraw();
                Response::ok().with_tab(self.state.active_tab + 1)
            }
        }
    }

    fn run_remote_action(&mut self, action: Action, event_loop: &ActiveEventLoop) -> Response {
        if !action_allowed(&self.state, &action) {
            return Response::error("busy: a dialog or prompt is open in the window");
        }
        let before = open_counts(&self.state);
        self.execute_action(action.clone(), event_loop);
        if self.state.tabs.is_empty() {
            return Response::error("mmterm is closing");
        }
        let (tab, pane) = self.focused_pane();
        action_reply(&action, before, open_counts(&self.state), tab + 1, pane)
    }

    /// Type `text` into a pane the way a paste does: wrapped in bracketed-paste
    /// markers when the program in the pane asked for them, nothing added,
    /// nothing run.
    fn remote_send_text(
        &mut self,
        pane: Option<usize>,
        text: &str,
        event_loop: &ActiveEventLoop,
    ) -> Response {
        let focused = self.focused_pane();
        let (tab_idx, pane_id) = match pane {
            None => focused,
            Some(id) => match self.state.tab_of_pane(id) {
                Some(tab_idx) => (tab_idx, id),
                None => return Response::error(format!("no pane {id}")),
            },
        };
        let Some(entry) = self.state.tabs[tab_idx].panes.get_mut(&pane_id) else {
            return Response::error(format!("no pane {pane_id}"));
        };
        let bracketed = entry.pane.grid_read().is_some_and(|g| g.bracketed_paste);
        let data = bracketed_paste_encode(text, bracketed);
        if (tab_idx, pane_id) == focused {
            self.execute_action(Action::SendToPty(data), event_loop);
        } else {
            // No action addresses a pane that is not focused: write to it
            // directly, as `SendToPty` does for the focused one.
            entry.pane.scroll_offset = 0;
            if let Err(e) = entry.pty.write_input(&data) {
                return Response::error(format!("text not written to pane {pane_id}: {e}"));
            }
            self.request_redraw();
        }
        Response::ok().with_tab(tab_idx + 1).with_pane(pane_id)
    }
}

#[cfg(test)]
#[path = "remote_ops_test.rs"]
mod tests;
