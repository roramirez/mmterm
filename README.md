# mmterm

<img src="assets/icon.svg" alt="mmterm icon" width="128"/>

A cross-platform, GPU-free terminal emulator written in Rust with vim-style modal input, split panes, and multi-tab sessions.

![mmterm demo](assets/demo.gif)

Renders entirely via a CPU pixel buffer — no GPU, no OpenGL, no Vulkan.

## Features

- **Modal input** — Insert, Normal, Visual, and Search modes (vim-style)
- **Split panes** — binary-tree layout, horizontal and vertical splits; drag separators or use `Ctrl+Shift+Arrow` to resize
- **Multi-tab** — independent pane trees and font metrics per tab; the tab bar takes the mouse: click to switch, double-click to rename, middle-click to close, wheel to walk through tabs
- **Scrollback search** — live match highlighting across 10 000-line buffer; history navigable with ↑/↓, persisted to `~/.config/mmterm/search_history`
- **Themes** — 11 built-in themes (including `ereader`, a warm parchment/sepia theme for long sessions, and `totoro`, a Studio Ghibli–inspired forest-night theme); custom themes via `~/.config/mmterm/themes/`; each named scope remembers its own theme independently of the global config
- **OSC 8 hyperlinks** — clickable URLs rendered in the terminal; hovering a link shows its full URL in the status bar; inside apps that grab the mouse (vim, tmux, Claude Code) hold `Shift` to click links and select text
- **OSC 52 clipboard sync** — copy/paste over SSH without extra tools
- **Drop files** — drag files or folders from Finder (or a Linux file manager) onto the window to type their shell-quoted paths at the prompt; nothing is run
- **Focus reporting** — `?1004h/l` sends `\e[I`/`\e[O` on window, tab, and pane focus changes; neovim `autoread` and tmux work correctly
- **Alternate scroll** — the mouse wheel scrolls `less`, `man` and other full-screen pagers by sending cursor keys (`?1007`, on by default); `Shift`+wheel scrolls mmterm's own view
- **DEC line drawing** — box-drawing characters for ncurses TUI apps (`dialog`, `nmtui`, `mutt`)
- **Pane zoom** — full-window focus for the active pane
- **Passthrough mode** — `Ctrl+B` forwards all keystrokes directly to the PTY, bypassing mmterm shortcuts; useful when running vim, tmux, or other apps that share keybindings; status bar shows `INSERT PASS`; press `Ctrl+B` again to exit
- **Session logging** — capture PTY output per-pane to `~/.mmterm/` with `Ctrl+Shift+L`
- **Color emoji** — rendered via FreeType CBDT/CBLC
- **Visual bell** — BEL (0x07) shows a `●` dot next to the mode badge in the status bar for 150 ms; a 500 ms cooldown prevents spam from tab-completion; an optional screen flash is available via `visual_bell = true` in `[general]`
- **Session persistence** — tabs, splits, and per-pane CWDs are saved on quit and restored on next launch; a centered dialog asks `[s] Save and quit / [q] Quit / [Esc] Cancel`; toggle with `restore_session` in `[general]`; named scopes (`--scope <name>`) keep isolated session files and each retain their own theme; a session file can list a startup command per pane (`pane_commands`, see `doc/SPEC.md` — read a session file before using one that is not yours, it can run commands)
- **Remote control** — opt-in (`remote_control = true` in `[general]`): `mmterm ctl` lists tabs and panes, opens tabs, splits, switches and renames tabs and types text into a pane from a script, over a Unix socket only your user can open; see [Remote control](#remote-control)
- **Command palette** — `Ctrl+Shift+P` fuzzy-filter and run any action by name; shows the keyboard shortcut for each entry; open tabs are listed too, so typing a tab's name or `tab 3` jumps to it
- **TUI config editor** — edit settings in-process with `Ctrl+,`
- **Zero-config startup** — bundled JetBrains Mono fallback font (regular, bold, italic)

## Requirements

- Rust 1.85+ (edition 2024)
- Linux (X11 or Wayland) or macOS
- On Linux: a C toolchain and FreeType headers (`libfreetype-dev`)

## Build

```sh
cargo build --release
```

The binary is at `target/release/mmterm`.

## Install

### Linux (x86_64 / aarch64)

Download the prebuilt binary into `~/.local/bin`:

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/roramirez/mmterm/main/install.sh)"
```

The script verifies the download's SHA-256 checksum before installing and adds an
application-menu entry. If `~/.local/bin` is not already on your `PATH`, the installer adds
it to your shell profile (`~/.zshrc` or `~/.bashrc`).

**Prefer to read before you run?**

```sh
curl -fsSL https://raw.githubusercontent.com/roramirez/mmterm/main/install.sh -o install.sh
less install.sh        # inspect
sh install.sh
```

Environment variables:

| Variable | Default | Effect |
|---|---|---|
| `MMTERM_BIN_DIR` | `~/.local/bin` | Install directory |
| `MMTERM_VERSION` | latest release | Pin a specific tag, e.g. `v0.5.0` |

### macOS (Apple Silicon)

```sh
sh -c "$(curl -fsSL https://raw.githubusercontent.com/roramirez/mmterm/main/install.sh)"
```

On macOS this downloads `mmterm-macos-aarch64.dmg`, verifies its checksum, and opens it.
Drag **mmterm.app** onto the **Applications** folder.

mmterm.app is **ad-hoc signed but not notarized**. The first time you launch it,
right-click the app and choose **Open**, then confirm in the dialog. You only need to
do this once. (Depending on your macOS version and how the `.dmg` was obtained,
double-clicking the first time may be blocked by Gatekeeper — the right-click → Open
path always works.)

**Verify the build (optional, recommended).** Inspect the installer before running it,
and verify the release's build provenance with the GitHub CLI:

```sh
# Inspect the script first
curl -fsSL https://raw.githubusercontent.com/roramirez/mmterm/main/install.sh | less

