//! Color emoji from fonts that store PNG strikes in an `sbix` table
//! (Apple Color Emoji). The bundled FreeType is built without PNG support and
//! cannot decode them, so the strike is located with `ttf-parser` and decoded
//! with the `image` crate.

use std::path::Path;

use super::glyph::{GlyphInfo, scale_rgba_bilinear};

pub(super) struct SbixEmojiRenderer {
    /// The font file is ~190 MB; map it instead of reading it into memory.
    data: memmap2::Mmap,
    index: u32,
}

impl SbixEmojiRenderer {
    pub(super) fn open(path: &Path, index: u32) -> Option<Self> {
        let file = std::fs::File::open(path).ok()?;
        // SAFETY: the mapping is read-only and the font is a system file that
        // is not modified while the terminal runs.
        let data = unsafe { memmap2::Mmap::map(&file).ok()? };
        let face = ttf_parser::Face::parse(&data, index).ok()?;
        face.tables().sbix?;
        Some(Self { data, index })
    }

    /// Rasterize `c` scaled so one em is `px` pixels tall. `center` is the
    /// height above the baseline (in pixels) the glyph is centred on.
    pub(super) fn rasterize(&self, c: char, px: u32, center: f32) -> Option<GlyphInfo> {
        if px == 0 {
            return None;
        }
        let face = ttf_parser::Face::parse(&self.data, self.index).ok()?;
        let glyph = face.glyph_index(c)?;
        let strike_px = u16::try_from(px).unwrap_or(u16::MAX);
        let img = face.glyph_raster_image(glyph, strike_px)?;
        if img.format != ttf_parser::RasterImageFormat::PNG || img.pixels_per_em == 0 {
            return None;
        }
        let rgba = image::load_from_memory_with_format(img.data, image::ImageFormat::Png)
            .ok()?
            .to_rgba8();
        let (src_w, src_h) = rgba.dimensions();
        if src_w == 0 || src_h == 0 {
            return None;
        }

        let scale = px as f32 / f32::from(img.pixels_per_em);
        let dst_w = ((src_w as f32 * scale).round() as u32).max(1);
        let dst_h = ((src_h as f32 * scale).round() as u32).max(1);
        let bitmap = if (dst_w, dst_h) == (src_w, src_h) {
            rgba.into_raw()
        } else {
            scale_rgba_bilinear(rgba.as_raw(), src_w, src_h, dst_w, dst_h)
        };

        Some(GlyphInfo {
            bitmap,
            width: dst_w,
            height: dst_h,
            ymin: (center - dst_h as f32 / 2.0).round() as i32,
            _advance: dst_w,
            color: true,
        })
    }
}

#[cfg(test)]
#[path = "sbix_test.rs"]
mod tests;
