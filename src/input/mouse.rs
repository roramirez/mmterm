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

#[cfg(test)]
#[path = "mouse_test.rs"]
mod tests;
