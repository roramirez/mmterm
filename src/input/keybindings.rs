use winit::event::{ElementState, KeyEvent, Modifiers};
use winit::keyboard::{Key, NamedKey};

use super::line_motion::FindKind;
use super::mode::InputMode;

pub enum Action {
    SendToPty(Vec<u8>),
    SetMode(InputMode),
    Paste,
    Copy,
    ScrollUp(usize),
    ScrollDown(usize),
    ScrollToTop,
    ScrollToBottom,
    SplitH,
    SplitV,
    AutoSplit,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    FocusNext,
    ClosePane,
    ZoomPane,
    RotatePanesForward,
    RotatePanesBackward,
    ToggleFullscreen,
    CtrlWPrefix,
    OpenConfig,
    NewTab,
    NextTab,
    PrevTab,
    /// Switch to the tab that was in front before the current one.
    LastTab,
    GoToTab(usize),
    MoveTabLeft,
    MoveTabRight,
    CloseTab,
    RenameTab,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    SearchOpen,
    SearchNext,
    SearchPrev,
    VisualSwapAnchor,
    VisualAnchor,
    VisualLineAnchor,
    VisualBoundaryUp(usize),
    VisualBoundaryDown(usize),
    VisualWordForward,
    VisualWordBackward,
    VisualWordEnd,
    VisualYankLine,
    /// Scroll up by this many lines in Visual mode, carrying the cursor and
    /// the selection with the text (`Ctrl+U`).
    VisualScrollUp(usize),
    /// Scroll down by this many lines in Visual mode (`Ctrl+D`, `Ctrl+F`).
    VisualScrollDown(usize),
    /// `gg` in Visual mode: scroll to the top of the scrollback, cursor on the first row.
    VisualTop,
    /// `G` in Visual mode: scroll to the live screen, cursor on the last row.
    VisualBottom,
    /// `^`: cursor to the first non-blank character of its row.
    VisualFirstNonBlank,
    /// `f` / `t` / `F` / `T` and their repeats `;` / `,`: cursor to the
    /// `count`-th occurrence of `ch` on its row.
    VisualFind {
        kind: FindKind,
        ch: char,
        count: usize,
        repeat: bool,
    },
    ClearScrollback,
    ToggleLog,
    TogglePassthrough,
    OpenCommandPalette,
    ResizePaneRight,
    ResizePaneLeft,
    ResizePaneDown,
    ResizePaneUp,
    ScreenshotOpen,
    /// Move only the right edge (dw) or bottom edge (dh); left/top stays fixed.
    /// Positive = grow, negative = shrink.
    ScreenshotEdgeResize(i32, i32),
    /// Move selection center by (dx, dy) pixels.
    ScreenshotMove(i32, i32),
    ScreenshotCapture,
    Quit,
    QuitSaveSession,
    QuitNoSave,
    None,
}

pub fn handle_key(
    event: &KeyEvent,
    modifiers: &Modifiers,
    mode: &InputMode,
    grid_cols: usize,
    grid_rows: usize,
    application_cursor_keys: bool,
) -> Action {
    if event.state != ElementState::Pressed {
        return Action::None;
    }
    let ctrl = modifiers.state().control_key();
    let shift = modifiers.state().shift_key();
    let alt = effective_alt(event, modifiers);
    handle_key_with_cmd(
        &event.logical_key,
        ctrl,
        shift,
        alt,
        cmd_held(modifiers),
        mode,
        grid_cols,
        grid_rows,
        application_cursor_keys,
    )
}

/// Whether Alt should act as a modifier for this key event. On macOS, Option
/// is how many layouts type ordinary characters (`@` is Option+2 on a Spanish
/// keyboard), so when Option changed the character the key produces, the
/// character is typed as-is instead of being treated as an Alt shortcut.
fn effective_alt(event: &KeyEvent, modifiers: &Modifiers) -> bool {
    modifiers.state().alt_key() && !option_typed_text(event)
}

