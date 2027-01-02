//! Underline styles for SGR `4:n` / `21`: single, double, curly, dotted, dashed.
//!
//! Every style stays inside the bottom rows of its cell and is clipped to the
//! pane rect. Stroke thickness and wave amplitude derive from the cell height,
//! which already includes the display scale, so the shapes stay visible on HiDPI.

use crate::terminal::grid::UnderlineStyle;

/// Cell geometry and clip rect an underline is drawn into.
#[derive(Clone, Copy)]
pub(super) struct UnderlineArea {
    pub x: u32,
    pub y: u32,
    /// Width to cover (two cells for a wide character).
    pub w: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    /// `[x, y, w, h]` of the pane; nothing is painted outside it.
    pub clip: [u32; 4],
}

/// Stroke thickness in physical pixels: 1 px up to a 31 px cell, then grows.
pub(super) fn stroke(cell_h: u32) -> u32 {
    (cell_h / 16).max(1)
}

fn put(buf: &mut [u32], buf_width: u32, x: u32, y: u32, clip: [u32; 4], color: u32) {
    let [rx, ry, rw, rh] = clip;
    if x < rx || x >= rx + rw || y < ry || y >= ry + rh || x >= buf_width {
        return;
    }
    let idx = y as usize * buf_width as usize + x as usize;
    if let Some(px) = buf.get_mut(idx) {
        *px = color;
    }
}

/// Paint columns `a.x..a.x + a.w` on rows `top..top + thick` where `on(rel_x)` holds.
fn band(
    buf: &mut [u32],
    buf_width: u32,
    a: &UnderlineArea,
    top: u32,
    thick: u32,
    color: u32,
    on: impl Fn(u32) -> bool,
) {
    for rel in 0..a.w {
        if !on(rel) {
            continue;
        }
        for dy in 0..thick {
            put(buf, buf_width, a.x + rel, top + dy, a.clip, color);
        }
    }
}

/// Vertical offset (0..=2*amp) of the curly underline at column `rel`.
/// One full period per cell, so the wave joins up across neighbouring cells.
pub(super) fn curly_offset(rel: u32, cell_w: u32, amp: u32) -> u32 {
    let phase = (rel % cell_w.max(1)) as f32 / cell_w.max(1) as f32;
    let s = (phase * std::f32::consts::TAU).sin();
    ((1.0 - s) * amp as f32).round() as u32
}

pub(super) fn draw_underline(
    buf: &mut [u32],
    buf_width: u32,
    style: UnderlineStyle,
    a: &UnderlineArea,
    color: u32,
) {
    let t = stroke(a.cell_h);
    let bottom = a.y + a.cell_h;
    // Same row the plain underline has always used.
    let base = a.y + a.cell_h.saturating_sub(2);
    match style {
        UnderlineStyle::None => {}
        UnderlineStyle::Single => band(buf, buf_width, a, base, 1, color, |_| true),
        UnderlineStyle::Double => {
            let lower = bottom.saturating_sub(t);
            let upper = lower.saturating_sub(2 * t);
            band(buf, buf_width, a, upper, t, color, |_| true);
            band(buf, buf_width, a, lower, t, color, |_| true);
        }
        UnderlineStyle::Curly => {
            let amp = (a.cell_h / 10).max(1);
            let top = bottom.saturating_sub(2 * amp + t);
            for rel in 0..a.w {
                let y = top + curly_offset(rel, a.cell_w, amp);
                for dy in 0..t {
                    put(buf, buf_width, a.x + rel, y + dy, a.clip, color);
                }
            }
        }
        UnderlineStyle::Dotted => {
            let dot = t;
            // Absolute x keeps the dot rhythm continuous from cell to cell.
            let x0 = a.x;
            band(buf, buf_width, a, base, t, color, |rel| {
                ((x0 + rel) / dot).is_multiple_of(2)
            });
        }
        UnderlineStyle::Dashed => {
            let period = a.cell_w.max(1);
            let dash = (period * 3 / 5).max(1);
            band(buf, buf_width, a, base, t, color, |rel| rel % period < dash);
        }
    }
}

#[cfg(test)]
#[path = "underline_test.rs"]
mod tests;
