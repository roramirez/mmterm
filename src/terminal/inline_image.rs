//! Inline images sent with `OSC 1337 ; File=<args>:<base64> ST`.
//!
//! The argument list, the size resolution and the scaling are pure functions;
//! [`osc_inline_image`] ties them to the grid. Decoded images go into the same
//! storage as sixel images (`terminal/image.rs`), so scrolling, erasing and
//! drawing are shared.

use std::io::Cursor;

use base64::Engine as _;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use image::{ImageFormat, ImageReader, RgbaImage, imageops};

use super::grid::Grid;
use super::image::GridImage;

/// Longest base64 payload accepted, in bytes (about 12 MiB of image file).
pub const MAX_PAYLOAD_BYTES: usize = 16 * 1024 * 1024;
/// Most pixels a source image may have (width × height), checked from the
/// file header before any pixel is decoded.
pub const MAX_SOURCE_PIXELS: u64 = 4096 * 4096;
/// Largest displayed size in each axis, in pixels.
pub const MAX_DISPLAY_DIM: u32 = 4096;
/// Memory the decoder may allocate for one image.
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;

/// Standard alphabet, padding optional.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// One `width=` / `height=` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    /// `auto`, missing, zero or unreadable: derived from the image.
    Auto,
    /// `N`: character cells.
    Cells(u32),
    /// `Npx`: framebuffer pixels.
    Pixels(u32),
    /// `N%`: percent of the pane's width or height.
    Percent(u32),
}

/// The arguments of a `File=` request that matter for display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileArgs {
    /// `inline=1`. Anything else asks for a download, which is not done.
    pub inline: bool,
    pub width: Dimension,
    pub height: Dimension,
    /// `preserveAspectRatio`, on unless it is `0`.
    pub preserve_aspect: bool,
}

impl Default for FileArgs {
    fn default() -> Self {
        Self {
            inline: false,
            width: Dimension::Auto,
            height: Dimension::Auto,
            preserve_aspect: true,
        }
    }
}

/// Parse one dimension value. Never fails: what cannot be read is `Auto`.
pub fn parse_dimension(value: &[u8]) -> Dimension {
    let Ok(text) = std::str::from_utf8(value) else {
        return Dimension::Auto;
    };
    let (digits, make): (&str, fn(u32) -> Dimension) = if let Some(d) = text.strip_suffix("px") {
        (d, Dimension::Pixels)
    } else if let Some(d) = text.strip_suffix('%') {
        (d, Dimension::Percent)
    } else {
        (text, Dimension::Cells)
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Dimension::Auto;
    }
    match digits.parse::<u32>() {
        Ok(n) if n > 0 => make(n),
        _ => Dimension::Auto,
    }
}

/// Split the OSC parameters of a `1337 ; File=…` request into its arguments
/// and its base64 payload. `None` when this is not such a request or it has no
/// `:` before the payload.
///
/// The parser splits the OSC string at every `;`, so `params` is
/// `["1337", "File=k=v", "k=v", …, "k=v:<base64>"]`. Unknown keys (`name`,
/// `size`, `type`, …) are ignored.
pub fn parse_request<'a>(params: &[&'a [u8]]) -> Option<(FileArgs, &'a [u8])> {
    let (&number, rest) = params.split_first()?;
    if number != b"1337" {
        return None;
    }
    let (&last, head) = rest.split_last()?;
    let colon = last.iter().position(|&b| b == b':')?;
    let (last_arg, payload) = (&last[..colon], &last[colon + 1..]);

    let mut args = FileArgs::default();
    for (i, &raw) in head.iter().chain(std::iter::once(&last_arg)).enumerate() {
        let arg = if i == 0 {
            raw.strip_prefix(b"File=")?
        } else {
            raw
        };
        let Some(eq) = arg.iter().position(|&b| b == b'=') else {
            continue;
        };
        let (key, value) = (&arg[..eq], &arg[eq + 1..]);
        match key {
            b"inline" => args.inline = value == b"1",
            b"width" => args.width = parse_dimension(value),
            b"height" => args.height = parse_dimension(value),
            b"preserveAspectRatio" => args.preserve_aspect = value != b"0",
            _ => {}
        }
    }
    Some((args, payload))
}

/// What size resolution needs to know about the pane.
#[derive(Clone, Copy, Debug)]
pub struct PaneSize {
    /// Cell size in pixels `(width, height)`.
    pub cell: (u32, u32),
    /// Grid size `(cols, rows)`.
    pub grid: (usize, usize),
}

impl PaneSize {
    fn width_px(self) -> u32 {
        (self.grid.0 as u64 * self.cell.0 as u64).min(u32::MAX as u64) as u32
    }

    fn height_px(self) -> u32 {
        (self.grid.1 as u64 * self.cell.1 as u64).min(u32::MAX as u64) as u32
    }
}

fn dimension_px(dim: Dimension, cell: u32, pane: u32) -> Option<u32> {
    let px = match dim {
        Dimension::Auto => return None,
        Dimension::Cells(n) => n as u64 * cell as u64,
        Dimension::Pixels(n) => n as u64,
        Dimension::Percent(n) => n as u64 * pane as u64 / 100,
    };
    Some(px.clamp(1, u32::MAX as u64) as u32)
}

