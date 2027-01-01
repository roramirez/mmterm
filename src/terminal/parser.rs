use super::grid::{Color, CursorShape, Grid, ShellState};

fn param_or_one(p: u16) -> usize {
    p.max(1) as usize
}
use super::sixel::SixelDecoder;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use vte::{Params, Parser, Perform};

pub struct TerminalParser {
    parser: Parser,
}

impl Default for TerminalParser {
    fn default() -> Self {
        Self {
            parser: Parser::new(),
        }
    }
}

impl TerminalParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process(&mut self, bytes: &[u8], grid: &mut Grid) {
        let mut performer = Performer {
            grid,
            dcs_kind: None,
            sixel_decoder: None,
            sixel_col: 0,
            sixel_row: 0,
        };
        for &byte in bytes {
            self.parser.advance(&mut performer, byte);
        }
    }
}

enum DcsKind {
    Sixel,
    Unknown,
}

fn cursor_shape_from_param(p0: u16) -> CursorShape {
    match p0 {
        3 | 4 => CursorShape::Underline,
        5 | 6 => CursorShape::Beam,
        _ => CursorShape::Block,
    }
}

/// True for a CSI sequence with no private marker, no intermediates and no
/// parameters. vte reports an omitted parameter as a single `0`.
fn is_bare_csi(ps: &[u16], intermediates: &[u8]) -> bool {
    intermediates.is_empty() && ps.len() <= 1 && ps.first().copied().unwrap_or(0) == 0
}

fn sgr_should_reset(ps: &[u16]) -> bool {
    ps.is_empty() || (ps.len() == 1 && ps[0] == 0)
}

/// Colon-form colour: `38:5:n`, `38:2:r:g:b` or `38:2::r:g:b` (with colour-space id).
fn parse_color_from_subparams(g: &[u16], palette: &[Color; 16]) -> Option<Color> {
    match g.get(1)? {
        5 => g.get(2).map(|&n| color256(n as u8, palette)),
        2 => {
            // 6 entries means the colour-space id slot is present and must be skipped.
            let start = if g.len() >= 6 { 3 } else { 2 };
            let r = *g.get(start)? as u8;
            let gr = *g.get(start + 1)? as u8;
            let b = *g.get(start + 2)? as u8;
            Some(Color::rgb(r, gr, b))
        }
        _ => None,
    }
}

struct Performer<'a> {
    grid: &'a mut Grid,
    dcs_kind: Option<DcsKind>,
    sixel_decoder: Option<SixelDecoder>,
    sixel_col: usize,
    sixel_row: usize,
}

