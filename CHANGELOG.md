# Changelog

All notable changes to mmterm are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added
- drop files or folders from Finder (or a Linux file manager) onto the window to type their shell-quoted paths into the pane under the pointer
- add `window.tab_position` (`top` or `left`) to show the tabs as a sidebar on the left, one tab per row (experimental)
- add `window.paste_confirm_lines` to confirm before pasting multi-line clipboard content
- add `window.cursor_style` to set the default cursor shape (block, beam, or underline)
- DECRQM (`CSI ? Ps $ p`): report whether a DEC private mode is set/reset, so programs can detect support for modes such as synchronized output
- synchronized output (DEC mode `?2026`): frames are held while a program is mid-update, eliminating tearing; a hold never lasts more than a second and never hides mmterm's own dialogs
- add Visual Line mode (`V`) to select whole lines
- auto-save the session on SIGTERM/SIGHUP/SIGINT so an unattended shutdown or kill preserves it per `--scope`
- add Alt+C (Option+C on macOS) in search to toggle case-insensitive matching
- run a startup command in each pane when a session is restored, from an optional `pane_commands` list written by hand in the session file
- respond to OSC 10/11 foreground/background color queries so TUIs can auto-detect a dark/light theme
- `Ctrl+Tab` switches to the last used tab, and back again when pressed twice
- mark a background tab when its bell rang (yellow square) or a command in it failed (red line along the bottom of the tab; needs shell integration), next to the existing output marker
- native macOS menu bar (mmterm, Shell, Edit, View, Window) listing the main commands with their `Cmd` shortcuts, plus About, Services, Hide, Minimize and Zoom
- use the mouse on the tab bar: click a tab to switch to it, double-click to rename it, middle-click to close it, click the `‹` / `›` chevrons or turn the wheel to walk through tabs, and double-click the empty part of the bar for a new tab
- switch tabs from the command palette: every open tab is listed after the commands, so typing its name or `tab 3` and pressing Enter jumps to it
- `--new-theme <name>` creates a theme file from the current theme, ready to edit
- re-apply the active theme to all tabs whenever its file is saved, so a custom theme can be tuned live from an editor
- add motions to Normal and Visual mode: `Ctrl+U` / `Ctrl+D` half a page, `Ctrl+F` a page down, `gg` / `G` top of the scrollback / live screen, and a count before a motion (`5j`, `3w`); in Visual mode also `H` / `M` / `L` for the top / middle / bottom row, `^` for the first non-blank character, and `f` / `t` / `F` / `T` to find a character on the line with `;` and `,` to repeat

### Changed
- in Visual mode `g` alone no longer moves the cursor and `G` goes to the bottom of the live screen instead of the bottom of the viewport: use `H` / `L` for the viewport, `gg` / `G` for the scrollback
- restyle the tab bar to match the tab sidebar: tabs are text on the bar, the active tab has a lifted background and an accent line under it, the tab under the pointer is highlighted, and output and bell show as a round dot right of the name
- restyle the tab sidebar as a list: taller rows, the tab number in its own column, an accent bar and a lifted background on the active tab, a highlight under the pointer, a round dot for output and bell, and a red left edge for a failed command
- move the macOS menu bar to objc2 0.6 (objc2-foundation and objc2-app-kit 0.3)
- a theme file with a malformed color (anything but `#rrggbb`) is rejected with a message naming the field, instead of silently rendering that color as black
- open a new tab right after the active one instead of at the end of the bar
- name a tab after the folder of its working directory (`~` for home) when it has no name and the running program set no title; it used to show only its number
- show the tab position before its name (`2: vim`), so the number used by `Alt+1`..`Alt+9` / `Cmd+1`..`Cmd+9` is always visible
- shorten tab names longer than 24 columns with an ellipsis, so one long title no longer pushes the other tabs off the bar; wide characters (CJK, emoji) in tab names and other bar text now take two cells instead of overlapping the next character

### Fixed
- scroll with the mouse wheel in full-screen programs that do not ask for mouse reports (`less`, `man`, the `git log` pager): in the alternate screen the wheel now sends cursor Up/Down keys ("alternate scroll", DEC mode `?1007`, on by default) instead of scrolling a scrollback that is not there; Shift+wheel still scrolls mmterm's own view
- exit with a one-line error on stderr and a non-zero status, instead of a panic backtrace, when the window, its drawing surface or the event loop cannot be created; a failed frame or an unavailable clipboard is logged instead of aborting
- changing the theme now re-colors the text already on screen and in scrollback in every tab and pane, instead of only text printed afterwards
- cancelling the config panel restores the saved theme instead of keeping the one being previewed
- collapse a config panel section with Space from any of its fields, not only from the first one
- re-wrap restored session text to the window width; lines saved in a narrower window no longer stay cut after resizing or maximizing, and lines wider than the window are wrapped instead of truncated
- type spaces in the command palette query; the space bar did nothing, so `new tab` could not be typed
- a middle click on the tab bar no longer pastes the clipboard into the active pane

### Documentation
- document the tab rows of the command palette in the README and the spec

## [0.11.0] - 2027-01-01

### Added
- macOS editing keys: `Cmd+←`/`Cmd+→` jump to the start/end of the line, `Option+←`/`Option+→` move by word, `Cmd+Backspace` deletes to the start of the line and `Cmd+K` clears the scrollback
- jump to a tab by position with `Cmd+1`..`Cmd+9` on macOS
- support the Cmd key as a Ctrl equivalent for keybindings on macOS; Cmd+V pastes and an unmapped Cmd+key is not sent to the shell
- add `window.opacity` for a transparent background (compositor-dependent)
- hold Shift while clicking or dragging to bypass an application's mouse reporting — selection and link opening now work inside full-screen apps (vim, tmux, Claude Code)