#[cfg(target_os = "macos")]
fn option_typed_text(event: &KeyEvent) -> bool {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    option_composed_text(&event.logical_key, &event.key_without_modifiers())
}

#[cfg(not(target_os = "macos"))]
fn option_typed_text(_event: &KeyEvent) -> bool {
    false
}

/// True when the key produced a character different from the one it produces
/// with no modifiers held (ignoring case, which Shift alone accounts for).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn option_composed_text(logical: &Key, unmodified: &Key) -> bool {
    match (logical, unmodified) {
        (Key::Character(typed), Key::Character(base)) => {
            typed.to_lowercase() != base.to_lowercase()
        }
        (Key::Character(_), _) => true,
        _ => false,
    }
}

/// On macOS, Cmd (super) is the app-shortcut modifier, equivalent to Ctrl
/// elsewhere. Always `false` on other platforms.
pub fn cmd_held(modifiers: &Modifiers) -> bool {
    cfg!(target_os = "macos") && modifiers.state().super_key()
}

/// Dispatch with the macOS Cmd modifier: Cmd triggers the same shortcuts as
/// Ctrl, plus Cmd+V as paste, Cmd+1..9 to jump to a tab and the macOS editing
/// keys (see `cmd_editing_action`). A Cmd+key that matches no shortcut is
/// consumed instead of being forwarded to the PTY as a control byte.
#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_key_with_cmd(
    key: &Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    cmd: bool,
    mode: &InputMode,
    grid_cols: usize,
    grid_rows: usize,
    application_cursor_keys: bool,
) -> Action {
    if cmd
        && !ctrl
        && !alt
        && let Key::Character(s) = key
        && s.eq_ignore_ascii_case("v")
    {
        return Action::Paste;
    }
    if cmd
        && !ctrl
        && !alt
        && !shift
        && let Some(index) = tab_digit_index(key)
    {
        return Action::GoToTab(index);
    }
    if cmd
        && !ctrl
        && !alt
        && !shift
        && let Some(action) = cmd_editing_action(key, mode)
    {
        return action;
    }
    if option_moves_by_word()
        && alt
        && !ctrl
        && !cmd
        && !shift
        && let Some(action) = option_word_action(key, mode)
    {
        return action;
    }
    if ctrl
        && !cmd
        && !alt
        && !shift
        && let Some(action) = page_action(key, mode, grid_rows)
    {
        return action;
    }
    let action = handle_key_inner(
        key,
        ctrl || cmd,
        shift,
        alt,
        mode,
        grid_cols,
        grid_rows,
        application_cursor_keys,
    );
    if cmd && !ctrl && matches!(action, Action::SendToPty(_)) {
        Action::None
    } else {
        action
    }
}

/// macOS text-editing conventions on the Cmd key, translated to what the
/// shell's line editor understands: Cmd+←/→ jump to the start/end of the
/// line (Ctrl-A / Ctrl-E) and Cmd+Backspace deletes back to the start of the
/// line (Ctrl-U). Cmd+K clears the scrollback, as in Terminal.app.
///
/// The line-editing keys apply in Insert mode only — in the other modes
/// nothing is being typed into the shell.
pub(crate) fn cmd_editing_action(key: &Key, mode: &InputMode) -> Option<Action> {
    if let Key::Character(s) = key
        && s.eq_ignore_ascii_case("k")
    {
        return Some(Action::ClearScrollback);
    }
    if !matches!(mode, InputMode::Insert) {
        return None;
    }
    let byte = match key {
        Key::Named(NamedKey::ArrowLeft) => 0x01,
        Key::Named(NamedKey::ArrowRight) => 0x05,
        Key::Named(NamedKey::Backspace) => 0x15,
        _ => return None,
    };
    Some(Action::SendToPty(vec![byte]))
}

