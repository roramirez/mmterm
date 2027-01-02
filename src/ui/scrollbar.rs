//! Geometry of a pane's scrollbar, shared by the renderer (where the thumb is
//! drawn) and the mouse handling (what a press on it does), so the two cannot
//! disagree. Everything here is pure; sizes are physical pixels.

/// Width of the drawn thumb, in logical pixels.
pub const THUMB_W: u32 = 2;
/// Smallest height of the thumb, in logical pixels.
pub const MIN_THUMB_H: u32 = 4;
/// Width of the strip along the pane's right edge that takes the mouse, in
/// logical pixels. Wider than the thumb so it can be grabbed.
pub const HIT_W: u32 = 8;

/// The scrollbar of one pane: the pane's rect and how much there is to scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    /// The pane's `[x, y, w, h]`; the bar runs along its right edge.
    pub rect: [u32; 4],
    /// Rows visible in the pane.
    pub rows: usize,
    /// Lines of scrollback above the live screen.
    pub sb_len: usize,
}

/// Pixel rect of the thumb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thumb {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// What a point on the scrollbar strip is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// On the thumb: a press starts a drag.
    Thumb,
    /// On the track above the thumb: a press scrolls one page back.
    Above,
    /// On the track below the thumb: a press scrolls one page forward.
    Below,
}

/// A thumb drag in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub pane_id: usize,
    /// Pointer y when the button went down.
    pub start_py: f64,
    /// The pane's scroll offset when the button went down.
    pub start_offset: usize,
}

/// Whether a press at a point that hit the scrollbar belongs to it. The strip
/// of a pane that has another pane on its right overlaps the grab zone of the
/// separator between them: there the thumb, which is visible, still takes the
/// press, and the track leaves it to the separator.
pub fn takes_press(hit: Hit, on_separator: bool) -> bool {
    hit == Hit::Thumb || !on_separator
}

impl Bar {
    /// Whether the pane has a scrollbar at all. There is none without
    /// scrollback, which is also the case in the alternate screen.
    pub fn exists(&self) -> bool {
        self.sb_len > 0 && self.rect[2] > 0 && self.rect[3] > 0
    }

    fn total(&self) -> usize {
        self.sb_len + self.rows
    }

    /// The thumb for `scroll_offset` lines scrolled back (0 = live view), or
    /// `None` when there is no scrollbar. `thumb_w` and `min_h` are the
    /// scaled [`THUMB_W`] and [`MIN_THUMB_H`].
    pub fn thumb(&self, scroll_offset: usize, thumb_w: u32, min_h: u32) -> Option<Thumb> {
        if !self.exists() {
            return None;
        }
        let [rx, ry, rw, rh] = self.rect;
        let total = self.total() as f32;
        let h = ((self.rows as f32 / total) * rh as f32).max(min_h as f32) as u32;
        let scroll_pos = self.sb_len.saturating_sub(scroll_offset);
        let y = ry + ((scroll_pos as f32 / total) * rh as f32) as u32;
        Some(Thumb {
            x: rx + rw.saturating_sub(thumb_w),
            y,
            w: thumb_w.min(rw),
            h: h.min((ry + rh).saturating_sub(y)),
        })
    }

    /// What the point `(px, py)` is over, or `None` when it is outside the
    /// strip of `hit_w` pixels along the pane's right edge (or there is no
    /// scrollbar). `thumb` is the thumb as drawn, from [`Bar::thumb`].
    pub fn hit(&self, thumb: &Thumb, hit_w: u32, px: f64, py: f64) -> Option<Hit> {
        if !self.exists() {
            return None;
        }
        let [rx, ry, rw, rh] = self.rect;
        let right = (rx + rw) as f64;
        let left = (rx + rw.saturating_sub(hit_w)) as f64;
        if px < left || px >= right || py < ry as f64 || py >= (ry + rh) as f64 {
            return None;
        }
        Some(if py < thumb.y as f64 {
            Hit::Above
        } else if py < (thumb.y + thumb.h) as f64 {
            Hit::Thumb
        } else {
            Hit::Below
        })
    }

    /// The scroll offset after dragging the thumb `dy` pixels (positive =
    /// down, towards the live view) from a press made at `start_offset`. The
    /// thumb follows the pointer: the pane's height stands for the whole
    /// history, scrollback plus screen. Clamped to `0..=sb_len`.
    pub fn drag_offset(&self, start_offset: usize, dy: f64) -> usize {
        let rh = self.rect[3];
        if rh == 0 {
            return start_offset.min(self.sb_len);
        }
        let lines = dy * self.total() as f64 / rh as f64;
        let target = (start_offset as f64 - lines).round();
        if target <= 0.0 {
            0
        } else {
            (target as usize).min(self.sb_len)
        }
    }

    /// The scroll offset after a press on the track: one page (the pane's
    /// rows) towards the pointer. A press on the thumb leaves it unchanged.
    pub fn page_offset(&self, hit: Hit, scroll_offset: usize) -> usize {
        let page = self.rows.max(1);
        match hit {
            Hit::Above => (scroll_offset + page).min(self.sb_len),
            Hit::Below => scroll_offset.saturating_sub(page),
            Hit::Thumb => scroll_offset.min(self.sb_len),
        }
    }
}

#[cfg(test)]
#[path = "scrollbar_test.rs"]
mod tests;