# Verify provenance of the downloaded disk image
gh attestation verify mmterm-macos-aarch64.dmg --repo roramirez/mmterm
```

### From source

Requires Rust 1.85+ (edition 2024). On Linux you also need a C toolchain and FreeType
headers (`libfreetype-dev`).

```sh
cargo install --git https://github.com/roramirez/mmterm
```

Or from a local checkout:

```sh
cargo install --path .
```

## Running

```sh
mmterm
```

Print version:

```sh
mmterm --version   # e.g. mmterm 0.3.0+abc1234 (local) or mmterm 0.3.0 (release)
```

Print help:

```sh
mmterm --help
```

Control a running mmterm from a script (see [Remote control](#remote-control)):

```sh
mmterm ctl list
```

Enable logging:

```sh
RUST_LOG=info mmterm
```

Enable debug logging to file:

```sh
mmterm --debug   # writes DEBUG-level logs to ~/.mmterm/debug-<timestamp>.log
```

## Configuration

On first run, a config file is created at:

- **Linux**: `$XDG_CONFIG_HOME/mmterm/config.toml` (defaults to `~/.config/mmterm/config.toml`)
- **macOS**: `~/Library/Application Support/mmterm/config.toml`

Themes, saved sessions and the search history live in the same directory. Paths written as
`~/.config/mmterm/…` elsewhere in this document are under `~/Library/Application Support/mmterm/` on macOS.

```toml
[font]
family = "Noto Sans Mono"
size   = 16.0

[window]
width           = 800
height          = 600
title           = "mmterm"
cursor_blink_ms = 500
opacity         = 1.0             # < 1.0 = transparent background (needs a compositor that supports it)
cursor_style    = "block"   # default cursor shape: block | beam | underline
paste_confirm_lines = 0   # confirm before pasting clipboard text with N+ lines (0 = off)
tab_position = "top"      # where the tabs go: top (bar) | left (sidebar, experimental)

[shell]
# program = "/bin/zsh"   # defaults to $SHELL; started as a login shell on macOS

[terminal]
scrollback_lines = 10000  # minimum 100

[logging]
auto_log = false          # start logging automatically for every new pane
log_dir  = ""             # destination directory (empty = ~/.mmterm)

[status_bar]
right = "%pwd  %date{%H:%M}"  # format string (%pwd = OSC 7 cwd, %date{fmt} = strftime)

[theme]
name = "default"          # see ~/.config/mmterm/themes/ for available themes