/// `Ctrl+U` / `Ctrl+D` (half a page up / down) and `Ctrl+F` (a page down) in
/// Normal and Visual mode. In every other mode the keys keep their meaning
/// (in Insert they are sent to the shell).
pub(crate) fn page_action(key: &Key, mode: &InputMode, grid_rows: usize) -> Option<Action> {
    let visual = match mode {
        InputMode::Normal => false,
        InputMode::Visual { .. } => true,
        _ => return None,
    };
    let Key::Character(s) = key else {
        return None;
    };
    let half = (grid_rows / 2).max(1);
    let page = grid_rows.max(1);
    // With Ctrl held a platform may report the control character itself.
    let (up, lines) = match s.to_lowercase().as_str() {
        "u" | "\u{15}" => (true, half),
        "d" | "\u{4}" => (false, half),
        "f" | "\u{6}" => (false, page),
        _ => return None,
    };
    Some(match (visual, up) {
        (false, true) => Action::ScrollUp(lines),
        (false, false) => Action::ScrollDown(lines),
        (true, true) => Action::VisualScrollUp(lines),
        (true, false) => Action::VisualScrollDown(lines),
    })
}

/// Whether a count typed before the key (`5j`) repeats `action`. Only
/// motions repeat: scrolling, moving the Visual cursor and walking search
/// matches. `mode` is the mode the action was produced in.
pub fn repeats_with_count(action: &Action, mode: &InputMode) -> bool {
    match action {
        Action::ScrollUp(_)
        | Action::ScrollDown(_)
        | Action::SearchNext
        | Action::SearchPrev
        | Action::VisualBoundaryUp(_)
        | Action::VisualBoundaryDown(_)
        | Action::VisualScrollUp(_)
        | Action::VisualScrollDown(_)
        | Action::VisualWordForward
        | Action::VisualWordBackward
        | Action::VisualWordEnd => true,
        // Moving the cursor, not entering Visual mode.
        Action::SetMode(InputMode::Visual { .. }) => matches!(mode, InputMode::Visual { .. }),
        _ => false,
    }
}

/// True when Ctrl, Alt or Cmd is held for this key event (Shift, and an
/// Option press that only composed a character, do not count).
pub fn command_modifier_held(event: &KeyEvent, modifiers: &Modifiers) -> bool {
    modifiers.state().control_key() || effective_alt(event, modifiers) || cmd_held(modifiers)
}

/// Whether Option+←/→ move by word. A macOS convention; elsewhere Alt+arrow
/// keeps sending the plain arrow.
fn option_moves_by_word() -> bool {
    cfg!(target_os = "macos")
}

/// Option+←/→ in Insert mode: move one word back/forward, sent as the Meta
/// sequences every readline-style editor binds (`ESC b` / `ESC f`).
pub(crate) fn option_word_action(key: &Key, mode: &InputMode) -> Option<Action> {
    if !matches!(mode, InputMode::Insert) {
        return None;
    }
    let seq: &[u8] = match key {
        Key::Named(NamedKey::ArrowLeft) => b"\x1bb",
        Key::Named(NamedKey::ArrowRight) => b"\x1bf",
        _ => return None,
    };
    Some(Action::SendToPty(seq.to_vec()))
}