impl Performer<'_> {
    fn handle_dec_private_modes(&mut self, action: char, p0: u16) {
        // DECRQM (CSI ? Ps $ p): reply CSI ? Ps ; Pm $ y.
        if action == 'p' {
            let resp = format!("\x1b[?{};{}$y", p0, self.decrqm_state(p0));
            self.grid
                .pending_responses
                .extend_from_slice(resp.as_bytes());
            return;
        }
        // Only DECSET (h) / DECRST (l) toggle modes; `on` is meaningless otherwise
        // and the `('h' | 'l', _)` patterns keep other actions out of these arms.
        let on = action == 'h';
        match (action, p0) {
            ('h' | 'l', 1) => self.grid.application_cursor_keys = on,
            ('h' | 'l', 5) => self.grid.reverse_video = on,
            ('h' | 'l', 6) => self.grid.set_origin_mode(on),
            ('h' | 'l', 7) => self.grid.autowrap = on,
            ('h' | 'l', 25) => self.grid.cursor_visible = on,
            ('h' | 'l', 1000 | 1002 | 1003) => self.grid.mouse_mode = if on { p0 } else { 0 },
            ('h' | 'l', 1004) => self.grid.focus_report = on,
            ('h' | 'l', 1006) => self.grid.mouse_sgr = on,
            ('h' | 'l', 2004) => self.grid.bracketed_paste = on,
            ('h' | 'l', 2026) => self
                .grid
                .set_synchronized_output(on, std::time::Instant::now()),
            ('h', 1049) => self.grid.enter_alternate_screen(),
            ('l', 1049) => self.grid.exit_alternate_screen(),
            _ => {}
        }
    }

    // DECRQM reply state for a DEC private mode: 0 = not recognized, 1 = set, 2 = reset.
    fn decrqm_state(&self, mode: u16) -> u8 {
        let g = &self.grid;
        let set = match mode {
            1 => g.application_cursor_keys,
            5 => g.reverse_video,
            6 => g.origin_mode,
            7 => g.autowrap,
            25 => g.cursor_visible,
            1000 | 1002 | 1003 => g.mouse_mode == mode,
            1004 => g.focus_report,
            1006 => g.mouse_sgr,
            1049 => g.in_alternate_screen(),
            2004 => g.bracketed_paste,
            2026 => g.synchronized_output,
            _ => return 0,
        };
        2 - u8::from(set)
    }

    fn erase_partial_row(&mut self, row: usize, col_start: usize, col_end: usize) {
        let cols = self.grid.cols;
        let blank = self.grid.erase_cell();
        self.grid.cells[row * cols + col_start..row * cols + col_end].fill(blank);
    }

    fn handle_erase_display(&mut self, p0: u16) {
        let row = self.grid.cursor_row;
        let col = self.grid.cursor_col;
        match p0 {
            0 => {
                self.erase_partial_row(row, col, self.grid.cols);
                for r in (row + 1)..self.grid.rows {
                    self.grid.clear_line(r);
                }
            }
            1 => {
                self.erase_partial_row(row, 0, col + 1);
                for r in 0..row {
                    self.grid.clear_line(r);
                }
            }
            2 | 3 => self.grid.clear_screen(),
            _ => {}
        }
    }

    fn handle_insert_line(&mut self, n: usize) {
        let saved_top = self.grid.scroll_top;
        self.grid.scroll_top = self.grid.cursor_row;
        self.grid.scroll_down(n);
        self.grid.scroll_top = saved_top;
        self.grid.cursor_col = 0;
    }

    fn handle_delete_line(&mut self, n: usize) {
        let saved_top = self.grid.scroll_top;
        self.grid.scroll_top = self.grid.cursor_row;
        self.grid.scroll_up(n);
        self.grid.scroll_top = saved_top;
        self.grid.cursor_col = 0;
    }

    fn handle_erase_line(&mut self, p0: u16) {
        let row = self.grid.cursor_row;
        let col = self.grid.cursor_col;
        match p0 {
            0 => self.erase_partial_row(row, col, self.grid.cols),
            1 => self.erase_partial_row(row, 0, col + 1),
            2 => self.grid.clear_line(row),
            _ => {}
        }
    }

    fn apply_sgr_color_param(&mut self, ps: &[u16], i: usize, fg: bool) -> usize {
        if let Some((color, skip)) = parse_color_from_params(ps, i, &self.grid.palette) {
            if fg {
                self.grid.fg = color;
            } else {
                self.grid.bg = color;
            }
            skip
        } else {
            0
        }
    }

    /// `groups[i]` holds parameter `i` with its colon-separated subparameters;
    /// `ps[i] == groups[i][0]` is the flat view used by the legacy semicolon forms.
    fn handle_sgr(&mut self, ps: &[u16], groups: &[&[u16]]) {
        if sgr_should_reset(ps) {
            self.grid.reset_sgr();
            return;
        }
        let mut i = 0;
        while i < ps.len() {
            let sub = groups.get(i).map(|g| &g[..]).unwrap_or(&[]);
            match ps[i] {
                0 => self.grid.reset_sgr(),
                // `4:0` disables underline; `4:1`..`4:5` pick a style we render as a
                // plain underline. A bare `4` (no subparameter) also enables it.
                4 => self.grid.underline = sub.get(1).copied().unwrap_or(1) != 0,
                // Colon form of 38/48 — the whole colour lives in this one parameter.
                38 | 48 if sub.len() > 1 => {
                    if let Some(c) = parse_color_from_subparams(sub, &self.grid.palette) {
                        if ps[i] == 38 {
                            self.grid.fg = c;
                        } else {
                            self.grid.bg = c;
                        }
                    }
                }
                1 => self.grid.bold = true,
                2 => self.grid.dim = true,
                3 => self.grid.italic = true,
                5 => self.grid.blink = true,
                7 => self.grid.reverse = true,
                9 => self.grid.strikethrough = true,
                22 => {
                    self.grid.bold = false;
                    self.grid.dim = false;
                }
                23 => self.grid.italic = false,
                24 => self.grid.underline = false,
                25 => self.grid.blink = false,
                27 => self.grid.reverse = false,
                29 => self.grid.strikethrough = false,
                53 => self.grid.overline = true,
                55 => self.grid.overline = false,
                n @ 30..=37 => self.grid.fg = self.grid.palette[(n - 30) as usize],
                39 => self.grid.fg = self.grid.default_fg,
                n @ 40..=47 => self.grid.bg = self.grid.palette[(n - 40) as usize],
                49 => self.grid.bg = self.grid.default_bg,
                n @ 90..=97 => self.grid.fg = self.grid.palette[(n - 90 + 8) as usize],
                n @ 100..=107 => self.grid.bg = self.grid.palette[(n - 100 + 8) as usize],
                38 => i += self.apply_sgr_color_param(ps, i, true),
                48 => i += self.apply_sgr_color_param(ps, i, false),
                _ => {}
            }
            i += 1;
        }
    }

    fn handle_char_ops(&mut self, action: char, p0: u16) {
        let n = param_or_one(p0);
        let row = self.grid.cursor_row;
        let col = self.grid.cursor_col;
        let cols = self.grid.cols;
        let blank = self.grid.erase_cell();
        match action {
            'P' => char_delete_n(&mut self.grid.cells, row, col, cols, n, blank),
            '@' => char_insert_n(&mut self.grid.cells, row, col, cols, n, blank),
            'X' => {
                for c in col..(col + n).min(cols) {
                    self.grid.cells[row * cols + c] = blank.clone();
                }
            }
            _ => {}
        }
    }

    // REP (CSI Ps b): re-emit the last printed graphic character `n` times.
    fn handle_repeat(&mut self, n: usize) {
        let Some(c) = self.grid.last_printed else {
            return;
        };
        for _ in 0..n {
            self.grid.write_char(c);
        }
    }

    fn handle_scroll_region(&mut self, p0: u16, p1: u16) {
        let top = (p0.saturating_sub(1) as usize).min(self.grid.max_row());
        let bot = if p1 == 0 {
            self.grid.max_row()
        } else {
            (p1 - 1) as usize
        }
        .min(self.grid.max_row());
        self.grid.scroll_top = top;
        self.grid.scroll_bottom = bot;
        self.grid.cursor_row = top;
        self.grid.cursor_col = 0;
    }
}