### Changed
- on macOS, rows use the font's natural line height and glyph stems are slightly thickened, so text matches native terminals instead of looking cramped and thin

### Documentation
- document the macOS config directory (`~/Library/Application Support/mmterm/`); the README pointed at `~/.config/mmterm/`

### Removed
- drop the unused `env_logger` dependency and clear the remaining compiler warnings in the test code

### Fixed
- ship a sharp app icon on macOS Retina displays: the bundle now carries every size up to 1024 px instead of stopping at 256 px, and the icon's letters are drawn as shapes so they no longer depend on the installed fonts
- scroll with a trackpad at the speed of the gesture: every small movement was rounded up to a whole line, so the view raced; sub-line movement is now accumulated against the real cell height
- keep the focused tab when a shell exits in a tab to its left; the focus used to jump to the next tab
- close the right tab when several shells exit at once; a stale index could close a tab that was still running
- send the focus-in report to the pane that takes over when the focused pane's shell exits
- type spaces and paste (`Ctrl+V` / `Cmd+V`) in the tab rename prompt; the space bar did nothing and paste typed a `v`
- ask before `Ctrl+Shift+W` closes a tab that holds several panes, and route closing the last tab (or `Ctrl+W q` on the last pane) through the `Ctrl+Q` quit flow; it used to exit at once without offering to save the session
- start the shell as a login shell on macOS, like Terminal.app and iTerm: `~/.zprofile` now runs, so a `PATH` set up there (Homebrew's, for instance) is available when mmterm is opened from Finder or the Dock
- detect a pane's working directory on macOS: new splits and tabs open in the current directory and saved sessions restore each pane's directory instead of falling back to `$HOME`
- use the bundled JetBrains Mono when the configured font family is not installed; the system's generic monospace font (Courier New on macOS) was picked silently instead. Set `family = "monospace"` to ask for the system one
- type characters that need the Option key on macOS (`@`, `#`, `[`, `{`, `|`, `\\` on Spanish and other non-US layouts); they were sent to the shell as Alt shortcuts and never appeared
- render color emoji on macOS using Apple Color Emoji; they previously showed as empty boxes because only Noto Color Emoji was looked up
- fall back to macOS system fonts (Menlo, Apple Symbols, STIX Two Math) for symbols missing from the configured font
- remove a duplicated `#[allow]` attribute that Rust 1.100's clippy rejects, which was failing CI
- accept OSC 52 clipboard payloads larger than 1 KiB; copying long text over SSH no longer fails silently
- honour SGR colon subparameters: `4:0` now turns underline off (was leaving the whole screen underlined) and `38:2:r:g:b` / `48:5:n` colours are applied

## [0.10.0] - 2026-07-25

### Added
- show the hovered link's URL in the status bar
- add triple-click to select the whole line
- add `--maximized` and `--fullscreen` flags to start the window in that mode
- persist and restore window size, maximized, and fullscreen state per session
- REP (`CSI Ps b`): repeat the last printed character `Ps` times

### Changed
- input mode (normal/insert/visual/search) is now tracked per tab; switching tabs restores each tab's own mode
- Ctrl+C now copies only when there is an active selection, otherwise it sends SIGINT


## [0.9.0] - 2026-07-05

### Added
- double-click selects and highlights the word under the cursor and copies it to the clipboard
- activity indicator: tabs with output while not focused now show the activity dot in the tab bar; the marker clears as soon as the tab is focused
- OSC 133 shell integration with prompt and exit-code status-bar indicators, gated by `general.shell_integration`
- OSC 777 desktop notifications gated by `general.desktop_notifications`

### Changed
- derive `PartialEq` on the config structs to support a full config round-trip test
- the config panel and command palette overlays now follow the active theme instead of fixed colors; new `overlay_bg` / `overlay_bg_sel` theme fields control the panel backgrounds (derived from the palette when a theme omits them)
- log the cause when the PTY reader thread stops (EOF, I/O error, or closed output channel) under `RUST_LOG=debug`, instead of silently collapsing EOF and errors into a bare break

### Documentation
- document the per-pane lock hierarchy (`log_file` > `grid` > `pending_resize`) and the never-hold-two-at-once invariant in `drain.rs`

### Fixed
- degrade instead of crashing when a pane's grid lock is poisoned by a panicked parser thread: main-thread reads (render, input, search, scroll, resize) now skip the frame/action and log a warning rather than panicking in cascade
- scroll the tab bar to keep the active tab visible when many tabs are open; previously tabs overflowed the window width and the header rendered garbled
- avoid a ghost pane and a crash when a PTY spawn fails: a failed split/tab/restore no longer wires the layout or focus to a non-existent pane, and closing a pane in that state no longer panics
- exit cleanly with an error message when no shell can be spawned at startup (e.g. an invalid `shell`/`$SHELL`) instead of panicking on the first window event

## [0.8.0] - 2026-06-20

### Added
- session restore now preserves scrollback content for each panel (files stored in `~/.mmterm/<scope>/`, `~/.mmterm/default/` for the default session) and seeds the saved tail onto the live screen so the new shell prompt continues right where the session left off
- show mmterm version in the config panel title bar
- `totoro` bundled theme: Studio Ghibli–inspired palette with a deep forest-night background, warm cream foreground, and dusty greens, acorn ambers, and umbrella blues drawn from *My Neighbor Totoro*
- `ereader` bundled theme: warm parchment background (`#f4ecd8`) with dark sepia text and a muted warm-toned ANSI palette — designed to reduce eye strain during long sessions
- per-scope theme persistence: each named scope (`--scope <name>`) now saves its active theme in its own session file (`sessions/<name>.toml`); on the next launch with the same scope the saved theme is restored, overriding the global `config.toml`; changing the theme while in a scope never modifies the global config, so other scopes and the default session are unaffected

### Changed
- reorganize `src/` flat files into module subdirectories: `config/`, `session/`, `theme/`, `input/` (+ motion, mouse), `ui/` (+ command_palette, statusbar, tabs), `renderer/` (+ views, render_ops, screenshot)
- move VT parsing to per-pane background threads with a 1 MB bounded channel; eliminates terminal freezes during heavy output (e.g. `find /`) and keeps Ctrl+C responsive regardless of backlog size

### Fixed
- tab rename prompt now repaints on every keystroke; previously typed characters appeared only after the next unrelated redraw
- mouse selection highlight now tracks content when the viewport is scrolled during a drag
- `install.sh` quick install failed on systems with an older `gh` CLI (e.g. Debian 13, which ships gh 2.46 without the `attestation` subcommand): `gh attestation verify` errored with `unknown command "attestation"` and the script reported a misleading "provenance verification failed". The quick install no longer depends on `gh` at all — integrity is verified solely against the public `checksums-sha256.txt` (SHA-256), which needs no authentication

## [0.7.0] - 2026-06-09

### Added
- macOS `.dmg` packaging an ad-hoc-signed `mmterm.app` for drag-to-Applications install
- daily update check that detects a newer release and shows a status-bar update badge (opt-out via `general.auto_update_check`); no binary is downloaded on detection. Automatic background self-update on Linux is strictly opt-in and defaults off (`general.auto_update_install`); macOS shows a click-to-update badge
- HiDPI display scaling: font and UI chrome scale by the current monitor's DPI and adapt live when the window moves between monitors; `font.size` is now a logical size, backed by new `Logical`/`Physical`/`Scale` type-safe pixel newtypes (`src/dpi.rs`)

### Changed
- `install.sh` on macOS now downloads and opens the `.dmg` instead of installing a bare binary
- scope font size adjustment (ctrl +/-/0) to the active pane instead of the whole tab

### Removed
- macOS `.tar.gz` release artifact (replaced by the `.dmg`)

## [0.6.1] - 2026-06-07

### Fixed
- macOS release binary crashed on launch with `Library not loaded: libfreetype.6.dylib`; freetype is now statically linked in release builds

## [0.6.0] - 2026-06-07

### Security
- release binaries are now attested with SLSA build provenance via `actions/attest`; verify with `gh attestation verify <file> --repo roramirez/mmterm`

### Added
- search history: ↑/↓ in search mode navigates previous queries; status bar shows `[hist N/M]` while browsing
- search history persisted to `~/.config/mmterm/search_history` in zsh EXTENDED_HISTORY format (`: <unix_ts>:0;<query>`)
- online curl|sh installer that downloads and verifies prebuilt release binaries

### Changed
- screenshot mode: arrow keys move the frame; shift+arrows resize only the right/bottom edge (left/top stays fixed)

## [0.5.0] - 2026-05-30

### Fixed
- visual mode selection spanning multiple pages now copies all selected lines; previously `start_row` was clamped to the viewport height, so only the last page of a multi-page selection was copied

### Changed
- refactor terminal/parser.rs: extract erase_partial_row(), handle_insert_line(), handle_delete_line(); simplify handle_erase_display() and handle_erase_line() match arms
- refactor renderer/overlays.rs: extract draw_config_panel_row(), draw_editing_badge(), draw_section_collapse_badge(); reduce draw_config_panel loop nesting and draw_config_field_row length
- refactor ui/layout.rs: extract in_target_direction() predicate; simplify best_dir_candidate() branching
- refactor app_event.rs: extract handle_passthrough_key() to reduce handle_keyboard_input from 55 to 20 lines
- refactor ui/layout.rs: extract apply_child_remove() helper; replace doubly-nested match in remove_leaf() with flat early-return pattern; 26 lines → 12 lines
- refactor renderer/overlays.rs: extract draw_config_panel_footer() to reduce draw_config_panel by 28 lines
- refactor ui/layout.rs: simplify nudge() by eliminating duplicated if-dir_matches block; unify two branches into a single post-recursion check; collapse rotate_leaves() to use inline cursor
- refactor renderer/text.rs: precompute inactive_bg, inactive_text, active_bg outside the tab loop in draw_tab_bar() to eliminate per-tab redundant color conversion
- refactor renderer/text.rs: precompute cell_y, base_x, cursor_color_u32 before the render_row cell loop to eliminate per-cell redundant arithmetic
- refactor grid.rs: simplify make_char_cell() using struct update syntax (..cell_with_colors()) to reduce explicit field count from 14 to 10
- refactor grid.rs: replace scroll_down() inner clear-loop with slice fill; simplify row_col_range() col-end calculation
- refactor app_event.rs: extract separator_at_pixel() and active_grid_params() helpers; reduce handle_keyboard_input nesting and eliminate duplicate separator lookup in try_start_separator_drag
- refactor renderer/overlays.rs: extract draw_palette_entry() helper; collapse 43-line draw_command_palette loop body to 5 lines
- refactor grid.rs: add HTTPS_PREFIX_LEN/HTTP_PREFIX_LEN constants; replace remaining `rows-1`/`cols-1` literals with max_row()/max_col(); refactor clear_line() to use slice fill
- refactor app_state.rs: extract swap_visual_anchor() and set_visual_anchor() helpers; flatten dispatch_visual_action() nesting from 5 to 2 levels
- refactor renderer/text.rs: extract draw_status_badge() to eliminate duplicated fill_rect+draw_badge_label pattern in draw_status_bar()
- refactor layout.rs: extract `split_dimension()` helper and `RATIO_MIN`/`RATIO_MAX` constants; eliminate 6 repeated split-dimension calculations in `compute_rects`, `separators`, `find_sep_at_pixel`
- refactor grid.rs: remove duplicated scrollback-max cap in `scroll_up()` by calling `push_scrollback()`
- refactor app_event.rs: merge duplicate `if let Some(entry)` blocks in `viewport_scroll()`
- refactor keybindings.rs: extract `visual_mode_init()` to deduplicate repeated `InputMode::Visual` construction
- refactor grid.rs: extract `cell_with_colors`, `max_row`/`max_col`, `reposition_cursor_after_reflow`; replace duplicate SGR reset blocks with `reset_sgr()` calls to reduce Halstead effort
- refactor parser.rs: extract `param_or_one` helper; use `grid.max_row()`/`max_col()` in `csi_dispatch` and scroll-region handling
- refactor app_event.rs: eliminate double `command_palette::filter` lookup; simplify screenshot name mode reconstruction
- refactor draw_fns.rs: simplify `get_cell` fallback paths from 4 returns to 2
- refactor: extract `collapse_indicator`, `config_panel_hint`, `panel_font_metrics`, and `draw_config_section_header` helpers in `renderer/overlays.rs` to reduce cognitive complexity (D+ → B)
- refactor: unify `jump_section_forward`/`jump_section_backward` into a shared private `jump_section` method in `tui_config.rs`
- refactor: move CLI argument-parsing functions to `src/cli.rs`; extract `session_path()` method and `bell_flash_intensity()` free function from `main.rs`
- copy screenshot file path to clipboard after a successful capture
- config panel: palette section collapsed by default; `Space` on a section header toggles collapse; `]`/`[` and `Tab`/`Shift+Tab` jump between sections
- page up / page down now scroll the viewport in visual mode, extending the selection

### Added
- screenshot name prompt: after selecting a region, a text input asks for a filename; Enter saves as `<name>.png`, empty input falls back to `mmterm-<timestamp>.png`, Esc cancels
- `--scope <name>` flag to isolate session storage per named workspace (`~/.config/mmterm/sessions/<name>.toml`); also accepts `--scope=<name>` and `-s <name>`
- `--list-scopes` flag to print all saved scope names and exit without launching the terminal
- visual bell: BEL (0x07) triggers a `●` indicator next to the mode badge in the status bar (150 ms, yellow); a 500 ms cooldown suppresses repeated bells (e.g. tab-completion spam); optional screen flash can be enabled with `visual_bell = true` in `[general]` (default `false`)
- test coverage for `app_state`, `command_palette`, and `renderer/overlays` modules: all dispatch_action arms, nudge_half, screenshot mode, rotate panes, search cycling, command palette entry construction, and overlay draw functions
- test coverage for `views`, `drain`, and `session` modules: pane view collection, tab title building, PTY byte draining, bell flash, clipboard handling, and session I/O round-trips
- reflow scrollback on resize: soft-wrapped lines re-wrap to the new column width when the terminal is resized; scroll position is preserved
- pane rotation: `Ctrl-W r` rotates panes forward (last → first slot) and `Ctrl-W R` rotates backward, like tmux
- screenshot mode (`Ctrl+W p`): interactive square region selector; arrow keys resize the square, `Shift+Arrow` moves it; `Enter` captures and saves a PNG to the configured directory (default `~/mmterm/shot`); configurable via `[general] screenshot_dir`
- passthrough mode (`Ctrl+B`): forwards all keystrokes directly to the PTY, bypassing mmterm shortcuts; status bar shows `INSERT PASS`; press `Ctrl+B` again to exit

## [0.4.1] - 2026-05-27

### Fixed
- panic (index out of bounds) when closing a full-screen app (e.g. vim `:q!`) after resizing the terminal while the app was open; `exit_alternate_screen` now refits the saved main-screen cell buffer and clamps cursor/scroll-region to current dimensions

## [0.4.0] - 2026-05-26

### Added
- `--version` / `-V` flag: prints `mmterm <version>` and exits; local builds include the git short hash (`0.4.0+abc1234`)
- `--help` / `-h` flag: prints usage and all supported options, then exits
- session persistence: tabs, splits, and pane CWDs are saved on quit and restored on next launch; quitting shows a prompt `[s] save and quit  [q] quit  [Esc] cancel`; configurable via `[general] restore_session`
- command palette (`Ctrl+Shift+P`): overlay to fuzzy-filter and execute any action by name; navigate with ↑/↓, confirm with Enter, dismiss with Esc
- DCS sequence dispatch: `hook()`, `put()`, and `unhook()` now route sixel graphics (`DCS...q...ST`) to a self-contained decoder; unknown DCS sequences are silently discarded
- sixel graphics: images decoded into RGBA pixel buffers and blitted as a post-pass overlay in the renderer, anchored to the cursor position at emission time; palette define (`#n;2;r;g;b`, `#n;1;h;l;s`), RLE (`!count<byte>`), carriage-return (`$`), and band-linefeed (`-`) are all supported
- RIS (`ESC c`): full terminal reset — clears screen, scrollback, SGR, scroll region, cursor, and all mode flags
- focus reporting (`?1004h/l`): send `\e[I` on focus-in and `\e[O` on focus-out; covers OS window focus, tab switches, and pane switches
- autowrap mode toggle (`?7h/l`, DECAWM): when disabled, characters at the right margin overwrite the last cell instead of wrapping to the next line
- DEC Special Graphics character set (`ESC ( 0` / `ESC ( B`): box-drawing characters for ncurses apps (`dialog`, `nmtui`, `mutt`, etc.)
- auto-split pane with `Ctrl+W a`: splits along the longest dimension (horizontal if wider, vertical if taller)
- resizable pane splits by dragging the separator line between panes; cursor changes to a resize icon on hover
- keyboard pane resizing with `Ctrl+Shift+Arrow` keys (Right/Left grow/shrink horizontally, Down/Up grow/shrink vertically); minimum pane size is 10% of the parent region
- `AppState` struct extracts all action-dispatch logic from `App` into a pure, winit-free type; `dispatch_action` returns `Vec<AppEffect>` allowing full unit-test coverage of every action without an event loop
- 6 VT integration scenario tests covering bash prompt sequences, alternate screen, SGR attributes, scrollback search, mouse reporting, and OSC 8 hyperlinks
- headless `App` constructor using `EventLoopBuilderExtX11::with_any_thread(true)` enabling `App`-level tests in CI without a display

### Fixed
- reap child shell processes with a dedicated `wait()` thread to prevent zombie processes accumulating on tab open and pane split
- clipboard `get_or_insert_with` panic in headless CI: replace `.expect()` with `.ok()` so Copy and VisualYankLine actions degrade gracefully when no display is available

### Performance
- replace `scroll_up`/`scroll_down` double-loop clones with `rotate_left`/`rotate_right`; reduces cost per scroll line ~3.3× (49 µs → 15 µs for 220×50); `seq 1 100000` drops from 4.4 s to 1.4 s
- drive a vsync-style render loop at ~60 fps while PTY data is flowing so output appears progressively instead of in large batches

### Changed
- status bar `right` config option is now a format string (e.g. `"%pwd  %date{%H:%M}"`) instead of an array; spaces and literal text between tokens are preserved as-is
- extract `field_value_display`, `draw_hex_color_swatch`, `badge_pixel` helpers from `renderer/overlays.rs`; use `self.request_redraw()` in `about_to_wait` — reduces `draw_config_field_row` complexity 12→7; add 8 unit tests covering both helpers
- extract `scrollback_char_at`, `row_col_range` from `terminal/grid.rs`; `cell_char_at` made `pub(crate)` — simplifies `selected_text` and `motion::char_at`
- extract `scrollback_cell` from `geometry.rs`; `cell_url_at_scroll` simplified to 2 lines
- extract `search_args` helper from `views.rs` — deduplicates search argument assembly for zoomed and normal pane views
- extract `sep_hit` helper from `ui/layout.rs` — eliminates repeated inline bounds + distance check in `find_sep_at_pixel`
- extract `write_pixel` from `renderer/draw_fns.rs` — removes 4 inline bounds-check `if` blocks from `draw_rect_border`
- extract `select_primary_font`, `try_resolve_from_fallbacks`, `make_glyph_outline` from `renderer/glyph.rs` — reduces `resolve_glyph` complexity 14→6
- extract `apply_bell_flash`, `draw_cell` from `renderer/text.rs` — reduces `draw` complexity 12→3, `render_row` 12→6
- extract `handle_resize`, `should_swallow_key` into dedicated `impl App` block in `main.rs`; simplify `about_to_wait` using `self.request_redraw()`
- simplify `move_tab_index` in `tabs.rs` — replace early-exit match with two `if` guards
- simplify `word_forward` and `word_end` in `motion.rs` — convert loop+break patterns to `while let`; combine conditions
- extract `visual_char_action` from `handle_visual` in `keybindings.rs` — reduces `handle_visual` cognitive complexity 16→8; add 4 tests
- extract free helper functions from `renderer/text.rs` into new `renderer/draw_fns.rs` module — reduces `text.rs` by ~360 LOC; no behavior change
- extract `collect_pane_views`, `build_tab_titles` from `main.rs` into `src/views.rs`; extract `build_saved_session`, `restore_session` into `src/restore.rs` — reduces `main.rs` by ~200 LOC
- extract `plot_one_sixel`, `plot_pixel` from `plot_sixel` in `sixel.rs` — reduces plot_sixel complexity 16→4; extract `cell_out_of_pane_bounds`, `should_draw_glyph` from `render_row` and `draw_search_info`, `draw_pane_title_centered`, `draw_right_status` from `draw_status_bar` in `renderer/text.rs`
- extract `do_visual_copy`, `do_visual_yank_line`, `do_scroll_up/down/top/bottom`, `do_go_to_tab`, `do_zoom_pane`, `do_reset_font_size` from `app_state.rs`; extract `best_dir_candidate` from `focus_dir` in `layout.rs` — reduces dispatch_action 16→1, dispatch_visual_action 15→5, focus_dir 15→3; add 3 tests for best_dir_candidate
- extract `osc_set_title`, `osc_set_cwd`, `osc_set_hyperlink`, `osc_clipboard`, `char_delete_n`, `char_insert_n` from `parser.rs`; extract `strip_trailing_punct`, `stamp_url_span`, `collect_row_text` from `grid.rs`; extract `apply_pwd_token`, `apply_date_token` from `statusbar.rs`; add 14 unit tests for new helpers
- extract `pick_seq`, `handle_ctrl_only`, `visual_up_action`, `visual_down_action` from `keybindings.rs`; rewrite `handle_global_shortcuts` as a flat if-cascade — reduces cognitive complexity of `handle_global_shortcuts` (20→7), `handle_visual` (17→3), `cursor_seq` (13→1); add 14 unit tests for new helpers
- extract `drain.rs` from `main.rs`: move `drain_all`, `poll_pane_bytes`, `process_pane_bytes`, `update_tab_after_pane_poll` to dedicated module; extract `handle_focus_changed`, `handle_redraw_requested`, `copy_selection_to_clipboard`, `next_bell_wakeup` — reduces `main.rs` by ~160 LOC and 5 complex functions; add 4 unit tests
- extract `renderer/blit.rs` from `renderer/text.rs`: move `blit_color_glyph`, `blit_gray_glyph` into dedicated module with `compose_color_pixel` helper; extract `blit_glyph_pixels` from `draw_str` — reduces `draw_str` complexity from 19 to 1, reduces `renderer/text.rs` LOC by ~120
- extract `ctrl_shift_action`, `ctrl_char_action`, `alt_action` from `handle_global_shortcuts()` and `encode_ctrl_key`, `encode_alt_key`, `cursor_seq` from `handle_insert()` in `keybindings.rs`; reduces cognitive complexity from 85 to ~30
- extract `active_entry`, `active_entry_mut`, `active_grid_rows`, `move_visual_cursor`, `copy_text_to_clipboard`, `adjust_visual_scroll_up/down`, `visual_start_pos` from `dispatch_action()` in `app_state.rs`; reduces cognitive complexity from 144 to 61; add 6 tests covering previously untested arms (`VisualWordBackward`, `VisualWordEnd`, `VisualBoundaryDown`, visual coordinate adjustment on scroll)
- extract `do_auto_split`, `do_resize_pane`, `do_toggle_log`, `do_paste` from `execute_action()` in `main.rs`; extract `dispatch_visual_action`, `visual_boundary_scroll_up/down` from `dispatch_action()` in `app_state.rs`
- split `window_event()` into `handle_keyboard_input`, `handle_cursor_moved`, `handle_mouse_input`, `handle_mouse_wheel`; split `redraw()` into `collect_pane_views`, `build_tab_titles` — reduces `main.rs` cognitive complexity from 171 to 58
- split `draw_pane()` in `renderer/text.rs` into `fill_pane_background`, `search_highlight`, `resolve_cell_colors`, `draw_cell_decorations`, `draw_cursor_overlay`, `draw_scrollbar`, `draw_images`, and `draw_glyph` — reduces max function size from 419 to 130 lines
- replace nested pixel-fill double-loops in `draw_tab_bar`, `draw_status_bar`, `draw()`, `draw_pane()`, and `draw_scrollbar()` with `fill_rect` calls — eliminates 10 nested loop pairs, reducing cognitive and indentation complexity
- extract `process_pane_bytes` free function from `drain_all()` in `main.rs` — eliminates 4 levels of nesting in the PTY data loop, reducing cognitive complexity
- move test module (735 lines) from `app_state.rs` to `app_state_test.rs` — reduces `app_state.rs` from 1547 to 810 lines, mirroring the `renderer/text_test.rs` split pattern
- move input/event handler methods (`handle_search_key`, `handle_command_palette_key`, `handle_rename_key`, `handle_config_key`, `handle_keyboard_input`, `handle_cursor_moved`, `handle_mouse_input`, `handle_mouse_wheel`, `apply_config`, `reseed_pane_palettes`, `copy_current_match`, `update_search_matches`, `scroll_to_match`) from `main.rs` to `src/app_event.rs` — reduces `main.rs` from 1707 to 1341 lines
- move overlay rendering (`draw_config_panel`, `draw_command_palette`, `draw_quit_confirm`, `draw_save_session_confirm`) plus `draw_badge_label` and `draw_confirm_dialog` helpers to `renderer/overlays.rs`; extract `dim_buffer`, `fill_rect`, `draw_rect_border` primitives; move tests to `renderer/text_test.rs` — reduces `renderer/text.rs` from 3042 to 1129 lines
- extract `handle_dec_private_modes`, `handle_erase_display`, `handle_erase_line`, `handle_sgr`, `handle_char_ops` from `csi_dispatch()` in `terminal/parser.rs`; extract `handle_global_shortcuts` from `handle_key_inner()` in `input/keybindings.rs`
- extract `render_row` from `draw_pane()` in `renderer/text.rs` — moves the inner cell loop into its own method, eliminating double-nesting and reducing `draw_pane` cognitive complexity
- extract `do_set_mode`, `do_clear_scrollback`, `do_rename_tab`, `do_search_next/prev`, `do_quit` from `dispatch_action()` in `app_state.rs` — reduces cognitive complexity from 41 to 16
- extract `cell_char_at` helper from `selected_text()` and `make_char_cell` from `write_char()` in `terminal/grid.rs` — flattens deeply nested scroll/cell lookup logic
- extract `try_dispatch_overlay_key`, `do_middle_click_paste` from `handle_keyboard_input/handle_mouse_input` in `app_event.rs`
- extract `is_cell_cursor`, `is_cell_selected`, `draw_clipped_hline`, `draw_clipped_vline`, `link_underline_color`, `blit_sixel_pixel` from `renderer/text.rs` — reduces max per-function complexity from 30 → 19; simplifies `draw_cursor_overlay`, `draw_cell_decorations`, and `draw_images`
- extract `poll_pane_bytes` from `drain_all()` in `main.rs` — eliminates triple-nested loop body
- extract `parse_color_from_params` from `handle_sgr()` in `terminal/parser.rs` — reduces handle_sgr complexity from 28 → 12
- extract `ctrl_dot_next_mode` from `handle_global_shortcuts()` in `input/keybindings.rs` — removes nested mode-cycle match
- extract `draw_config_field_row` from `draw_config_panel()` in `renderer/overlays.rs` — reduces complexity from 32 → 12; introduce `FieldRowLayout` context struct
- extract `blit_glyph_badge` from `draw_badge_label()` in `renderer/overlays.rs` — reduces complexity from 19 → 1
- extract `try_start_separator_drag`, `send_pty_mouse_click`, `handle_selection_click` from `handle_mouse_input()` in `app_event.rs` — reduces complexity from 30 → 13
- extract `move_separator_drag`, `report_pty_mouse_move` from `handle_cursor_moved()` in `app_event.rs` — reduces complexity from 30 → 14
- extract `send_pty_scroll`, `viewport_scroll` from `handle_mouse_wheel()` in `app_event.rs` — reduces complexity from 21 → 3
- extract `do_toggle_fullscreen`, `do_new_tab`, `do_send_to_pty` from `execute_action()` in `main.rs` — reduces complexity from 24 → 13
- extract `update_tab_after_pane_poll` from `drain_all()` in `main.rs` — reduces complexity from 22 → 11
- extract `ctrl_special_char_action`, `shift_scroll_action` from `handle_global_shortcuts()` in `input/keybindings.rs` — reduces complexity from 25 (extreme) → 20 (very complex)
- update `.kimun.toml` fail_below to "B" now that score reached 80.1

### Documentation
- add kimun code quality gates to workflow: `.kimun.toml` config and `doc/LLMs.md` section

## [0.3.0] - 2026-05-16

### Added
- SGR overline (`\e[53m` / `\e[55m`): parse, store on cells, and render as a 1px line at the top of the cell
- OSC 52 clipboard sync: write (`OSC 52;c;<base64> ST`) copies decoded text to the host clipboard; read (`OSC 52;c;? ST`) replies with current clipboard content encoded as base64 — enables copy/paste from remote SSH sessions
- DECSCUSR (`CSI Ps SP q`): cursor shape control — block (0–2), underline (3–4), beam (5–6); shape resets to block on alternate screen entry; fish, zsh vi-mode, and Neovim now change the cursor shape automatically
- 4 px inner padding on all pane edges so text no longer touches the border
- DSR (`CSI 6 n`) and DA (`CSI c`) query-response: terminal now replies with cursor position and VT100 device attributes, fixing hangs and layout errors in vim, less, and other TUI apps that probe the terminal on startup
- DECSC/DECRC (`ESC 7` / `ESC 8`) now save and restore SGR attributes (colors, bold, dim, underline, reverse, blink, strikethrough) in addition to cursor position
- SGR italic (`\e[3m` / `\e[23m`): parse, store on cells, and render using italic font variant; bundles JetBrainsMono Italic and Bold Italic as fallback when the system font has no italic
- visual mode: vim-style scrollback selection — navigate freely with `hjkl`/arrows (scrolls at boundaries), press `v` to set the anchor, extend with `w`/`b`/`e` word motions, then `y`/`Ctrl+C` to copy; `Y` yanks the current line, `o` swaps anchor and cursor
- configurable status bar right segments via `[status_bar] right` in config; supports `%pwd` (OSC 7 cwd) and `%date{fmt}` (strftime) tokens
- `Ctrl+Q` shows a confirmation overlay when multiple tabs or panes are open; single-pane sessions exit immediately
- `Alt+1`..`Alt+9` jump directly to a tab by position (1-indexed); intercepted globally so Insert mode does not forward the sequence to the PTY
- active pane OSC title shown centered in the status bar; suppressed during search mode
- `src/search.rs` and `src/geometry.rs` extract pure functions from `App` for testability; covered by 21 new unit tests
- 23 additional tests across `renderer/glyph`, `renderer/text`, `input/keybindings`, and `tui_config` raising coverage from 63 % to ~65 %
- `src/tabs.rs` and `src/mouse.rs` extract pure functions from `App` (tab index arithmetic and mouse event encoding); covered by 25 new unit tests
- `src/statusbar.rs`, `src/font.rs` extract status bar rendering and font-size clamping; `extract_match_text` and `cell_url_at_scroll` added to `search.rs`/`geometry.rs`; covered by 27 new unit tests
- `Ctrl+Enter` toggles borderless fullscreen (all modes); inspired by Ghostty's Linux/Windows shortcut
- Dependabot configuration for automated Cargo and GitHub Actions dependency updates
- `--debug` flag: writes `DEBUG`-level logs to `~/.mmterm/debug-<timestamp>.log`; panic hook prints the log path on crash

### Fixed
- reverse video (`\e[7m`) was invisible: `write_char` pre-swapped fg/bg and the renderer swapped again, cancelling the effect; now only the renderer swaps based on `cell.reverse`
- Shift+Tab now sends the correct backtab sequence (`\x1b[Z`) to the PTY instead of a plain tab byte
- OSC 8 hyperlinks always show a dim blue underline; underline brightens on hover
- config panel navigation and edits now redraw immediately instead of waiting for the cursor-blink timer

## [0.2.0] - 2026-05-14

### Added
- configurable scrollback buffer size via `scrollback_lines` in `[terminal]` config section (default 10 000, minimum 100)
- headless renderer tests covering `FontMetrics`, `color_u32`, `dim_color`, `get_cell`, `mode_style`, and all draw paths
- glyph cache tests covering cache hit, fallback rendering, and bilinear scaling
- PTY session tests for spawn, write, and resize
- additional unit tests for config defaults, theme listing, tui_config Select cycling, and keybinding alt-modifier encoding
- renderer tests covering visual selection, search match highlighting, inactive pane dimming, underline, strikethrough, dim, reverse-video, cursor, and scrollbar rendering paths
- glyph cache tests for embedded fallback font (regular and bold) and fallback chain for unknown font families
- PTY session tests for spawn-with-cwd, default SHELL spawn, and cwd() readback
- theme system: 9 built-in themes (default, catppuccin-mocha, dracula, gruvbox-dark, monokai, nord, one-dark, solarized-dark, tokyo-night) installed to `~/.config/mmterm/themes/` on first launch
- theme selector in the config panel (← / → to cycle with live preview)
- `[theme] name` field in `config.toml`; custom themes can be added as `.toml` files in `~/.config/mmterm/themes/`
- tab bar, status bar, scrollbar, search highlights, and pane separators now use theme colors

### Performance
- cap PTY bytes parsed per frame to 256 KB and coalesce wakeup events so high-throughput commands (e.g. `find .`) render progressively in both normal and maximized windows

### Fixed
- copy selection now reads the correct content when scrolled into scrollback
- cursor is now always visible in Insert mode regardless of `?25l` sent by TUI apps (Ink, Claude Code); apps that hide the terminal cursor during rendering no longer leave it permanently invisible
- `cursor_visible` state is now saved and restored when entering/exiting the alternate screen
- OSC 8 hyperlink underline now only renders when the mouse hovers over the link, not on every cell with a URL
- default log directory is now `~/.mmterm` (created automatically) instead of `$HOME`
- glyph antialiasing now blends in linear light (gamma-2 approximation) instead of sRGB space, producing sharper text
- inactive split panes no longer shift the background color: only foreground text is dimmed; gutter pixels now correctly match the pane background

### Documentation
- add animated demo GIF to README showcasing split panes, tabs, tab rename, search, zoom, and 256-color output
- document session logging, `inactive_dim`, `detect_urls`, `Ctrl+Shift+L`, and `Ctrl+W z` in README and SPEC

## [0.1.0] - 2026-05-09

### Added

#### Terminal emulation
- SGR blink attribute (codes 5/25)
- SGR text attributes: dim, underline, strikethrough, reverse video
- DCH, ICH, ECH character editing sequences
- CHA and VPA cursor positioning sequences
- DECTCEM (cursor visibility), alternate screen, and bracketed paste
- DECSC/DECRC save/restore cursor, SGR reverse video, tab stops
- BCE — erase sequences respect current SGR background color
- Scroll down, IL/DL insert/delete lines, ESC M reverse index
- F5–F12 function key support
- DECCKM mode for readline / history-substring-search compatibility
- OSC 0/2 window title reflected in tab bar
- OSC 7 current working directory shown in status bar
- OSC 8 clickable hyperlinks with blue underline and pointer cursor
- Visual bell flash on BEL (0x07)
- Mouse reporting and selection rendering
- plain-text URL auto-detection and click-to-open; trailing `)`, `.`, `,`, and similar punctuation stripped from matched links

#### Search
- Scrollback search with live match highlighting (`/` in Normal mode)
- Regex search support
- Copy matched text to clipboard
- Clear scrollback action

#### UI / panes
- Split-pane support with binary-tree layout (horizontal and vertical)
- Vim-style pane focus navigation (`Ctrl+W h/j/k/l`)
- Pane zoom — toggle full-window focus (`Ctrl+W z`); `ZoomPane` action dispatched in both normal and `Ctrl+W` key paths
- `q` in Normal mode closes the active pane, not the application
- pane auto-closes when the shell process exits (`exit` or `Ctrl+D`)
- immediate redraw on tab switch and `Ctrl+W` actions
- Scrollbar and improved keyboard scroll bindings
- Configurable inactive pane dimming
- Tab activity dot indicator

#### Tabs
- Multi-tab support with tab bar (`Ctrl+T`, `Ctrl+PageUp/Down`)
- Tab renaming with inline edit in tab bar
- Tab reordering with `Ctrl+Shift+PageUp/Down`
- New tabs and split panes inherit the current working directory

#### Fonts and rendering
- Color emoji support via FreeType CBDT/CBLC; tab bar glyph advance corrected after emoji so spacing is preserved
- Wide-character and glyph fallback font support
- correct font metrics computation for accurate cell sizing and glyph placement
- Per-tab font size (`Ctrl++` / `Ctrl+-` / `Ctrl+0`)
- Cursor blink resets on keypress

#### Configuration
- System font loading with bundled JetBrains Mono fallback
- Full 16-color ANSI palette theming
- TUI config panel (`Ctrl+,`) — edit settings in-process
- Configurable cursor blink interval
- Session logging: `Ctrl+Shift+L` toggles PTY output capture per-pane; active pane shows a `● REC` badge in the status bar; configurable via `[logging]` section (`auto_log`, `log_dir`)

#### Input
- Modal input: Insert, Normal, Visual, Search modes (vim-style); `Escape` passes through to the PTY in Insert mode, `Ctrl+.` cycles between modes
- `Alt+Tab` modifier state fully consumed so bare tab keystrokes don't leak into the PTY; modifier state resets on focus loss
- `Home`/`End` send standard VT sequences for readline compatibility
- Mouse selection and copy/paste support
- `Ctrl+C` copy in Visual mode
- `Ctrl+Shift+C` / `Ctrl+Shift+V` clipboard bindings

#### Infrastructure
- GitHub Actions CI (fmt, clippy -D warnings, test)
- Release workflow: multi-platform binaries (Linux x86_64/aarch64, macOS x86_64/aarch64), tar.gz archives, SHA256 checksums
- Desktop install script
- App icon with MM branding
- event loop yields on idle to eliminate CPU busy-loop during quiescent periods

[Unreleased]: https://github.com/roramirez/mmterm/compare/v0.11.0...HEAD
[0.11.0]: https://github.com/roramirez/mmterm/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/roramirez/mmterm/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/roramirez/mmterm/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/roramirez/mmterm/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/roramirez/mmterm/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/roramirez/mmterm/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/roramirez/mmterm/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/roramirez/mmterm/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/roramirez/mmterm/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/roramirez/mmterm/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/roramirez/mmterm/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/roramirez/mmterm/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/roramirez/mmterm/releases/tag/v0.1.0