pub fn handle_ctrl_w(event: &KeyEvent) -> Action {
    if event.state != ElementState::Pressed {
        return Action::None;
    }
    ctrl_w_action(&event.logical_key)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_key_inner(
    key: &Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    mode: &InputMode,
    grid_cols: usize,
    grid_rows: usize,
    application_cursor_keys: bool,
) -> Action {
    if let Some(action) = handle_global_shortcuts(key, ctrl, shift, alt, mode, grid_rows) {
        return action;
    }
    match mode {
        InputMode::Insert => handle_insert(key, ctrl, shift, alt, application_cursor_keys),
        InputMode::Normal => handle_normal(key, grid_rows),
        InputMode::Visual {
            start_col,
            start_row,
            cur_col,
            cur_row,
            anchored,
            linewise,
        } => handle_visual(
            key,
            (*start_col, *start_row),
            (*cur_col, *cur_row),
            *anchored,
            *linewise,
            grid_cols,
            grid_rows,
        ),
        InputMode::RenameTab { .. } => Action::None,
        InputMode::Search { .. } => Action::None,
        InputMode::CommandPalette { .. } => Action::None,
        InputMode::ScreenshotName { .. } => Action::None,
        InputMode::QuitSave => handle_quit_save(key),
        InputMode::Screenshot { .. } => handle_screenshot(key, shift),
    }
}

// ── Global shortcut sub-handlers ────────────────────────────────────────────

fn ctrl_shift_char_action(s: &str) -> Option<Action> {
    match s.to_lowercase().as_str() {
        "v" => Some(Action::Paste),
        "w" => Some(Action::CloseTab),
        "r" => Some(Action::RenameTab),
        "k" => Some(Action::ClearScrollback),
        "l" => Some(Action::ToggleLog),
        "p" => Some(Action::OpenCommandPalette),
        _ => None,
    }
}

fn ctrl_shift_action(key: &Key) -> Option<Action> {
    match key {
        Key::Character(s) => ctrl_shift_char_action(s),
        Key::Named(NamedKey::ArrowUp) => Some(Action::ResizePaneUp),
        Key::Named(NamedKey::ArrowDown) => Some(Action::ResizePaneDown),
        Key::Named(NamedKey::ArrowRight) => Some(Action::ResizePaneRight),
        Key::Named(NamedKey::ArrowLeft) => Some(Action::ResizePaneLeft),
        Key::Named(NamedKey::PageUp) => Some(Action::MoveTabLeft),
        Key::Named(NamedKey::PageDown) => Some(Action::MoveTabRight),
        Key::Named(NamedKey::Home) => Some(Action::ScrollToTop),
        Key::Named(NamedKey::End) => Some(Action::ScrollToBottom),
        _ => None,
    }
}

fn ctrl_char_key_action(s: &str) -> Option<Action> {
    match s.to_lowercase().as_str() {
        "q" => Some(Action::Quit),
        "," => Some(Action::OpenConfig),
        "t" => Some(Action::NewTab),
        "b" => Some(Action::TogglePassthrough),
        "+" | "=" => Some(Action::IncreaseFontSize),
        "-" => Some(Action::DecreaseFontSize),
        "0" => Some(Action::ResetFontSize),
        _ => None,
    }
}

fn ctrl_char_action(key: &Key, alt: bool) -> Option<Action> {
    match key {
        Key::Character(s) => ctrl_char_key_action(s),
        Key::Named(NamedKey::PageUp) => Some(Action::PrevTab),
        Key::Named(NamedKey::Tab) if !alt => Some(Action::LastTab),
        Key::Named(NamedKey::PageDown) => Some(Action::NextTab),
        Key::Named(NamedKey::Enter) if !alt => Some(Action::ToggleFullscreen),
        _ => None,
    }
}

/// Zero-based tab index for a `1`..`9` digit key.
fn tab_digit_index(key: &Key) -> Option<usize> {
    if let Key::Character(s) = key
        && let Some(d) = s.chars().next().and_then(|c| c.to_digit(10))
        && d >= 1
    {
        return Some((d - 1) as usize);
    }
    None
}

fn alt_action(key: &Key, ctrl: bool, shift: bool) -> Option<Action> {
    if !ctrl && *key == Key::Named(NamedKey::Tab) {
        return Some(Action::None);
    }
    if !ctrl && !shift {
        return tab_digit_index(key).map(Action::GoToTab);
    }
    None
}

fn visual_mode_init() -> InputMode {
    InputMode::Visual {
        start_col: 0,
        start_row: 0,
        cur_col: 0,
        cur_row: 0,
        anchored: false,
        linewise: false,
    }
}

fn ctrl_dot_next_mode(mode: &InputMode) -> InputMode {
    match mode {
        InputMode::Insert => InputMode::Normal,
        InputMode::Normal => visual_mode_init(),
        _ => InputMode::Insert,
    }
}

fn ctrl_special_char_action(s: &str, mode: &InputMode) -> Option<Action> {
    if s == "." {
        return Some(Action::SetMode(ctrl_dot_next_mode(mode)));
    }
    if s == "\\" || s == "|" {
        return Some(Action::SetMode(InputMode::Normal));
    }
    None
}

fn shift_scroll_action(key: &Key, grid_rows: usize) -> Option<Action> {
    match key {
        Key::Named(NamedKey::PageUp) => Some(Action::ScrollUp(grid_rows)),
        Key::Named(NamedKey::PageDown) => Some(Action::ScrollDown(grid_rows)),
        _ => None,
    }
}

/// Ctrl+C copies only when there is a real (anchored) selection; in every
/// other mode (Insert, Normal, un-anchored Visual) it sends SIGINT (0x03).
fn ctrl_c_action(mode: &InputMode) -> Action {
    if matches!(mode, InputMode::Visual { anchored: true, .. }) {
        Action::Copy
    } else {
        Action::SendToPty(vec![3])
    }
}

fn handle_ctrl_only(key: &Key, alt: bool, mode: &InputMode) -> Option<Action> {
    if let Key::Character(s) = key {
        if s.eq_ignore_ascii_case("w") {
            return Some(Action::CtrlWPrefix);
        }
        if let Some(a) = ctrl_special_char_action(s, mode) {
            return Some(a);
        }
        if s.eq_ignore_ascii_case("c") {
            return Some(ctrl_c_action(mode));
        }
    }
    ctrl_char_action(key, alt)
}

fn handle_global_shortcuts(
    key: &Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    mode: &InputMode,
    grid_rows: usize,
) -> Option<Action> {
    if ctrl && shift {
        return ctrl_shift_action(key);
    }
    if ctrl {
        return handle_ctrl_only(key, alt, mode);
    }
    if shift && let Some(a) = shift_scroll_action(key, grid_rows) {
        return Some(a);
    }
    if alt {
        return alt_action(key, false, shift);
    }
    None
}

pub(crate) fn ctrl_w_action(key: &Key) -> Action {
    match key {
        Key::Character(s) => {
            if s.as_str() == "R" {
                return Action::RotatePanesBackward;
            }
            match s.to_lowercase().as_str() {
                "v" => Action::SplitH,
                "s" => Action::SplitV,
                "a" => Action::AutoSplit,
                "h" => Action::FocusLeft,
                "l" => Action::FocusRight,
                "k" => Action::FocusUp,
                "j" => Action::FocusDown,
                "w" => Action::FocusNext,
                "q" => Action::ClosePane,
                "z" => Action::ZoomPane,
                "r" => Action::RotatePanesForward,
                "p" => Action::ScreenshotOpen,
                _ => Action::None,
            }
        }
        Key::Named(NamedKey::ArrowLeft) => Action::FocusLeft,
        Key::Named(NamedKey::ArrowRight) => Action::FocusRight,
        Key::Named(NamedKey::ArrowUp) => Action::FocusUp,
        Key::Named(NamedKey::ArrowDown) => Action::FocusDown,
        _ => Action::None,
    }
}

/// Bypasses all mmterm shortcuts and encodes the key as raw PTY bytes (Insert mode encoding).
/// Used when passthrough mode is active. Ctrl+B is NOT handled here — the caller must
/// intercept it to exit passthrough before calling this.
pub fn handle_key_passthrough(
    event: &KeyEvent,
    modifiers: &Modifiers,
    application_cursor_keys: bool,
) -> Action {
    if event.state != ElementState::Pressed {
        return Action::None;
    }
    let ctrl = modifiers.state().control_key();
    let shift = modifiers.state().shift_key();
    let alt = effective_alt(event, modifiers);
    handle_insert(
        &event.logical_key,
        ctrl,
        shift,
        alt,
        application_cursor_keys,
    )
}

// ── Insert mode sub-handlers ─────────────────────────────────────────────────

fn encode_ctrl_key(key: &Key) -> Option<Action> {
    if let Key::Character(s) = key
        && let Some(c) = s.chars().next()
    {
        let raw = c as u32;
        if (1..=26).contains(&raw) {
            return Some(Action::SendToPty(vec![raw as u8]));
        }
        let lower = (c as u8).to_ascii_lowercase();
        if lower.is_ascii_alphabetic() {
            return Some(Action::SendToPty(vec![lower - b'a' + 1]));
        }
    }
    if *key == Key::Named(NamedKey::Enter) {
        return Some(Action::SendToPty(vec![b'\n']));
    }
    None
}

fn encode_alt_key(key: &Key) -> Option<Action> {
    let mut bytes = match key {
        Key::Named(NamedKey::Tab) => vec![b'\t'],
        Key::Named(NamedKey::Enter) => vec![b'\r'],
        Key::Named(NamedKey::Backspace) => vec![0x7f],
        Key::Character(s) => s.as_bytes().to_vec(),
        _ => return None,
    };
    bytes.insert(0, 0x1b);
    Some(Action::SendToPty(bytes))
}

fn pick_seq(app: bool, app_seq: &'static [u8], vt_seq: &'static [u8]) -> &'static [u8] {
    if app { app_seq } else { vt_seq }
}