impl Perform for Performer<'_> {
    fn print(&mut self, c: char) {
        self.grid.write_char(c);
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\r' => self.grid.cursor_col = 0,
            b'\n' => self.grid.advance_row(),
            0x08 if self.grid.cursor_col > 0 => {
                self.grid.cursor_col -= 1;
            }
            0x07 => self.grid.bell_pending = true,
            // HT: advance to the next tab stop
            0x09 => self.grid.tab_forward(1),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        let groups: Vec<&[u16]> = params.iter().collect();
        let ps: Vec<u16> = groups.iter().map(|g| g[0]).collect();
        let p0 = ps.first().copied().unwrap_or(0);
        let p1 = ps.get(1).copied().unwrap_or(0);

        // All `?`-prefixed sequences (set/reset with h/l, and DECRQM query with
        // `$ p`) are handled together; vte reports the `$` in the intermediates.
        if intermediates.first() == Some(&b'?') {
            self.handle_dec_private_modes(action, p0);
            return;
        }

        match action {
            'A' => self.grid.cursor_row = self.grid.cursor_row.saturating_sub(param_or_one(p0)),
            'B' => {
                self.grid.cursor_row =
                    (self.grid.cursor_row + param_or_one(p0)).min(self.grid.max_row());
            }
            'C' => {
                self.grid.cursor_col =
                    (self.grid.cursor_col + param_or_one(p0)).min(self.grid.max_col());
            }
            'D' => self.grid.cursor_col = self.grid.cursor_col.saturating_sub(param_or_one(p0)),
            // Cursor position (row;col, 1-indexed)
            'H' | 'f' => {
                self.grid
                    .set_cursor_row_addressed(p0.saturating_sub(1) as usize);
                self.grid.cursor_col = (p1.saturating_sub(1) as usize).min(self.grid.max_col());
            }
            'J' => self.handle_erase_display(p0),
            'K' => self.handle_erase_line(p0),
            'm' => self.handle_sgr(&ps, &groups),
            'S' => self.grid.scroll_up(param_or_one(p0)),
            'T' => self.grid.scroll_down(param_or_one(p0)),
            // Insert Line
            'L' => self.handle_insert_line(param_or_one(p0)),
            // Delete Line
            'M' => self.handle_delete_line(param_or_one(p0)),
            'P' | '@' | 'X' => self.handle_char_ops(action, p0),
            // REP: repeat the last printed graphic character Ps times (default 1)
            'b' => self.handle_repeat(param_or_one(p0)),
            // CHA: cursor horizontal absolute (1-indexed)
            'G' => self.grid.cursor_col = (p0.saturating_sub(1) as usize).min(self.grid.max_col()),
            // VPA: vertical position absolute (1-indexed)
            'd' => self
                .grid
                .set_cursor_row_addressed(p0.saturating_sub(1) as usize),
            // DSR: respond with cursor position (CSI 6 n → CSI row;col R)
            'n' if p0 == 6 => {
                let resp = format!(
                    "\x1b[{};{}R",
                    self.grid.reported_cursor_row() + 1,
                    self.grid.cursor_col + 1
                );
                self.grid
                    .pending_responses
                    .extend_from_slice(resp.as_bytes());
            }
            // DA: device attributes (CSI c → CSI ?1;0c)
            'c' if p0 == 0 => self.grid.pending_responses.extend_from_slice(b"\x1b[?1;0c"),
            // DECSCUSR: cursor shape (CSI Ps SP q)
            'q' if intermediates == b" " => {
                // `CSI 0 SP q` resets to the configured default shape.
                self.grid.cursor_shape = if p0 == 0 {
                    self.grid.default_cursor_shape
                } else {
                    cursor_shape_from_param(p0)
                };
            }
            // XTVERSION (CSI > q / CSI > 0 q): reply DCS > | name version ST
            'q' if intermediates == b">" && p0 == 0 => {
                let resp = format!("\x1bP>|mmterm {}\x1b\\", env!("MMTERM_VERSION"));
                self.grid
                    .pending_responses
                    .extend_from_slice(resp.as_bytes());
            }
            // Set scroll region
            'r' => self.handle_scroll_region(p0, p1),
            // TBC: clear the tab stop at the cursor (0, default) or all of them (3)
            'g' if intermediates.is_empty() => match p0 {
                0 => self.grid.clear_tab_stop(),
                3 => self.grid.clear_all_tab_stops(),
                _ => {}
            },
            // CHT / CBT: forward / backward Ps tab stops (default 1)
            'I' if intermediates.is_empty() => self.grid.tab_forward(param_or_one(p0)),
            'Z' if intermediates.is_empty() => self.grid.tab_backward(param_or_one(p0)),
            // SCOSC / SCORC: save / restore the cursor position. Only the bare
            // form: `CSI Pl ; Pr s` is DECSLRM, and `CSI > u`, `CSI < u`,
            // `CSI = u` and `CSI Ps u` belong to the kitty keyboard protocol.
            's' if is_bare_csi(&ps, intermediates) => self.grid.save_cursor_position(),
            'u' if is_bare_csi(&ps, intermediates) => self.grid.restore_cursor_position(),
            _ => {}
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], bell_terminated: bool) {
        osc_set_title(self.grid, params);
        osc_set_cwd(self.grid, params);
        osc_set_hyperlink(self.grid, params);
        osc_clipboard(self.grid, params);
        osc_color_query(self.grid, params);
        osc_palette(self.grid, params, bell_terminated);
        osc_shell_integration(self.grid, params);
        osc_notification(self.grid, params);
    }
    fn hook(&mut self, _params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        // Sixel graphics: DCS P...q (final char = 'q', no intermediates)
        if action == 'q' && intermediates.is_empty() {
            self.dcs_kind = Some(DcsKind::Sixel);
            self.sixel_decoder = Some(SixelDecoder::new());
            self.sixel_col = self.grid.cursor_col;
            self.sixel_row = self.grid.cursor_row;
        } else {
            self.dcs_kind = Some(DcsKind::Unknown);
        }
    }

    fn put(&mut self, byte: u8) {
        if let (Some(DcsKind::Sixel), Some(dec)) = (&self.dcs_kind, &mut self.sixel_decoder) {
            dec.feed_byte(byte);
        }
        // Unknown DCS: silently discard bytes.
    }

    fn unhook(&mut self) {
        if let (Some(DcsKind::Sixel), Some(mut img)) = (
            self.dcs_kind.take(),
            self.sixel_decoder.take().and_then(|d| d.finish()),
        ) {
            img.col = self.sixel_col;
            img.row = self.sixel_row;
            self.grid.images.push(img);
            // Cursor advance is intentionally omitted: the parser has no
            // access to FontMetrics. Real sixel producers (chafa, libsixel,
            // img2sixel) always send an explicit cursor-positioning escape
            // after the image.
        }
        self.sixel_decoder = None;
        self.dcs_kind = None;
    }
    fn esc_dispatch(&mut self, intermediates: &[u8], _ignore: bool, byte: u8) {
        match (intermediates, byte) {
            // DEC Special Graphics (line drawing): ESC ( 0 = on, ESC ( B = ASCII
            (b"(", b'0') => self.grid.charset_drawing = true,
            (b"(", b'B') => self.grid.charset_drawing = false,
            ([], b'M') => {
                // Reverse index: move up, or scroll content down if at top of scroll region
                if self.grid.cursor_row > self.grid.scroll_top {
                    self.grid.cursor_row -= 1;
                } else {
                    self.grid.scroll_down(1);
                }
            }
            ([], b'7') => {
                // DECSC: save cursor position and SGR attributes
                self.grid.save_cursor();
            }
            ([], b'8') => {
                // DECRC: restore cursor position and SGR attributes
                self.grid.restore_cursor();
            }
            // HTS: set a tab stop at the cursor column
            ([], b'H') => self.grid.set_tab_stop(),
            ([], b'c') => {
                // RIS: Full Reset — clear all state as if freshly opened
                self.grid.reset();
            }
            _ => {}
        }
    }
}