[colors]
background = "#121212"
foreground = "#a0a0a0"
cursor     = "#bbbbbb"
selection  = "#3d3d3d"
palette    = [ ... ]      # 16-color ANSI palette
```

You can also edit settings live with `Ctrl+,`.

### Remote control

Off by default. Turn it on to drive a running mmterm from a script:

```toml
[general]
remote_control = true
```

mmterm then listens on a Unix socket of its own (one per running mmterm) and
sets `MMTERM_SOCKET` to its path in the shells of the panes opened from then
on. `mmterm ctl` connects to it, sends one command and prints the JSON reply:

```sh
mmterm ctl list                         # tabs and panes: numbers, ids, names, cwd, active
mmterm ctl new-tab --cwd ~/src/project  # open a tab there ({"ok":true,"tab":2,"pane":5})
mmterm ctl rename-tab build             # name the active tab
mmterm ctl split right                  # or: split down
mmterm ctl focus-tab 1                  # tab numbers start at 1
mmterm ctl send-text 'make test'        # type into the active pane
mmterm ctl send-text --pane 5 -- --help # or into pane 5; after `--` everything is text
```

The exit status is 0 when the command succeeded, 1 when mmterm refused it (the
reply says why, e.g. `{"ok":false,"error":"no tab 9 (tabs are 1 to 2)"}`) and 2
for a command line `ctl` does not understand. Outside a pane, pass the socket
with `mmterm ctl --socket <path> ...`.

`send-text` types the text the way a paste does: it is wrapped in
bracketed-paste markers when the program in the pane asked for them, so a
shell shows it at the prompt and waits for Enter. Commands that open or switch
things are refused with `busy` while a dialog, the config panel or a prompt is
open in the window.

**Security.** The socket lives in a directory only you can enter
(`$XDG_RUNTIME_DIR/mmterm/`, or `run/` inside the mmterm config directory),
is readable and writable by you alone, and mmterm also checks that the process
connecting runs as you. It is removed on exit. No command runs a program by
itself, but any process running as you can then type into your panes, which is
as good as running commands as you — that is why it is opt-in. Details in
`doc/SPEC.md`.

### Automatic updates

mmterm checks GitHub for a newer release at most once per day (one request on startup).

- **Linux:** by default, an `↑X.Y.Z` badge appears in the status bar when an update is
  available; re-run the installer to update. You can opt in to **silent background
  self-update** (download + checksum-verify + atomically replace the binary, applied on
  next launch) by setting `auto_update_install = true`; this only applies to user-writable
  installs (`~/.local/bin`, `~/.cargo/bin`), never system installs.
- **macOS:** an `↑X.Y.Z` badge appears in the status bar; click it to download and open the
  `.dmg`, then drag mmterm.app to Applications.

Disable via `~/.config/mmterm/config.toml`:

```toml
[general]
auto_update_check = false    # turn off the daily check + badge entirely
auto_update_install = true   # Linux: opt in to silent self-replace (default: off)
```

### HiDPI / display scaling

mmterm renders at the scale factor of the monitor the window is currently on, so text and
UI chrome are crisp and correctly sized on Retina / high-DPI displays — and it adapts live
when you drag the window between monitors of different DPI (no restart).

`font.size` (and the `Ctrl+`/`Ctrl-` font controls) are **logical** sizes: the perceived
size stays consistent across displays of any density. If you previously increased
`font.size` to compensate for tiny rendering on a HiDPI screen, reset it to a normal value.

## Key Bindings

On macOS, `Cmd` works as an alternative to `Ctrl` for every mmterm shortcut below (`Cmd+T`, `Cmd+,`, `Cmd+W` …), and `Cmd+V` pastes. A `Cmd+key` with no shortcut is ignored rather than sent to the shell; `Ctrl` keeps its usual terminal meaning.

On macOS mmterm also has a native menu bar (**mmterm**, **Shell**, **Edit**, **View**, **Window**) listing the main commands with their `Cmd` shortcuts, plus the standard About, Services, Hide, Minimize and Zoom items.
macOS editing keys, in Insert mode:

| Binding | Action |
|---|---|
| `Cmd+←` / `Cmd+→` | Jump to the start / end of the line |
| `Option+←` / `Option+→` | Move one word back / forward |
| `Cmd+Backspace` | Delete back to the start of the line |
| `Option+Backspace` | Delete the previous word |
| `Cmd+K` | Clear scrollback (any mode) |

They are sent as the usual line-editor keys (`Ctrl-A`, `Ctrl-E`, `Ctrl-U`, `ESC b`, `ESC f`), so they work in bash, zsh and other readline-style prompts.

### Global

| Binding | Action |
|---|---|
| `Ctrl+Q` | Quit — when `restore_session = true` shows save-session dialog; otherwise confirmation overlay when multiple tabs/panes are open |
| `Ctrl+Enter` | Toggle borderless fullscreen |
| `Ctrl+,` | Open config panel |
| `Ctrl+Shift+P` | Open command palette |
| `Ctrl+T` | New tab |
| `Ctrl+PageUp` / `Ctrl+PageDown` | Previous / next tab |
| `Ctrl+Tab` | Last used tab (press again to come back) |
| `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` | Move tab left / right |
| `Ctrl+Shift+W` | Close tab — asks first when the tab holds several panes; on the last tab it behaves like `Ctrl+Q` |
| `Ctrl+Shift+R` | Rename tab — `Enter` saves, `Esc` cancels, `Ctrl+V` pastes |
| `Alt+1`..`Alt+9` (`Cmd+1`..`Cmd+9` on macOS) | Jump to tab by position |
| `Ctrl++` / `Ctrl+=` | Increase font size (current tab) |
| `Ctrl+-` | Decrease font size (current tab) |
| `Ctrl+0` | Reset font size |
| `Ctrl+Shift+K` | Clear scrollback |
| `Ctrl+Shift+L` | Toggle session logging for active pane |

### Modes

| Binding | Action |
|---|---|
| `Ctrl+.` | Cycle Insert → Normal → Visual → Insert |
| `Ctrl+\` | Enter Normal mode |

### Panes (`Ctrl+W` prefix)

| Binding | Action |
|---|---|
| `Ctrl+W v` | Split horizontally |
| `Ctrl+W s` | Split vertically |
| `Ctrl+W a` | Auto-split (along longest dimension) |
| `Ctrl+W h/j/k/l` | Focus left / down / up / right |
| `Ctrl+W w` | Cycle focus |
| `Ctrl+W q` | Close pane — on the last pane of the last tab it behaves like `Ctrl+Q` |
| `Ctrl+W z` | Toggle pane zoom |
| `Ctrl+W p` | Enter screenshot mode |
| `Ctrl+Shift+←/→` | Grow/shrink active pane horizontally |
| `Ctrl+Shift+↑/↓` | Grow/shrink active pane vertically |
| drag separator | Drag the 1 px separator line to resize |

### Screenshot Mode (`Ctrl+W p`)

A rectangular selection overlay appears centered on the screen.

| Binding | Action |
|---|---|
| `←` / `→` / `↑` / `↓` | Move the selection |
| `Shift+→` / `Shift+←` | Grow / shrink the right edge |
| `Shift+↓` / `Shift+↑` | Grow / shrink the bottom edge |
| `Enter` / `Space` | Capture and save PNG |
| `Esc` | Cancel |

The file is saved as `mmterm-YYYYMMDDTHHMMSS.png` in the directory set by `[general] screenshot_dir` (default `~/mmterm/shot`). The full path is copied to the clipboard automatically after a successful capture.

### Visual Bell

BEL (0x07) — sent by the shell on tab-completion with multiple matches, by editors on invalid input, etc. — shows a yellow `●` dot next to the mode badge in the status bar for 150 ms. A 500 ms cooldown suppresses repeated bells so rapid sequences (e.g. pressing Tab twice) only flash once.

To also flash the screen background (Terminator-style), set `visual_bell = true` in `[general]`:

```toml
[general]
visual_bell = true   # default: false
```

### Scrollback

| Binding | Action |
|---|---|
| `Shift+PageUp` / `Shift+PageDown` | Scroll half screen |
| `Ctrl+Shift+Home` / `Ctrl+Shift+End` | Jump to top / bottom |

### Search (enter from Normal mode with `/`)

| Binding | Action |
|---|---|
| `/` | Open search |
| `Enter` | Next match |
| `↑` / `↓` | Navigate search history |
| `Ctrl+C` | Copy current match |
| `Alt+C` | Toggle case-insensitive matching |
| `n` / `N` | Next / previous match (Normal mode) |
| `Escape` | Exit search |

### Normal Mode

| Binding | Action |
|---|---|
| `v` | Enter Visual mode |
| `V` | Enter Visual LINE mode (linewise selection) |
| `i` / `Escape` | Return to Insert mode |
| `j` / `k` | Scroll down / up |
| `/` | Open search |
| `n` / `N` | Next / previous search match |

### Visual Mode

Navigate freely to position the cursor, press `v` to set the selection anchor, then move to the end and copy.

`V` enters Visual LINE mode, where the selection always spans whole lines: `j`/`k` extend it line by line and `y` copies every selected line. `v` returns to characterwise selection. The status bar badge reads `V-LINE`. Triple-clicking a line also leaves you in Visual LINE, so the selection can be extended from there.

| Binding | Action |
|---|---|
| `h/j/k/l` or arrows | Move cursor (scrolls viewport at boundaries) |
| `w` / `b` / `e` | Forward word / backward word / end of word |
| `0` / `$` | Start / end of line |
| `g` / `G` | Top / bottom of viewport |
| `v` | Set selection anchor at cursor (starts highlighting; returns to charwise) |
| `V` | Visual LINE: anchor a whole-line selection at the cursor |
| `o` | Swap anchor and cursor |
| `y` / `Ctrl+C` | Copy selection and exit (`Ctrl+C` copies only with an active selection; otherwise it sends SIGINT) |
| `Y` | Yank (copy) the entire line at cursor |
| `q` / `Escape` | Exit to Insert mode |

### Clipboard

| Binding | Action |
|---|---|
| `Ctrl+Shift+C` | Copy selection |
| `Ctrl+Shift+V` | Paste |

## Architecture

```
main.rs (App, event loop)
├── input/      — key → Action mapping, modal state
├── pty/        — PTY fork, shell spawn, read/write
├── terminal/   — VT/ANSI parser, cell grid, scrollback
├── ui/         — binary-tree split layout, pane struct
├── renderer/   — CPU pixel rendering, glyph cache
├── config.rs   — TOML load/save
└── tui_config/ — in-process config editor
```

See [`doc/SPEC.md`](doc/SPEC.md) for the full architecture and feature specification.

## License

GPL-2.0 — see [LICENSE](LICENSE).