fn cursor_seq(key: &Key, app: bool) -> Option<&'static [u8]> {
    Some(match key {
        Key::Named(NamedKey::ArrowUp) => pick_seq(app, b"\x1bOA", b"\x1b[A"),
        Key::Named(NamedKey::ArrowDown) => pick_seq(app, b"\x1bOB", b"\x1b[B"),
        Key::Named(NamedKey::ArrowRight) => pick_seq(app, b"\x1bOC", b"\x1b[C"),
        Key::Named(NamedKey::ArrowLeft) => pick_seq(app, b"\x1bOD", b"\x1b[D"),
        Key::Named(NamedKey::Home) => pick_seq(app, b"\x1bOH", b"\x1b[1~"),
        Key::Named(NamedKey::End) => pick_seq(app, b"\x1bOF", b"\x1b[4~"),
        _ => return None,
    })
}

fn handle_insert(
    key: &Key,
    ctrl: bool,
    shift: bool,
    alt: bool,
    application_cursor_keys: bool,
) -> Action {
    if ctrl && let Some(action) = encode_ctrl_key(key) {
        return action;
    }
    if alt
        && !ctrl
        && let Some(action) = encode_alt_key(key)
    {
        return action;
    }
    if let Some(seq) = cursor_seq(key, application_cursor_keys) {
        return Action::SendToPty(seq.to_vec());
    }
    match key {
        Key::Named(NamedKey::Escape) => Action::SendToPty(vec![0x1b]),
        Key::Named(NamedKey::Space) => Action::SendToPty(vec![b' ']),
        Key::Named(NamedKey::Enter) => Action::SendToPty(vec![b'\r']),
        Key::Named(NamedKey::Backspace) => Action::SendToPty(vec![0x7f]),
        Key::Named(NamedKey::Tab) if shift => Action::SendToPty(b"\x1b[Z".to_vec()),
        Key::Named(NamedKey::Tab) => Action::SendToPty(vec![b'\t']),
        Key::Named(NamedKey::PageUp) => Action::SendToPty(b"\x1b[5~".to_vec()),
        Key::Named(NamedKey::PageDown) => Action::SendToPty(b"\x1b[6~".to_vec()),
        Key::Named(NamedKey::Delete) => Action::SendToPty(b"\x1b[3~".to_vec()),
        Key::Named(NamedKey::F1) => Action::SendToPty(b"\x1bOP".to_vec()),
        Key::Named(NamedKey::F2) => Action::SendToPty(b"\x1bOQ".to_vec()),
        Key::Named(NamedKey::F3) => Action::SendToPty(b"\x1bOR".to_vec()),
        Key::Named(NamedKey::F4) => Action::SendToPty(b"\x1bOS".to_vec()),
        Key::Named(NamedKey::F5) => Action::SendToPty(b"\x1b[15~".to_vec()),
        Key::Named(NamedKey::F6) => Action::SendToPty(b"\x1b[17~".to_vec()),
        Key::Named(NamedKey::F7) => Action::SendToPty(b"\x1b[18~".to_vec()),
        Key::Named(NamedKey::F8) => Action::SendToPty(b"\x1b[19~".to_vec()),
        Key::Named(NamedKey::F9) => Action::SendToPty(b"\x1b[20~".to_vec()),
        Key::Named(NamedKey::F10) => Action::SendToPty(b"\x1b[21~".to_vec()),
        Key::Named(NamedKey::F11) => Action::SendToPty(b"\x1b[23~".to_vec()),
        Key::Named(NamedKey::F12) => Action::SendToPty(b"\x1b[24~".to_vec()),
        Key::Character(s) => Action::SendToPty(s.as_bytes().to_vec()),
        _ => Action::None,
    }
}