fn char_delete_n(
    cells: &mut [super::grid::Cell],
    row: usize,
    col: usize,
    cols: usize,
    n: usize,
    blank: super::grid::Cell,
) {
    let n = n.min(cols - col);
    for c in col..cols {
        cells[row * cols + c] = if c + n < cols {
            cells[row * cols + c + n].clone()
        } else {
            blank.clone()
        };
    }
}

fn char_insert_n(
    cells: &mut [super::grid::Cell],
    row: usize,
    col: usize,
    cols: usize,
    n: usize,
    blank: super::grid::Cell,
) {
    let n = n.min(cols - col);
    for c in (col..cols).rev() {
        cells[row * cols + c] = if c >= col + n {
            cells[row * cols + c - n].clone()
        } else {
            blank.clone()
        };
    }
}

fn osc_set_title(grid: &mut Grid, params: &[&[u8]]) {
    if let [code, title] = params
        && matches!(*code, b"0" | b"1" | b"2")
        && let Ok(s) = std::str::from_utf8(title)
    {
        let t = s.trim();
        grid.osc_title = if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        };
    }
}

fn osc_set_cwd(grid: &mut Grid, params: &[&[u8]]) {
    if let [b"7", uri] = params
        && let Ok(s) = std::str::from_utf8(uri)
    {
        grid.cwd = parse_osc7_uri(s);
    }
}