/// `a * num / den`, rounded, at least 1, saturating.
fn scale_round(a: u32, num: u32, den: u32) -> u32 {
    let den = den.max(1) as u64;
    ((a as u64 * num as u64 + den / 2) / den).clamp(1, u32::MAX as u64) as u32
}

/// Shrink `(w, h)` so that `w <= max_w` and `h <= max_h`. Proportionally,
/// unless `stretch`, where each axis is clamped on its own.
fn shrink_to(size: (u32, u32), max_w: u32, max_h: u32, stretch: bool) -> (u32, u32) {
    let (mut w, mut h) = size;
    if stretch {
        return (w.min(max_w).max(1), h.min(max_h).max(1));
    }
    if w > max_w {
        h = scale_round(h, max_w, w);
        w = max_w;
    }
    if h > max_h {
        w = scale_round(w, max_h, h);
        h = max_h;
    }
    (w.max(1), h.max(1))
}

/// Displayed size in pixels of an image whose own size is `natural`.
///
/// - both `auto`: the image's own size
/// - one given: the other follows the image's proportions
/// - both given: the largest size with the image's proportions that fits the
///   box, or exactly the box when `preserve_aspect` is off
///
/// The result never exceeds the pane's width nor [`MAX_DISPLAY_DIM`]; it is
/// shrunk proportionally (each axis on its own when stretching to a box).
/// `None` for an empty image.
pub fn resolve_size(args: &FileArgs, natural: (u32, u32), pane: PaneSize) -> Option<(u32, u32)> {
    let (nat_w, nat_h) = natural;
    if nat_w == 0 || nat_h == 0 {
        return None;
    }
    let want_w = dimension_px(args.width, pane.cell.0, pane.width_px());
    let want_h = dimension_px(args.height, pane.cell.1, pane.height_px());
    let stretch = want_w.is_some() && want_h.is_some() && !args.preserve_aspect;
    let size = match (want_w, want_h) {
        (None, None) => (nat_w, nat_h),
        (Some(w), None) => (w, scale_round(nat_h, w, nat_w)),
        (None, Some(h)) => (scale_round(nat_w, h, nat_h), h),
        (Some(w), Some(h)) if stretch => (w, h),
        (Some(w), Some(h)) => {
            // Fit inside the box: the tighter axis decides.
            if w as u64 * nat_h as u64 <= h as u64 * nat_w as u64 {
                (w, scale_round(nat_h, w, nat_w))
            } else {
                (scale_round(nat_w, h, nat_h), h)
            }
        }
    };
    let max_w = pane.width_px().clamp(1, MAX_DISPLAY_DIM);
    Some(shrink_to(size, max_w, MAX_DISPLAY_DIM, stretch))
}

/// Decode a base64 PNG or JPEG into RGBA. `None` for anything else, for
/// broken data and for images over [`MAX_SOURCE_PIXELS`].
pub fn decode(payload: &[u8]) -> Option<RgbaImage> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES {
        return None;
    }
    let file = BASE64.decode(payload).ok()?;
    let format = image::guess_format(&file).ok()?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg) {
        return None;
    }
    // Header only: refuse oversized images before decoding any pixel.
    let (w, h) = ImageReader::with_format(Cursor::new(&file), format)
        .into_dimensions()
        .ok()?;
    if w == 0 || h == 0 || w as u64 * h as u64 > MAX_SOURCE_PIXELS {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(&file), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    Some(reader.decode().ok()?.into_rgba8())
}

/// Scale `src` to `width` × `height` (bilinear); returned as is when it
/// already has that size.
pub fn scale(src: RgbaImage, width: u32, height: u32) -> RgbaImage {
    let (width, height) = (width.max(1), height.max(1));
    if src.dimensions() == (width, height) {
        return src;
    }
    imageops::resize(&src, width, height, imageops::FilterType::Triangle)
}

/// Handle `OSC 1337 ; File=…`: decode the image, size it and place it at the
/// cursor. Every failure (not this sequence, `inline` not `1`, payload too
/// large, unknown format, broken data) leaves the grid untouched.
pub fn osc_inline_image(grid: &mut Grid, params: &[&[u8]]) {
    let Some((args, payload)) = parse_request(params) else {
        return;
    };
    if !args.inline {
        return;
    }
    let Some(src) = decode(payload) else {
        log::warn!("OSC 1337 File: image ignored (unsupported, broken or too large)");
        return;
    };
    let pane = PaneSize {
        cell: grid.cell_px.get(),
        grid: (grid.cols, grid.rows),
    };
    let Some((width, height)) = resolve_size(&args, src.dimensions(), pane) else {
        return;
    };
    let scaled = scale(src, width, height);
    grid.place_image_at_cursor(GridImage {
        col: 0,
        row: 0,
        width: scaled.width(),
        height: scaled.height(),
        pixels: scaled.into_raw(),
    });
}

#[cfg(test)]
#[path = "inline_image_test.rs"]
pub(crate) mod tests;