fn handle_normal(key: &Key, grid_rows: usize) -> Action {
    match key {
        Key::Named(NamedKey::Escape) => Action::SetMode(InputMode::Insert),
        Key::Named(NamedKey::PageUp) => Action::ScrollUp(grid_rows),
        Key::Named(NamedKey::PageDown) => Action::ScrollDown(grid_rows),
        Key::Character(s) => match s.as_str() {
            "i" => Action::SetMode(InputMode::Insert),
            "v" => Action::SetMode(visual_mode_init()),
            "V" => Action::VisualLineAnchor,
            "q" => Action::ClosePane,
            "/" => Action::SearchOpen,
            "n" => Action::SearchNext,
            "N" => Action::SearchPrev,
            "j" => Action::ScrollDown(3),
            "k" => Action::ScrollUp(3),
            "G" => Action::ScrollToBottom,
            _ => Action::None,
        },
        _ => Action::None,
    }
}

fn visual_up_action(
    cur_col: usize,
    cur_row: usize,
    move_to: &impl Fn(usize, usize) -> Action,
) -> Action {
    if cur_row == 0 {
        Action::VisualBoundaryUp(1)
    } else {
        move_to(cur_col, cur_row - 1)
    }
}

fn visual_down_action(
    cur_col: usize,
    cur_row: usize,
    rows: usize,
    move_to: &impl Fn(usize, usize) -> Action,
) -> Action {
    if cur_row == rows {
        Action::VisualBoundaryDown(1)
    } else {
        move_to(cur_col, cur_row + 1)
    }
}