fn osc_set_hyperlink(grid: &mut Grid, params: &[&[u8]]) {
    if let [osc, _, uri, ..] = params
        && *osc == b"8"
    {
        if uri.is_empty() {
            grid.current_url = None;
        } else if let Ok(s) = std::str::from_utf8(uri) {
            grid.current_url = Some(std::sync::Arc::new(s.to_string()));
        }
    }
}

fn osc_clipboard(grid: &mut Grid, params: &[&[u8]]) {
    if let [b"52", _sel, data] = params {
        if *data == b"?" {
            grid.pending_clipboard_read = true;
        } else if let Ok(decoded) = BASE64.decode(data)
            && let Ok(text) = std::str::from_utf8(&decoded)
        {
            grid.pending_clipboard_write = Some(text.to_string());
        }
    }
}

fn osc_shell_integration(grid: &mut Grid, params: &[&[u8]]) {
    if params.len() < 2 || params[0] != b"133" {
        return;
    }
    match params[1] {
        b"A" => {
            grid.last_exit_code = None;
            grid.shell_state = ShellState::PromptStart;
        }
        b"B" => grid.shell_state = ShellState::Prompt,
        b"C" => grid.shell_state = ShellState::Running,
        b"D" => {
            let code = params
                .get(2)
                .and_then(|p| std::str::from_utf8(p).ok())
                .and_then(|s| s.parse::<i32>().ok());
            grid.shell_state = ShellState::Finished;
            grid.last_exit_code = code;
            if code.is_some() {
                grid.pending_command_exit = code;
            }
        }
        _ => {}
    }
}

