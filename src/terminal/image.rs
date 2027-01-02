//! Images shown on the grid: storage shared by every image protocol
//! (sixel, OSC 1337 File), so placing, scrolling and erasing live in one place.

use std::sync::atomic::{AtomicU64, Ordering};

use super::grid::Grid;

/// Images kept per grid; placing one more drops the oldest.
pub const MAX_IMAGES: usize = 64;

/// RGBA bytes kept per grid across all its images; beyond it the oldest go.
pub const MAX_IMAGE_BYTES: usize = 256 * 1024 * 1024;

/// Cell size assumed until the window reports the real one.
const FALLBACK_CELL_PX: (u32, u32) = (8, 16);

/// Decoded image anchored to a grid cell position.
#[derive(Clone, Debug)]
pub struct GridImage {
    /// Grid column of the image's left edge.
    pub col: usize,
    /// Live-grid row of the image's top edge. Negative once the top of the
    /// image has scrolled above the first row.
    pub row: isize,
    pub width: u32,
    pub height: u32,
    /// RGBA pixel data, row-major, 4 bytes per pixel.
    pub pixels: Vec<u8>,
}

/// Size of one cell in framebuffer pixels, as last reported by the window.
///
/// The main thread stores it through a grid *read* guard (font size, scale or
/// pane changes); the parser thread reads it to size images and to know how
/// many rows they cover. Atomic so neither side needs the write lock for it.
#[derive(Debug, Default)]
pub struct CellPx(AtomicU64);

impl CellPx {
    pub fn set(&self, width: u32, height: u32) {
        self.0
            .store(((width as u64) << 32) | height as u64, Ordering::Relaxed);
    }

    /// `(width, height)`; a fallback while nothing valid was stored.
    pub fn get(&self) -> (u32, u32) {
        let v = self.0.load(Ordering::Relaxed);
        let (w, h) = ((v >> 32) as u32, v as u32);
        if w == 0 || h == 0 {
            FALLBACK_CELL_PX
        } else {
            (w, h)
        }
    }
}

/// Rows covered by an image `height` pixels tall (at least one).
pub fn rows_covered(height: u32, cell_height: u32) -> usize {
    height.div_ceil(cell_height.max(1)).max(1) as usize
}

/// Columns covered by an image `width` pixels wide (at least one).
pub fn cols_covered(width: u32, cell_width: u32) -> usize {
    width.div_ceil(cell_width.max(1)).max(1) as usize
}

/// How many of the oldest images (first in `sizes`, bytes each) must go so
/// that at most `max_count` remain and they hold at most `max_bytes`. The
/// newest is never counted out.
pub fn images_to_drop(
    sizes: impl DoubleEndedIterator<Item = usize>,
    max_count: usize,
    max_bytes: usize,
) -> usize {
    let mut kept = 0usize;
    let mut bytes = 0usize;
    let mut total = 0usize;
    let mut full = false;
    for size in sizes.rev() {
        total += 1;
        if full {
            continue;
        }
        bytes = bytes.saturating_add(size);
        if kept > 0 && (kept >= max_count || bytes > max_bytes) {
            full = true;
        } else {
            kept += 1;
        }
    }
    total - kept
}

impl Grid {
    /// Store `img` as is, dropping the oldest images beyond [`MAX_IMAGES`]
    /// or [`MAX_IMAGE_BYTES`]. The new image itself is always kept.
    pub fn place_image(&mut self, img: GridImage) {
        self.images.push(img);
        let drop = images_to_drop(
            self.images.iter().map(|i| i.pixels.len()),
            MAX_IMAGES,
            MAX_IMAGE_BYTES,
        );
        self.images.drain(..drop);
    }

    /// Place `img` at the cursor and move the cursor past it, as if the image
    /// were one very large character: the rows it covers are opened with line
    /// feeds (scrolling when it reaches the bottom, which carries the image up
    /// with the text) and the cursor ends on the image's last row, in the
    /// column right of it.
    pub fn place_image_at_cursor(&mut self, mut img: GridImage) {
        let (cell_w, cell_h) = self.cell_px.get();
        let rows = rows_covered(img.height, cell_h);
        let cols = cols_covered(img.width, cell_w);
        img.col = self.cursor_col;
        img.row = self.cursor_row as isize;
        self.place_image(img);
        for _ in 1..rows {
            self.advance_row();
        }
        self.cursor_col = (self.cursor_col + cols).min(self.max_col());
    }

    /// Move every image by `delta` rows (negative = up) after the whole screen
    /// scrolled, and drop the ones left with no row on screen.
    pub(super) fn scroll_images(&mut self, delta: isize) {
        let (_, cell_h) = self.cell_px.get();
        let rows = self.rows as isize;
        self.images.retain_mut(|img| {
            img.row = img.row.saturating_add(delta);
            let bottom = img
                .row
                .saturating_add(rows_covered(img.height, cell_h) as isize);
            img.row < rows && bottom > 0
        });
    }
}

#[cfg(test)]
#[path = "image_test.rs"]
mod tests;