fn visual_char_action(
    s: &str,
    cur_col: usize,
    cur_row: usize,
    cols: usize,
    rows: usize,
    move_to: &impl Fn(usize, usize) -> Action,
) -> Action {
    match s {
        "h" => move_to(cur_col.saturating_sub(1), cur_row),
        "l" => move_to((cur_col + 1).min(cols), cur_row),
        "k" => visual_up_action(cur_col, cur_row, move_to),
        "j" => visual_down_action(cur_col, cur_row, rows, move_to),
        "0" => move_to(0, cur_row),
        "$" => move_to(cols, cur_row),
        "^" => Action::VisualFirstNonBlank,
        "H" => move_to(cur_col, 0),
        "M" => move_to(cur_col, rows / 2),
        "L" => move_to(cur_col, rows),
        "G" => Action::VisualBottom,
        "w" => Action::VisualWordForward,
        "b" => Action::VisualWordBackward,
        "e" => Action::VisualWordEnd,
        "y" => Action::Copy,
        "Y" => Action::VisualYankLine,
        "o" => Action::VisualSwapAnchor,
        "v" => Action::VisualAnchor,
        "V" => Action::VisualLineAnchor,
        "q" => Action::SetMode(InputMode::Insert),
        _ => Action::None,
    }
}

fn handle_visual(
    key: &Key,
    (start_col, start_row): (usize, usize),
    (cur_col, cur_row): (usize, usize),
    anchored: bool,
    linewise: bool,
    cols: usize,
    rows: usize,
) -> Action {
    let rows = rows.saturating_sub(1);
    let cols = cols.saturating_sub(1);

    let move_to = |nc: usize, nr: usize| {
        Action::SetMode(InputMode::Visual {
            start_col,
            start_row,
            cur_col: nc.min(cols),
            cur_row: nr.min(rows),
            anchored,
            linewise,
        })
    };

    match key {
        Key::Named(NamedKey::Escape) => Action::SetMode(InputMode::Insert),
        Key::Named(NamedKey::ArrowLeft) => move_to(cur_col.saturating_sub(1), cur_row),
        Key::Named(NamedKey::ArrowRight) => move_to((cur_col + 1).min(cols), cur_row),
        Key::Named(NamedKey::ArrowUp) => visual_up_action(cur_col, cur_row, &move_to),
        Key::Named(NamedKey::ArrowDown) => visual_down_action(cur_col, cur_row, rows, &move_to),
        Key::Named(NamedKey::Home) => move_to(0, cur_row),
        Key::Named(NamedKey::End) => move_to(cols, cur_row),
        Key::Named(NamedKey::PageUp) => Action::VisualBoundaryUp(rows + 1),
        Key::Named(NamedKey::PageDown) => Action::VisualBoundaryDown(rows + 1),
        Key::Character(s) => visual_char_action(s, cur_col, cur_row, cols, rows, &move_to),
        _ => Action::None,
    }
}