/// Respond to OSC 10 (foreground) / OSC 11 (background) color *queries*
/// (`OSC 10 ; ? ST`). Reports the active theme color in the xterm
/// `rgb:RRRR/GGGG/BBBB` 16-bit format so TUIs (Neovim's `background=auto`, etc.)
/// can auto-detect a dark/light theme. Color *set* requests are ignored.
fn osc_color_query(grid: &mut Grid, params: &[&[u8]]) {
    let [code, b"?"] = params else { return };
    let (n, color) = match *code {
        b"10" => (10, grid.default_fg),
        b"11" => (11, grid.default_bg),
        _ => return,
    };
    let resp = format!("\x1b]{};{}\x1b\\", n, xterm_rgb_spec(color));
    grid.pending_responses.extend_from_slice(resp.as_bytes());
}

/// A color in the 16-bit `rgb:RRRR/GGGG/BBBB` form xterm uses in its replies.
fn xterm_rgb_spec(c: Color) -> String {
    format!(
        "rgb:{:02x}{:02x}/{:02x}{:02x}/{:02x}{:02x}",
        c.r, c.r, c.g, c.g, c.b, c.b
    )
}

/// One `rgb:` component: 1 to 4 hex digits, scaled to 8 bits.
fn parse_rgb_component(s: &str) -> Option<u8> {
    if s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    let max = (1u32 << (4 * s.len())) - 1;
    Some(((v * 255 + max / 2) / max) as u8)
}

