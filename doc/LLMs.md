# mmterm — LLM Quick Reference

Cross-platform CPU-rendered terminal emulator in Rust.
Full spec: `doc/SPEC.md`. This file is the dense implementation reference.

## File Map

| File | What lives here |
|---|---|
| `src/main.rs` | `App`; event loop; winit wiring; `wakeup_pending` |
| `src/startup.rs` | `FatalError` — startup failure → stderr line + exit status; `report`, `exit_status` |
| `src/app_state.rs` | `AppState`, `TabState`, `PaneEntry`, `AppEffect`; action dispatch |
| `src/drain.rs` | `ParseEffect` enum; `spawn_parser_thread`; `drain_effects` |
| `src/input/keybindings.rs` | `Action` enum; `handle_key`, `handle_ctrl_w` |
| `src/input/mode.rs` | `InputMode` enum (Insert / Normal / Visual / QuitSave) |
| `src/pty/session.rs` | `PtySession` — fork PTY, spawn shell, read/write bytes |
| `src/terminal/grid.rs` | `Grid`, `Cell`, `Color` — VT cell grid + scrollback |
| `src/terminal/grid_persist.rs` | `impl Grid` — `scrollback_as_text`, `restore_screen`; plain-text save/restore for session persistence |
| `src/terminal/parser.rs` | `vte` performer → `Grid` mutations |
| `src/renderer/text.rs` | `Renderer`, `FontMetrics`, `PaneView`; all pixel writes |
| `src/renderer/glyph.rs` | `GlyphCache` — fontdue rasterization |
| `src/renderer/top_tabs.rs` | `impl Renderer` — `draw_tab_bar`: the tabs as a bar along the top (default) |
| `src/renderer/side_tabs.rs` | `impl Renderer` — `draw_side_tabs`: the tabs as a left sidebar (`tab_position = "left"`) |
| `src/renderer/tab_style.rs` | `TabColors`, `TabLook`, `mix`, `fill_circle` — the look both tab layouts share |
| `src/ui/layout.rs` | `Layout`, `SplitDir`, `Node` (binary-tree pane splits) |
| `src/ui/pane.rs` | `Pane` — scroll offset, selection, cursor |
| `src/config/mod.rs` | `Config`, `*Config` structs — TOML load/save |
| `src/config/tui_config.rs` | `ConfigPanel`, `Field` — in-process config editor |
| `src/session/mod.rs` | `SavedSession`, `SavedTab`, `SavedNode` — session persistence save/load |
| `src/theme/mod.rs` | `ResolvedTheme`, `load_theme()`, `install_bundled_themes()` |
| `src/theme/themes/*.toml` | bundled theme files embedded via `include_str!` |
| `src/theme/custom.rs` | `create_theme` (`--new-theme`), `ThemeWatch` — mtime watch of the theme file on screen |
| `src/theme_ops.rs` | `impl App` — `show_theme`, `reload_theme_if_changed`, `reseed_pane_palettes` |
| `src/terminal/grid_theme.rs` | `impl Grid` — `retheme`: re-color cells, scrollback and saved screen on theme change |
| `src/input/motion.rs` | `word_forward`, `word_backward`, `word_end` — Visual mode `w`/`b`/`e` |
| `src/input/line_motion.rs` | `first_non_blank`, `find_char`, `FindKind` — Visual mode `^`, `f`/`t`/`F`/`T` (pure, stay on the cursor's row) |
| `src/input/motion_keys.rs` | `MotionInput`, `KeyOutcome` — multi-key motions of Normal / Visual mode: counts, `gg`, `f<char>`, `;` / `,` |
| `src/input/mouse.rs` | SGR/X10 mouse event encoding helper |
| `src/input/mouse_ops.rs` | `impl App` — mouse hit-testing, selection, URL open |
| `src/input/drop.rs` | dropped files: `shell_quote_bytes`, `quote_path`, `drop_target` (pure) and `App::handle_dropped_file` |
| `src/macos_pointer.rs` | macOS only: `pointer_in_window` — pointer position asked from AppKit (winit sends no `CursorMoved` during a drag) |
| `src/ui/menu.rs` | macOS menu bar as data: `menu_bar()`, tag → `Action`, `command_allowed`, pending-command queue |
| `src/macos_menu.rs` | macOS only: builds the `NSMenu` bar from `ui::menu`; item clicks queue a command and wake the loop |
| `src/ui/command_palette.rs` | static command palette entries plus one row per open tab (`PaletteItem`, `items`); filter and action dispatch |
| `src/ui/statusbar.rs` | right-side status bar template resolution (`%pwd`, `%date`) |
| `src/ui/tabs.rs` | tab index arithmetic (next/prev/move/close) |
| `src/renderer/views.rs` | `collect_pane_views`, `build_tab_titles` — pane view assembly |
| `src/renderer/render_ops.rs` | `impl App` — `redraw()`, focus, frame orchestration |
| `src/renderer/screenshot.rs` | screenshot save to PNG |

Constants in `src/ui/layout.rs`: `TAB_BAR_H = 22`, `STATUS_BAR_H = 22`.

## Visual Mode Selection (implemented)

- `InputMode::Visual { start_col, start_row, cur_col, cur_row, anchored: bool, linewise: bool }`
- `anchored: false` — cursor navigates freely, no selection highlight shown
- `anchored: true` — selection highlighted from `(start_col, start_row)` to `(cur_col, cur_row)`
- `v` in Visual mode → `Action::VisualAnchor` → sets `start = cur, anchored = true, linewise = false`
- `V` (Normal or Visual) → `Action::VisualLineAnchor` → `set_visual_line_anchor()` sets `start_col = 0, start_row = cur_row, anchored = true, linewise = true`
- `V` must NOT travel via `Action::SetMode(Visual{..})`: `do_set_mode` discards keybinding-supplied fields on a Normal→Visual transition, silently dropping `linewise`
- `linewise: true` — the selection spans whole rows; only two computations are linewise-aware:
  1. `selection_range` in `src/renderer/text.rs` normalizes to `(0, start_row, grid.cols-1, cur_row)` — nothing downstream changes
  2. `do_visual_copy` passes `sc = 0, ec = grid.cols-1` to `grid.selected_text` (its `row_col_range` already makes interior rows full-width)
- Every reconstruction of the `Visual` variant (motions, scroll, boundary scroll, swap anchor) must carry `linewise` through unchanged
- Status bar badge: `V-LINE` when `linewise`, else `VISUAL` (`mode_style` in `src/renderer/draw_fns.rs`)
- Triple-click (`select_line_at` in `src/input/mouse_ops.rs`) enters `linewise: true`, so the picked line can be extended with `j`/`k`
- `o` → `Action::VisualSwapAnchor` → swaps start ↔ cur
- `w`/`b`/`e` → `Action::VisualWordForward/Backward/End` → handled in `main.rs` via `motion::word_*`
- `y` → `Action::Copy`; `Y` → `Action::VisualYankLine` (copies `cur_row`, exits to Insert)
- `k`/↑ at row 0 → `Action::VisualBoundaryUp(1)` → scrolls viewport, cursor stays at row 0, anchor shifts +1
- `j`/↓ at last row → `Action::VisualBoundaryDown(1)` → scrolls viewport, cursor stays at last row, anchor shifts -1
- `ScrollUp`/`ScrollDown` in Visual mode adjust both `start_row` and `cur_row` to track content
- Entering Visual from Normal while `scroll_offset > 0` starts cursor at `(0, 0)` of viewport
- Renderer `is_cursor`: in Visual mode uses `cur_col/cur_row` with `blink_visible` (not PTY cursor)
- Renderer `selection_range`: only `Some(...)` when `anchored == true`
- Coordinates are viewport-relative (0..grid.rows); `selected_text` uses `scroll_offset` to read scrollback

## Normal / Visual Motions (implemented)

- `handle_key` is stateless; keys that span several presses go through `AppState.motion_input: MotionInput` (`src/input/motion_keys.rs`) first. `App::handle_keyboard_input` calls `MotionInput::feed(key, modified, mode)` on every press after the overlays and gets a `KeyOutcome`: `Consumed` (part of an unfinished sequence), `Act(action)` (sequence complete) or `Pass(n)` (run `handle_key` as usual, `n` times)
- `feed` only takes keys in Normal and Visual mode, never with Ctrl / Alt / Cmd held, and ignores bare modifier key presses (Shift between `f` and `X`); any other mode drops the pending keys, and so does `on_active_tab_changed`
- counts: `Pass(n)` re-runs `handle_key` against the updated mode while `keybindings::repeats_with_count(&action, mode)` holds (scroll, Visual cursor moves, word motions, search next/prev); anything else runs once. Add new repeatable motions to `repeats_with_count`
- `gg` → `Action::VisualTop` (Visual) / `Action::ScrollToTop` (Normal); `G` is a plain key → `Action::VisualBottom` / `Action::ScrollToBottom`; a lone `g` does nothing
- `f`/`t`/`F`/`T` + char → `Action::VisualFind { kind, ch, count, repeat: false }`; `;` / `,` → the same action with `repeat: true` (and `kind.reversed()` for `,`), built from `MotionInput.last_find`; `line_motion::find_char` returns `None` when there is no such occurrence and the cursor stays
- `^` → `Action::VisualFirstNonBlank`; `H` / `M` / `L` are plain `SetMode(Visual{..})` moves built by `move_to` in `handle_visual`
- `Ctrl+U` / `Ctrl+D` / `Ctrl+F` → `keybindings::page_action` (called from `handle_key_with_cmd`, real Ctrl only, not Cmd): `ScrollUp/Down(n)` in Normal, `VisualScrollUp/Down(n)` in Visual; `None` in every other mode so Insert still sends them to the PTY. `Ctrl+B` stays passthrough
- `AppState::visual_scroll(up, n)` scrolls the pane and applies `InputMode::visual_moved_lines(up, n, scrolled, grid_rows)` (`src/input/mode.rs`, pure): the anchor shifts by the lines actually scrolled, the cursor keeps its row and walks the remainder; `VisualTop` / `VisualBottom` call it with `scrollback_len + rows`
- wide characters: the right half of a two-column cell holds a blank, so `line_motion` recognises it by the wide character on its left (`is_wide_tail`); it is never matched and never landed on

## Scrollback Search (implemented)

- `InputMode::Search { query: String }` — entered from Normal with `/`
- `App.search_matches: Vec<(usize, usize)>` — `(abs_row, start_col)` sorted by abs_row
- `App.search_current: usize` — index of highlighted match
- `abs_row` coordinate space: `0..sb_len` = scrollback, `sb_len..sb_len+grid.rows` = live grid
- `App::update_search_matches` recomputes on every query keystroke (char-based windows scan)
- `App::scroll_to_match(idx)` sets `pane.scroll_offset = (sb_len + grid_rows/2).saturating_sub(abs_row).min(sb_len)`
- `PaneView` carries `search_matches`, `search_match_len`, `search_current` to the renderer
- `draw_pane` uses binary-search (`partition_point`) to find the row's match range, then linear scan per cell
- Match highlight: yellow bg `#f9e2af`; current match: orange bg `#fe640d`; both use dark fg `#11111d`
- Status bar shows `/query  [current/total]` when in Search mode

## Tab Bar Mouse (implemented)

- `Renderer.tab_bar_layout: ui::tabs::TabBarLayout` — pixel spans of the tabs and overflow chevrons drawn last frame; set by `draw_tab_bar`
- `TabBarLayout::hit(x) -> TabBarHit` (`Tab(i)` / `ScrollLeft` / `ScrollRight` / `Empty`) and `ui::tabs::tab_bar_click(hit, button, clicks) -> Option<TabBarCommand>` are pure
- `App::handle_tab_bar_mouse` (in `src/app_event.rs`) runs first in `handle_mouse_input`: a press on the bar is never forwarded to the PTY, never starts a selection and never pastes
- left click selects, double click renames, middle click closes (through the `CloseTab` confirmation flow), chevrons step, double click on the empty bar opens a tab
- wheel over the bar → `PrevTab` / `NextTab`, rate-limited by `TAB_WHEEL_INTERVAL` via `AppState.tab_wheel_last`
- ignored while `AppState::tab_bar_mouse_blocked()` (dialogs, config panel, rename / search / palette / screenshot prompts)

## Tab Style (implemented)

- the top bar (`src/renderer/top_tabs.rs`) and the sidebar (`src/renderer/side_tabs.rs`) share their look through `src/renderer/tab_style.rs`; change colors or states there, not in one layout
- `TabColors::new(theme)`: bar background, hover and active backgrounds and the dim text are `mix(background, foreground, pct)`, so they follow any theme, light or dark; the accent is `theme.badge`
- `TabLook { is_active, hovered, mark }` decides what a tab shows: `background` (lifted when active or hovered), `edge` (accent when active, `palette[1]` after a failed command), `dot` (output `palette[1]`, bell `palette[3]`), `text` (number and name colors)
- the edge is a line under the tab on the top bar (`TAB_LINE`) and a bar on the row's left edge in the sidebar; the dot is round (`fill_circle`, `MARK_DOT`)
- top bar: `ui::tabs::split_tab_label` splits `tab_label`'s `" N: name "` so the number is drawn dim (accent when active) and the name in its own color; tab width is unchanged by a marker
- `Renderer.hovered_tab` is the tab under the pointer in either layout; `App::update_hovered_tab` (in `src/app_event.rs`) sets it on `CursorMoved`, `CursorLeft` clears it

## Alternate Scroll (implemented)

- `input::mouse::wheel_target(WheelContext) -> WheelTarget` (`Report` / `CursorKeys` / `Viewport`) decides what a wheel movement over a pane does; pure
- `CursorKeys` when the pane is in the alternate screen, `mouse_mode == 0`, `Grid.alternate_scroll` (DEC `?1007`, default on, restored by RIS), Insert mode and no Shift
- `input::mouse::encode_alt_scroll(lines, rows, application_cursor_keys)` builds the bytes: `ALT_SCROLL_KEYS_PER_LINE` (1) Up/Down key per line, capped at `rows` per event
- `App::active_wheel_state()` (in `src/input/mouse_ops.rs`) snapshots the grid into `WheelState`; `App::handle_mouse_wheel` dispatches
- trackpad pixel deltas go through `ScrollAccumulator` first, so keys are sent per whole line covered

## Dropped Files (implemented)

- `WindowEvent::DroppedFile(path)` (one event per file) → `App::handle_dropped_file` in `src/input/drop.rs`
- `drop_text(path)` = `quote_path(path)` + one space; `shell_quote_bytes` leaves safe words alone, single-quotes the rest and uses `$'…'` with `\n` / `\xHH` for control characters and invalid UTF-8 — a raw control byte is never written to the PTY
- `drop_target(blocked, mode, zoomed, hovered, active) -> DropTarget` is pure: `Ignore` when `AppState::tab_bar_mouse_blocked()` or in a prompt mode; Normal / Visual switch to Insert; the hovered pane wins unless the tab is zoomed
- pointer position comes from `macos_pointer::pointer_in_window` (macOS); elsewhere it is unknown and the active pane is used — `state.mouse_pos` is stale during a drag and must not be used
- written directly to the pane's PTY through `bracketed_paste_encode`; bypasses `paste_text`, so `window.paste_confirm_lines` does not apply
## Tab Sidebar (experimental)

- `window.tab_position = "left"` draws the tabs as a sidebar (`ui::tabs::TabPosition::Left`), one row per tab, from the top of the window down to the status bar; `"top"` (default) is the bar
- width is `SIDE_TABS_W` (logical px, `src/ui/layout.rs`); rows are `SIDE_TAB_ROW_H` tall (`src/renderer/side_tabs.rs`)
- drawn as a list, not badges: number right-aligned in a fixed column, name next to it (`ui::tabs::side_tab_name` strips the `"N: "` prefix of `tab_label`); the active row has a lifted background and a `theme.badge` bar on its left edge
- colors and per-state look are shared with the top bar: `TabColors::new(theme)` and `TabLook` in `src/renderer/tab_style.rs` (see Tab Style)
- markers: a round dot on the right for output (`palette[1]`) and bell (`palette[3]`); a failed command paints the row's left edge `palette[1]`
- `App::tab_h()` is 0 and `App::side_w()` is the sidebar width in this mode; every `Layout` carries the width as `Layout.left`, so `rects_scaled` / `separators_scaled` / `separator_at_pixel_scaled` start the panes at `x = left`
- construct layouts with `.with_left(self.side_w())`; `App::relayout_tabs()` re-applies the inset to all tabs and resizes the panes (window resize, scale change, config change)
- `Renderer.tab_position` is mirrored from the config each frame; `draw()` calls `draw_side_tabs` (`src/renderer/side_tabs.rs`) instead of `draw_tab_bar`
- `TabBarLayout` spans run along the bar (x on top, y in the sidebar); `handle_tab_bar_mouse` passes the matching coordinate to `hit`, and `ui::tabs::over_tab_bar` decides whether the pointer is over the tabs
- rows that do not fit scroll at whole-tab granularity (`visible_tab_window` over row heights) with `↑` / `↓` rows; they map to `ScrollLeft` / `ScrollRight`

## Pane Zoom (implemented)

- `TabState.zoomed: bool` — session-only flag, never persisted
- `Ctrl-W z` toggles zoom; handled in the `ctrl_w_pending` dispatch block in `src/main.rs`
- When zoomed, `redraw()` builds a single `PaneView` at `[0, TAB_BAR_H, w, h - TAB_BAR_H - STATUS_BAR_H]` instead of iterating the layout tree; separators are suppressed
- `do_split` and `do_close_pane` set `zoomed = false` before acting — layout is never modified
- Mouse hit-testing (`pane_at_pixel`, `pixel_to_cell`) uses the original layout rects while zoomed; cell coordinates may be slightly off in zoomed mode

## Session Persistence (implemented)

- Triggered by `Ctrl+Q` (or window close) when `config.general.restore_session = true`
- `InputMode::QuitSave` — new mode; `renderer.draw_save_session_confirm()` draws a centered dialog (same style as `draw_quit_confirm`) over the dimmed terminal
- Keys in `QuitSave`: `s`/`S` → `Action::QuitSaveSession` → `AppEffect::SaveSessionAndQuit`; `q`/`n`/`Enter` → `Action::QuitNoSave` → `AppEffect::Quit`; `Esc` → `SetMode(Insert)`
- `App::build_saved_session()` collects tab names, active panes, CWDs (via `pty.cwd()` → `/proc/<pid>/cwd` on Linux, `proc_pidinfo` on macOS), and layout trees
- `Layout::to_saved_node()` walks the `Node` tree in DFS order, returns `(SavedNode, Vec<pane_id>)` with serial slot indices for leaves
- `Layout::from_saved_node(node, slot_to_id, w, h)` reconstructs the tree substituting slot indices with new pane IDs
- **Named scopes** — `--scope <name>` (also `--scope=<name>` / `-s <name>`) routes save/load to `~/.config/mmterm/sessions/<name>.toml`; omitting the flag uses the default `~/.config/mmterm/session.toml`
- `App.scope: Option<String>` holds the active scope; passed to `App::new()` from `main()`
- `session::session_path_for(scope: Option<&str>) -> PathBuf` — `None` → default path, `Some(name)` → scoped path under `sessions/`
- Save uses `session::save_to(&path, &s)` where `path = session_path_for(self.scope.as_deref())`; atomic write (`.tmp` → rename)
- On startup `resumed()`: if `restore_session = true`, calls `session::load_from(&session_path_for(scope))` and `App::restore_session()`; CWDs that no longer exist fall back to `$HOME`
- `--list-scopes` prints sorted scope names (`*.toml` stems from `sessions/` dir) and exits — implemented via `session::list_scopes()` / `list_scopes_in(dir)` and `list_scopes_requested()` in `main.rs`
- **Per-scope theme** — `SavedSession.theme: Option<String>` stores the theme name for the scope; `build_saved_session()` always populates it from `state.config.theme.name`; `restore_session()` applies it via `load_theme()` and `reseed_pane_palettes()` if present
- **Theme isolation in `apply_config()`** — when `self.scope.is_some()`, the global `config.toml` is saved with the *old* theme name (scope theme must not bleed globally); the scope session file is immediately updated with the new theme via an eager `session::save_to()` call
- What is saved: `active_tab`, per-tab `name`, `active_pane` slot, `pane_cwds`, `pane_commands` (optional), `layout` tree with `dir`/`ratio`, `theme` (optional, scope-local)
- **Per-pane startup commands** — `SavedTab.pane_commands: Vec<String>`, parallel to `pane_cwds` (`""` / missing = plain shell; omitted from the file when all blank). Hand-written only. `App::run_session_commands` (in `src/restore.rs`) types `session::command_input(cmd)` (command + `\r`) into the PTY after `restore_screen` and stores it in `PaneEntry.session_command`, which `build_saved_session()` writes back. Pairing is pure: `session::commands_to_run(commands, expected, spawned: &[(slot, pane_id)])`; on a partial spawn failure only the first survivor runs (`panes_running_commands`), the fallback pane never does
- What is NOT saved: PTY content, scrollback, per-tab font size, zoom, scroll offset

## OSC 8 Hyperlinks (implemented)

- `Grid.active_url: Option<Arc<String>>` — set by the parser on `\e]8;;uri\e\\` open, cleared on `\e]8;;\e\\` close
- `Cell.url: Option<Arc<String>>` — stamped on every cell written while a URL is active
- Renderer draws cells with a non-None URL with blue underline (`#89b4fa`)
- `App.hovered_url: Option<String>` — updated on `CursorMoved`; cursor switches to `Pointer` when hovering a link
- Left-click on a linked cell opens the URL via `xdg-open` (Linux) / `open` (macOS)

## Core Types (abbreviated)

```rust
struct App {
    state: AppState,              // all mutable terminal state (tabs, mode, config…)
    renderer: Renderer,           // shared glyph cache + default font_px
    proxy: EventLoopProxy<()>,
    wakeup_pending: Arc<AtomicBool>, // set by parser threads; cleared in user_event
    window: Option<Arc<Window>>,
    surface_size: (u32, u32),
    scope: Option<String>,
}

struct TabState {
    panes: HashMap<usize, PaneEntry>,
    layout: Layout,
    active: usize,              // active pane id
    metrics: FontMetrics,       // session-only, NOT saved to config
    name: Option<String>,
    zoomed: bool,               // session-only, NOT saved to config
    has_activity / has_bell / has_failed: bool, // unseen events on an inactive tab; cleared in redraw()
    bell_flash_start: Option<Instant>,   // set on BEL; drives fade intensity
    bell_flash_until: Option<Instant>,   // expiry for next_bell_wakeup scheduling
    bell_cooldown_until: Option<Instant>, // 500 ms guard against repeated BELs
}

struct PaneEntry {
    pane: Pane,
    pty: PtySession,
    effects_rx: Receiver<ParseEffect>,           // parser thread → main thread
    log_file: Arc<Mutex<Option<File>>>,
    pending_resize: Arc<Mutex<Option<(usize, usize)>>>, // main → parser (non-blocking)
    _parser_thread: JoinHandle<()>,
}

// Side-effects produced by each pane's parser thread and consumed on the main thread.
enum ParseEffect {
    PtyResponse(Vec<u8>),    // write back to PTY (OSC responses, etc.)
    ClipboardWrite(String),
    ClipboardRead,
    Bell,
    ScrollbackChanged { old: usize, new: usize },
    Resized { delta: isize, new_sb: usize },
    Disconnected,
}

pub struct FontMetrics {
    pub font_px: f32,
    pub cell_width: u32,
    pub cell_height: u32,
    pub baseline: u32,
}

pub struct PaneView<'a> {
    pub grid: &'a Grid,
    pub rect: [u32; 4],         // [x, y, w, h] in pixels
    pub scroll_offset: usize,
    pub is_active: bool,
    pub show_cursor: bool,
}

pub struct Renderer {
    pub font_px: f32,           // config default — reference only, NOT for layout
    pub glyphs: GlyphCache,
}
```

## Action Enum (all variants)

```rust
pub enum Action {
    SendToPty(Vec<u8>), SetMode(InputMode), Paste, Copy,
    ScrollUp(usize), ScrollDown(usize), ScrollToTop, ScrollToBottom,
    SplitH, SplitV,
    FocusLeft, FocusRight, FocusUp, FocusDown, FocusNext, ClosePane,
    CtrlWPrefix, OpenConfig,
    NewTab, NextTab, PrevTab, LastTab, CloseTab, RenameTab,
    IncreaseFontSize, DecreaseFontSize, ResetFontSize,
    SearchOpen, SearchNext, SearchPrev,
    VisualAnchor, VisualSwapAnchor,
    VisualWordForward, VisualWordBackward, VisualWordEnd,
    VisualYankLine,
    VisualBoundaryUp(usize), VisualBoundaryDown(usize),
    VisualScrollUp(usize), VisualScrollDown(usize), VisualTop, VisualBottom,
    VisualFirstNonBlank, VisualFind { kind, ch, count, repeat },
    ZoomPane,
    Quit, QuitSaveSession, QuitNoSave, None,
}
```

## Adding a Feature — 4-Step Checklist

Every commit must include an entry in `CHANGELOG.md` under
`## [Unreleased]`. Use the appropriate section:

| Section | When |
|---|---|
| `Added` | New user-visible feature or capability |
| `Changed` | Modified behaviour of an existing feature |
| `Fixed` | Bug fix |
| `Removed` | Feature removed |
| `Security` | Security fix |
| `Documentation` | Changes to `doc/`, `README.md`, or other user-facing docs |

One line per entry, imperative mood, lowercase first letter. Example:

```markdown
## [Unreleased]

### Added
- regex search with copy-match and clear-scrollback actions
```

### 1. Keybinding
- Add variant to `Action` in `src/input/keybindings.rs`
- Return it from `handle_key` or `handle_ctrl_w`
- Handle it in the `match action` block(s) in `src/main.rs` (two blocks: `ctrl_w_pending` path and normal path)

### 2. Config option
- Add field to the right `*Config` struct in `src/config.rs` with `#[serde(default = "fn_name")]`
- Update `Default` impl and the TOML template string in `save()`
- Add `F_*` constant in `src/tui_config.rs` (must be contiguous, same order as `fields` vec)
- Update `from_config`, `build_config`, and the `fields` vec in `src/tui_config.rs`

### 3. Session-only (per-tab) state
- Add field to `TabState` in `src/main.rs`
- Initialize in `new_tab()` (or wherever `TabState` is constructed)
- Do NOT persist to config

### 4. Rendering
- All pixel writes go in `src/renderer/text.rs`
- Pass data via `PaneView` or a dedicated `draw_*` method on `Renderer`
- Do NOT reach into `App` from the renderer

## Key API: Grid (`src/terminal/grid.rs`)

```rust
grid.cell(col, row) -> &Cell
grid.cell_mut(col, row) -> &mut Cell
grid.write_char(c: char)          // writes at cursor, advances
grid.blank_cell() -> Cell         // respects bg color — use for erase
grid.erase_cell() -> Cell         // same but foreground cleared too
grid.clear_line(row)
grid.clear_screen()
grid.scroll_up(n)
grid.scroll_down(n)
grid.scrollback_len() -> usize
grid.resize(cols, rows)
grid.enter_alternate_screen()
grid.exit_alternate_screen()
grid.selected_text(sc, sr, ec, er) -> String
grid.palette[n]                   // ANSI color 0–15 — never hardcode RGB
grid.cols, grid.rows
```

## Key API: FontMetrics (`src/renderer/text.rs`)

```rust
FontMetrics::compute(glyphs, font_px) -> FontMetrics
metrics.grid_size_for(w, h) -> (cols, rows)  // ALWAYS use this, never inline
```

Use `tab.metrics` (session-scoped). Never use `renderer.font_px` for layout.

## Key API: Renderer (`src/renderer/text.rs`)

```rust
renderer.make_metrics(font_px) -> FontMetrics
renderer.draw(buf, buf_width, buf_height, panes: &[PaneView], separators, ..., theme: &ResolvedTheme)
renderer.draw_config_panel(buf, bw, bh, panel)
```

## Theme System (`src/theme.rs`)

`ResolvedTheme` is the single source of truth for all colors at runtime.
It is stored on `App` and passed to the renderer on every frame.

```rust
pub struct ResolvedTheme {
    pub foreground:     Color,   // terminal default fg
    pub background:     Color,   // terminal default bg
    pub cursor:         Color,   // block cursor
    pub selection:      Color,   // visual selection bg
    pub palette:        [Color; 16],  // ANSI 0–15
    // UI chrome
    pub search_match:   Color,   // search highlight bg
    pub search_current: Color,   // current match bg
    pub scrollbar:      Color,   // scrollbar thumb at live view
    pub badge:          Color,   // active tab accent
    pub separator:      Color,   // pane + bar separator line
}
```

Key functions:
```rust
load_theme(name: &str, themes_dir: &Path) -> Result<ResolvedTheme, String>
install_bundled_themes(themes_dir: &Path)   // writes .toml files if missing
list_themes(themes_dir: &Path) -> Vec<String>  // sorted names
default_theme() -> ResolvedTheme            // BUNDLED[0] = "default"
themes_dir() -> PathBuf                     // ~/.config/mmterm/themes/
```

Color sources in the renderer:
- Active tab accent (line under the tab, bar in the sidebar, tab number): `theme.badge`
- Tab bar / sidebar backgrounds and dim text: `TabColors` mixes of `theme.background` and `theme.foreground`
- Tab bar / status bar separator: `theme.separator`
- Mode badges (NORMAL/INSERT/VISUAL/SEARCH): `theme.palette[4/2/5/3]`
- Scrollbar thumb (scrolled / live): `theme.palette[4]` / `theme.scrollbar`
- Hyperlink underline: `theme.palette[4]`
- Tab markers (`ui::tabs::TabMark`, inactive tabs only): activity dot and failed-command line `theme.palette[1]`, bell dot `theme.palette[3]`; REC badge `theme.palette[1]`

Changing the theme at runtime:
- always go through `App::show_theme(name)` (apply, preview, cancel, scope restore) — it loads the theme, points `App.theme_watch` at its file and calls `reseed_pane_palettes()`
- `Cell` stores resolved RGB, not palette indices, so `reseed_pane_palettes()` calls `Grid::retheme(&GridColors)`, which maps old default fg/bg and old `palette[i]` to the new ones across cells, scrollback, pen, DECSC and the saved primary screen; colors the old theme did not define are untouched
- `about_to_wait` calls `reload_theme_if_changed()`; `ThemeWatch::changed` stats the file at most every 500 ms
- `load_theme` fails on a color that is not `#rrggbb` (never use the lenient `config::parse_hex` for theme fields)

Adding a new theme-driven color: add the field to `ResolvedTheme`,
add it to `ThemeFile` (optional), provide a palette-derived default in
`resolve()`, add to all 10 bundled `.toml` files, update `draw()`.

## Code Quality Gates (kimun)

`km` (`cargo install --git https://github.com/lnds/kimun`) — static + git analysis.
Config: `.kimun.toml` at repo root. Current score target: see `fail_below` there.

Before every commit:
```
km score --trend origin/main --fail-if-worse
```

Before touching a file:
```
km hotspots    # high churn × complexity files
km knowledge   # bus-factor risk (>80% single author)
```

In PR context:
```
km score diff main   # per-dimension delta; negative deltas need justification
```

## Critical Invariants

- `renderer.font_px` is the config default reference, not the active size — always use `tab.metrics.font_px`
- Never borrow `self.renderer` and `self.tabs[i]` mutably in the same expression — bind `let idx = self.active_tab` first
- Clamp font size: `.clamp(6.0, 72.0)`, guard with epsilon before recomputing metrics
- Bounds-check every pixel write: `if idx < buf.len()`
- Use `Instant` for time-sensitive behaviour (blink, key repeat) — never frame counts
- `F_*` constants in `tui_config.rs` must be contiguous and match the `fields` vec order exactly
- Do not `unwrap()` on paths reachable at runtime — use `?`, `if let`, or a logged fallback
- Do not persist session-only state (per-tab font size, scroll offset, zoom) to config

## Code Style

- Run `cargo fmt` before every commit — all code in the repo must be `rustfmt`-clean.
- Never manually align `match` arms, function arguments, or struct fields; let `rustfmt` decide.
- All code must pass `cargo clippy --locked -- -D warnings` with zero errors.

## Testing

- Every feature or bug fix must be accompanied by tests covering the new or changed behavior.
- Tests live in separate `*_test.rs` files alongside the source file, linked with `#[cfg(test)] #[path = "..."] mod tests;`.
- Run `cargo test` before reporting a task as complete.
- For keybinding changes: test modifier combinations beyond the happy path — e.g. if adding Shift+X, also test Ctrl+Shift+X, Alt+Shift+X, and the same key in every `InputMode`. Modifier interactions often produce surprising fall-through behavior that only a combined test will catch.

## Benchmarking

Criterion micro-benchmarks live in `benches/` and measure the hot paths in isolation — no GUI required.

```sh
cargo bench                                  # run all benchmarks
cargo bench parser_throughput                # parser only
cargo bench scroll_throughput                # scroll_up/scroll_down only
cargo bench -- --save-baseline before        # snapshot before an optimization
cargo bench -- --baseline before             # compare against snapshot
```

| Benchmark group | What it measures | Key bottleneck |
|---|---|---|
| `parser/realistic_256kb` | bytes/s through VTE parser on typical ANSI output | byte-by-byte `advance` loop |
| `parser/ascii_256kb` | bytes/s on pure printable ASCII | same — no SIMD fast-path yet |
| `parser/dense_sgr_64kb` | bytes/s on escape-sequence-heavy output | CSI dispatch overhead |
| `scroll_up/220x50` | µs per `scroll_up(1)` call on a standard grid | `Cell` clone cost |
| `seq_simulation/seq_1_100000` | end-to-end parse time for `seq 1 100000` (588 KB, ~100 K scrolls) | combined parser + scroll |

**Baseline numbers (as of 2026-05-16, after `rotate_left` fix):**

| Benchmark | Throughput / time |
|---|---|
| `parser/realistic_256kb` | ~885 KiB/s |
| `parser/ascii_256kb` | ~848 KiB/s |
| `scroll_up/220x50` | 15 µs / call (~22 GiB/s) |
| `seq_simulation/seq_1_100000` | ~1.4 s |

End-to-end benchmarks (must be run **inside a running mmterm session**):

```sh
bash bench/run_inside_mmterm.sh   # runs vtebench + termbench + plain I/O + memory
# results written to /tmp/mmterm_bench_results.txt
```

**When to run benchmarks:** before and after any change to `terminal/grid.rs`, `terminal/parser.rs`, `renderer/text.rs`, or `pty/session.rs`. Save a baseline before the change; compare after.

## Logging

`log::info!` / `log::warn!` — activated with `RUST_LOG=info mmterm`.