fn handle_quit_save(key: &Key) -> Action {
    match key {
        Key::Character(s) if s.eq_ignore_ascii_case("s") => Action::QuitSaveSession,
        Key::Character(s)
            if s.eq_ignore_ascii_case("q")
                || s.eq_ignore_ascii_case("n")
                || s.eq_ignore_ascii_case("y") =>
        {
            Action::QuitNoSave
        }
        Key::Named(NamedKey::Enter) => Action::QuitNoSave,
        Key::Named(NamedKey::Escape) => Action::SetMode(InputMode::Insert),
        _ => Action::None,
    }
}

const SCREENSHOT_MOVE_STEP: i32 = 20;

fn handle_screenshot(key: &Key, shift: bool) -> Action {
    if shift {
        return match key {
            Key::Named(NamedKey::ArrowRight) => Action::ScreenshotEdgeResize(1, 0),
            Key::Named(NamedKey::ArrowLeft) => Action::ScreenshotEdgeResize(-1, 0),
            Key::Named(NamedKey::ArrowDown) => Action::ScreenshotEdgeResize(0, 1),
            Key::Named(NamedKey::ArrowUp) => Action::ScreenshotEdgeResize(0, -1),
            _ => Action::None,
        };
    }
    match key {
        Key::Named(NamedKey::ArrowRight) => Action::ScreenshotMove(SCREENSHOT_MOVE_STEP, 0),
        Key::Named(NamedKey::ArrowLeft) => Action::ScreenshotMove(-SCREENSHOT_MOVE_STEP, 0),
        Key::Named(NamedKey::ArrowDown) => Action::ScreenshotMove(0, SCREENSHOT_MOVE_STEP),
        Key::Named(NamedKey::ArrowUp) => Action::ScreenshotMove(0, -SCREENSHOT_MOVE_STEP),
        Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => Action::ScreenshotCapture,
        Key::Named(NamedKey::Escape) => Action::SetMode(InputMode::Insert),
        _ => Action::None,
    }
}

#[cfg(test)]
#[path = "keybindings_test.rs"]
mod tests;