/// Parse an OSC color spec: `#RRGGBB` or `rgb:R/G/B` with 1 to 4 hex digits
/// per component (`rgb:RR/GG/BB`, and the `rgb:RRRR/GGGG/BBBB` of the replies).
/// Color names and the other XParseColor forms are not supported.
fn parse_color_spec(spec: &str) -> Option<Color> {
    if let Some(hex) = spec.strip_prefix('#') {
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(hex, 16).ok()?;
        return Some(Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    let mut parts = spec.strip_prefix("rgb:")?.split('/');
    let r = parse_rgb_component(parts.next()?)?;
    let g = parse_rgb_component(parts.next()?)?;
    let b = parse_rgb_component(parts.next()?)?;
    parts.next().is_none().then_some(Color::rgb(r, g, b))
}

fn parse_color_index(raw: &[u8]) -> Option<u8> {
    std::str::from_utf8(raw).ok()?.parse::<u8>().ok()
}

/// OSC 4 (query or change palette entries) and OSC 104 (reset them).
///
/// `OSC 4 ; c ; spec [; c ; spec ...]`: a `?` spec is answered with
/// `OSC 4 ; c ; rgb:RRRR/GGGG/BBBB` for any of the 256 colors, ended with the
/// terminator the query used, as xterm does; any other spec sets entry `c`.
/// Only the 16 ANSI colors can be changed: the rest of the 256-color table is
/// computed, not stored.
///
/// `OSC 104 [; c ...]`: reset the given entries, or all of them when none is
/// given, to the theme's colors.
fn osc_palette(grid: &mut Grid, params: &[&[u8]], bell_terminated: bool) {
    match params {
        [b"4", pairs @ ..] => {
            for [raw_index, spec] in pairs.as_chunks::<2>().0 {
                let Some(index) = parse_color_index(raw_index) else {
                    continue;
                };
                if *spec == b"?" {
                    let color = color256(index, &grid.palette);
                    let end = if bell_terminated { "\x07" } else { "\x1b\\" };
                    let resp = format!("\x1b]4;{};{}{}", index, xterm_rgb_spec(color), end);
                    grid.pending_responses.extend_from_slice(resp.as_bytes());
                } else if let Some(color) =
                    std::str::from_utf8(spec).ok().and_then(parse_color_spec)
                    && let Some(slot) = grid.palette.get_mut(index as usize)
                {
                    *slot = color;
                }
            }
        }
        [b"104", indices @ ..] => {
            if indices.iter().all(|i| i.is_empty()) {
                grid.reset_palette();
                return;
            }
            for raw in indices {
                if let Some(index) = parse_color_index(raw) {
                    grid.reset_palette_entry(index as usize);
                }
            }
        }
        _ => {}
    }
}

fn osc_notification(grid: &mut Grid, params: &[&[u8]]) {
    if let [b"777", b"notify", title, body] = params
        && let (Ok(t), Ok(b)) = (std::str::from_utf8(title), std::str::from_utf8(body))
    {
        grid.pending_notification = Some((t.to_owned(), b.to_owned()));
    }
}

fn parse_osc7_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    if rest.starts_with('/') {
        Some(rest.to_string())
    } else {
        rest.find('/').map(|i| rest[i..].to_string())
    }
}

#[cfg(test)]
#[path = "parser_test.rs"]
mod tests;

#[cfg(test)]
#[path = "scenario_test.rs"]
mod scenarios;

/// Parse an SGR 38/48 extended color from `ps[i..]`.
/// Returns `Some((color, skip))` where `skip` is the number of extra indices consumed.
fn parse_color_from_params(ps: &[u16], i: usize, palette: &[Color; 16]) -> Option<(Color, usize)> {
    let sub = ps.get(i + 1)?;
    match sub {
        5 => ps.get(i + 2).map(|&n| (color256(n as u8, palette), 2)),
        2 => {
            let r = *ps.get(i + 2)? as u8;
            let g = *ps.get(i + 3)? as u8;
            let b = *ps.get(i + 4)? as u8;
            Some((Color::rgb(r, g, b), 4))
        }
        _ => None,
    }
}

fn color256(n: u8, palette: &[Color; 16]) -> Color {
    if n < 16 {
        return palette[n as usize];
    }
    if n >= 232 {
        let v = 8 + (n - 232) * 10;
        return Color::rgb(v, v, v);
    }
    let idx = n - 16;
    let b = idx % 6;
    let g = (idx / 6) % 6;
    let r = idx / 36;
    let f = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
    Color::rgb(f(r), f(g), f(b))
}
