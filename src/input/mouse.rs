/// Encodes a mouse event as bytes to send to the PTY.
///
/// `sgr=true`  → SGR extended encoding (`\x1b[<btn;col;rowM` / `m`)
/// `sgr=false` → X10/normal encoding (clamped to fit in a byte)
pub fn encode_mouse_event(btn: u8, col: usize, row: usize, release: bool, sgr: bool) -> Vec<u8> {
    if sgr {
        let suffix = if release { 'm' } else { 'M' };
        format!("\x1b[<{};{};{}{}", btn, col + 1, row + 1, suffix).into_bytes()
    } else {
        // X10 encoding: each coordinate is offset by 32 and clamped to a byte.
        let b = btn + 32;
        let c = (col + 1 + 32) as u8;
        let r = (row + 1 + 32) as u8;
        vec![0x1b, b'[', b'M', b, c, r]
    }
}

/// Turns a stream of pixel scroll deltas into whole lines.
///
/// A trackpad reports many small deltas per gesture. Rounding each one up to a
/// line makes the view race; this keeps the sub-line remainder and releases a
/// line only once a full cell height has been covered.
#[derive(Debug, Default)]
pub struct ScrollAccumulator {
    remainder: f32,
}

impl ScrollAccumulator {
    /// Adds `pixels` of scroll (positive = up) and returns the whole lines now
    /// due, with the same sign. A reversal drops the pending remainder so the
    /// view responds to the new direction from a clean start.
    pub fn push_pixels(&mut self, pixels: f32, cell_height: u32) -> i32 {
        if !pixels.is_finite() || cell_height == 0 {
            return 0;
        }
        if pixels * self.remainder < 0.0 {
            self.remainder = 0.0;
        }
        self.remainder += pixels / cell_height as f32;
        let whole = self.remainder.trunc();
        self.remainder -= whole;
        whole as i32
    }
}

/// Lines for one wheel notch (`LineDelta`): at least one line per event, as a
/// notch is a deliberate step even when the OS reports it as a fraction.
pub fn wheel_notch_lines(delta: f32) -> i32 {
    if !delta.is_finite() || delta == 0.0 {
        return 0;
    }
    let lines = delta.abs().ceil() as i32;
    if delta > 0.0 { lines } else { -lines }
}

/// What a wheel movement over a pane does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelTarget {
    /// Report it to the program as mouse button 64/65 events.
    Report,
    /// Translate it into cursor Up/Down key presses ("alternate scroll").
    CursorKeys,
    /// Scroll mmterm's own view of the scrollback.
    Viewport,
}

/// The pane state that decides where a wheel movement goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WheelContext {
    /// Mouse reporting mode requested by the program (0 = off, else 1000/1002/1003).
    pub mouse_mode: u16,
    /// The pane shows the alternate screen (`less`, `man`, a pager).
    pub alt_screen: bool,
    /// DEC private mode `?1007`; on unless the program reset it.
    pub alternate_scroll: bool,
    /// Shift is held: the user asks for mmterm's own scroll.
    pub bypass: bool,
    /// Key presses currently reach the program (Insert mode).
    pub keys_to_program: bool,
}

/// Snapshot of the active pane's grid taken for one wheel event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WheelState {
    pub mouse_mode: u16,
    pub mouse_sgr: bool,
    pub alt_screen: bool,
    pub alternate_scroll: bool,
    pub application_cursor_keys: bool,
    pub rows: usize,
}

/// Decides what the wheel does. A program that asked for mouse reports gets
/// them, as before. Otherwise the alternate screen has no scrollback worth
/// showing, so the wheel becomes cursor keys there unless the program turned
/// `?1007` off, Shift is held, or the keyboard is not going to the program.
pub fn wheel_target(ctx: WheelContext) -> WheelTarget {
    if ctx.mouse_mode >= 1000 {
        WheelTarget::Report
    } else if ctx.alt_screen && ctx.alternate_scroll && ctx.keys_to_program && !ctx.bypass {
        WheelTarget::CursorKeys
    } else {
        WheelTarget::Viewport
    }
}

/// Key presses sent per line of wheel movement. One, like the scrollback: a
/// trackpad gesture is already measured in real lines.
pub const ALT_SCROLL_KEYS_PER_LINE: usize = 1;

/// Number of cursor keys for a wheel movement of `lines` (either sign), never
/// more than one screenful (`rows`) per event so a wild delta cannot flood the
/// program.
pub fn alt_scroll_key_count(lines: i32, rows: usize) -> usize {
    (lines.unsigned_abs() as usize)
        .saturating_mul(ALT_SCROLL_KEYS_PER_LINE)
        .min(rows.max(1))
}

/// Bytes for an alternate-scroll movement: `lines` > 0 (wheel up) sends cursor
/// Up, < 0 cursor Down, in SS3 form when the program enabled application
/// cursor keys (DECCKM) and CSI form otherwise.
pub fn encode_alt_scroll(lines: i32, rows: usize, application_cursor_keys: bool) -> Vec<u8> {
    let key: &[u8] = match (lines > 0, application_cursor_keys) {
        (true, true) => b"\x1bOA",
        (true, false) => b"\x1b[A",
        (false, true) => b"\x1bOB",
        (false, false) => b"\x1b[B",
    };
    key.repeat(alt_scroll_key_count(lines, rows))
}

#[cfg(test)]
#[path = "mouse_test.rs"]
mod tests;
