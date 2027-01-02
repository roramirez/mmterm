use font_kit::family_name::FamilyName;
use font_kit::handle::Handle;
use font_kit::properties::{Properties, Style, Weight};
use font_kit::source::SystemSource;
use fontdue::{Font, FontSettings, Metrics};
use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::Arc;

use freetype::freetype as ft;

use super::ligature::{self, CellGlyph};
use super::sbix::SbixEmojiRenderer;

#[derive(Hash, PartialEq, Eq, Clone)]
pub struct GlyphKey {
    pub c: char,
    pub px: u32,
    pub bold: bool,
    pub italic: bool,
}

/// Everything needed to place a glyph correctly in its cell.
pub struct GlyphInfo {
    /// Grayscale alpha (1 byte/pixel) when color=false; RGBA (4 bytes/pixel) when color=true.
    pub bitmap: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Pixels from baseline down to bottom of bitmap (negative = below baseline).
    pub ymin: i32,
    pub _advance: u32,
    /// True when bitmap is RGBA color (e.g. color emoji from FreeType); false for outline glyphs.
    pub color: bool,
}

/// A glyph rasterized by its index in the font, as ligature substitutions
/// produce. Unlike a plain cell glyph it may be wider than a cell and start
/// left of it, so it carries its horizontal offset.
pub struct LigatureGlyph {
    pub info: GlyphInfo,
    /// Pixels from the cell's left edge to the bitmap's left edge.
    pub xmin: i32,
}

/// Where a primary face's bytes come from. The rasterizer does not keep them,
/// so shaping reads them again, and only once ligatures are asked for.
pub(super) enum FaceSource {
    Bundled(&'static [u8]),
    File(PathBuf),
    Memory(Arc<Vec<u8>>),
}

impl FaceSource {
    fn bytes(&self) -> Option<Cow<'static, [u8]>> {
        match self {
            Self::Bundled(data) => Some(Cow::Borrowed(data)),
            Self::File(path) => std::fs::read(path).ok().map(Cow::Owned),
            Self::Memory(data) => Some(Cow::Owned(data.to_vec())),
        }
    }
}

/// Shaping state of one primary face (regular, bold, italic or bold italic).
struct LigatureFace {
    source: FaceSource,
    /// The face's bytes; `None` until first needed, `Some(None)` when unreadable.
    data: Option<Option<Cow<'static, [u8]>>>,
    /// Shaped runs by their text; `None` for a run the font leaves alone.
    runs: HashMap<String, Option<Arc<[CellGlyph]>>>,
}

/// Shaped runs remembered per face before the memory is started over.
const MAX_SHAPED_RUNS: usize = 4096;

impl LigatureFace {
    fn new(source: FaceSource) -> Self {
        Self {
            source,
            data: None,
            runs: HashMap::new(),
        }
    }

    fn shape(&mut self, text: &str) -> Option<Arc<[CellGlyph]>> {
        if let Some(known) = self.runs.get(text) {
            return known.clone();
        }
        let source = &self.source;
        let data = self.data.get_or_insert_with(|| source.bytes());
        let shaped = data.as_deref().and_then(|bytes| {
            let face = ttf_parser::Face::parse(bytes, 0).ok()?;
            let chars: Vec<char> = text.chars().collect();
            ligature::shape(&face, &chars).map(Arc::from)
        });
        if self.runs.len() >= MAX_SHAPED_RUNS {
            self.runs.clear();
        }
        self.runs.insert(text.to_string(), shaped.clone());
        shaped
    }
}

/// Safe wrapper around a FreeType library + face pair for color emoji rendering.
struct ColorEmojiRenderer {
    library: ft::FT_Library,
    face: ft::FT_Face,
}

// GlyphCache lives on the render thread only; raw pointers are safe to send there.
unsafe impl Send for ColorEmojiRenderer {}

impl ColorEmojiRenderer {
    fn new(path: &std::path::Path) -> Option<Self> {
        unsafe {
            let mut library: ft::FT_Library = std::ptr::null_mut();
            if ft::FT_Init_FreeType(&mut library) != 0 {
                return None;
            }
            let path_cstr = CString::new(path.to_str()?).ok()?;
            let mut face: ft::FT_Face = std::ptr::null_mut();
            if ft::FT_New_Face(library, path_cstr.as_ptr(), 0, &mut face) != 0 {
                ft::FT_Done_FreeType(library);
                return None;
            }
            Some(Self { library, face })
        }
    }

    fn rasterize(&self, c: char, cell_px: u32) -> Option<GlyphInfo> {
        unsafe {
            // CBDT/CBLC fonts have fixed strikes; FT_Set_Pixel_Sizes returns empty bitmaps.
            // Select the only available strike (109ppem → 136×128 raw bitmap), then scale.
            if ft::FT_Select_Size(self.face, 0) != 0 {
                return None;
            }

            let flags = (ft::FT_LOAD_RENDER | ft::FT_LOAD_COLOR) as ft::FT_Int32;
            if ft::FT_Load_Char(self.face, c as ft::FT_ULong, flags) != 0 {
                return None;
            }

            let glyph = &*(*self.face).glyph;
            let bm = &glyph.bitmap;

            if bm.pixel_mode as u32 != ft::FT_Pixel_Mode_::FT_PIXEL_MODE_BGRA as u32 {
                return None;
            }

            let src_w = bm.width;
            let src_h = bm.rows;
            if src_w == 0 || src_h == 0 {
                return None;
            }

            let pitch = bm.pitch.unsigned_abs() as usize;
            let raw = std::slice::from_raw_parts(bm.buffer, src_h as usize * pitch);

            // Convert FreeType BGRA → RGBA
            let mut src_rgba = Vec::with_capacity((src_w * src_h * 4) as usize);
            for row in 0..src_h as usize {
                for col in 0..src_w as usize {
                    let base = row * pitch + col * 4;
                    src_rgba.push(raw[base + 2]); // R
                    src_rgba.push(raw[base + 1]); // G
                    src_rgba.push(raw[base]); // B
                    src_rgba.push(raw[base + 3]); // A
                }
            }

            // Scale native strike down to cell_px height.
            let scale = cell_px as f32 / src_h as f32;
            let dst_h = cell_px;
            let dst_w = ((src_w as f32 * scale).round() as u32).max(1);
            let scaled = scale_rgba_bilinear(&src_rgba, src_w, src_h, dst_w, dst_h);

            let bitmap_top = (glyph.bitmap_top as f32 * scale).round() as i32;
            let ymin = bitmap_top - dst_h as i32;

            Some(GlyphInfo {
                bitmap: scaled,
                width: dst_w,
                height: dst_h,
                ymin,
                _advance: dst_w,
                color: true,
            })
        }
    }
}

impl Drop for ColorEmojiRenderer {
    fn drop(&mut self) {
        unsafe {
            ft::FT_Done_Face(self.face);
            ft::FT_Done_FreeType(self.library);
        }
    }
}

pub struct GlyphCache {
    font: Font,
    bold_font: Font,
    italic_font: Font,
    bold_italic_font: Font,
    /// Outline fonts tried in order when the primary font lacks a glyph.
    fallbacks: Vec<Font>,
    /// FreeType renderer for Noto Color Emoji (CBDT/CBLC color bitmaps).
    ft_emoji: Option<ColorEmojiRenderer>,
    /// PNG-strike renderer for Apple Color Emoji (sbix), used when FreeType has none.
    sbix_emoji: Option<SbixEmojiRenderer>,
    cache: HashMap<GlyphKey, GlyphInfo>,
    /// Shaping state per primary face, indexed by `face_index`.
    ligature_faces: [LigatureFace; 4],
    /// Glyphs rasterized by index: `(face_index, glyph, px)`.
    ligature_glyphs: HashMap<(usize, u16, u32), LigatureGlyph>,
}

/// Position of a primary face in the per-face ligature tables.
fn face_index(bold: bool, italic: bool) -> usize {
    usize::from(bold) | usize::from(italic) << 1
}

/// macOS text rendering thickens glyph stems slightly ("font smoothing").
/// fontdue produces plain coverage, which reads as a lighter weight next to
/// native apps, so outline coverage is raised to `1 / STEM_DARKENING_GAMMA`
/// there. The value was fitted against CoreText output for the same text.
const STEM_DARKENING_GAMMA: f32 = 1.55;

/// Boost partial coverage by `alpha^(1/gamma)`; 0 and 255 are unchanged.
pub(super) fn darken_coverage(bitmap: &mut [u8], gamma: f32) {
    if (gamma - 1.0).abs() < f32::EPSILON {
        return;
    }
    let mut lut = [0u8; 256];
    for (i, v) in lut.iter_mut().enumerate() {
        *v = ((i as f32 / 255.0).powf(1.0 / gamma) * 255.0).round() as u8;
    }
    for a in bitmap.iter_mut() {
        *a = lut[*a as usize];
    }
}

fn make_glyph_outline(m: Metrics, mut bitmap: Vec<u8>) -> GlyphInfo {
    if cfg!(target_os = "macos") {
        darken_coverage(&mut bitmap, STEM_DARKENING_GAMMA);
    }
    GlyphInfo {
        width: m.width as u32,
        height: m.height as u32,
        ymin: m.ymin,
        _advance: m.advance_width.ceil() as u32,
        bitmap,
        color: false,
    }
}

impl GlyphCache {
    pub fn new(family: &str) -> Self {
        let load = |bold: bool, italic: bool| {
            load_system_font(family, bold, italic).unwrap_or_else(|| load_fallback(bold, italic))
        };
        let (font, regular_source) = load(false, false);
        let (bold_font, bold_source) = load(true, false);
        let (italic_font, italic_source) = load(false, true);
        let (bold_italic_font, bold_italic_source) = load(true, true);
        // Order must match `face_index`.
        let ligature_faces = [
            regular_source,
            bold_source,
            italic_source,
            bold_italic_source,
        ]
        .map(LigatureFace::new);
        let fallbacks = load_fallback_fonts();
        let ft_emoji = load_color_emoji_renderer();
        let sbix_emoji = if ft_emoji.is_none() {
            load_sbix_emoji_renderer()
        } else {
            None
        };
        Self {
            font,
            bold_font,
            italic_font,
            bold_italic_font,
            fallbacks,
            ft_emoji,
            sbix_emoji,
            cache: HashMap::new(),
            ligature_faces,
            ligature_glyphs: HashMap::new(),
        }
    }

    /// What the primary font's ligature features turn `text` into, one entry
    /// per character, or `None` when it is drawn as plain characters. Results
    /// are remembered per face; the font file is read on the first call only.
    pub fn ligature(&mut self, text: &str, bold: bool, italic: bool) -> Option<Arc<[CellGlyph]>> {
        self.ligature_faces[face_index(bold, italic)].shape(text)
    }

    /// The primary font's glyph `glyph`, rasterized by index.
    pub fn get_indexed(&mut self, glyph: u16, px: f32, bold: bool, italic: bool) -> &LigatureGlyph {
        let key = (face_index(bold, italic), glyph, px as u32);
        if !self.ligature_glyphs.contains_key(&key) {
            let (m, bitmap) = self
                .select_primary_font(bold, italic)
                .rasterize_indexed(glyph, px);
            let xmin = m.xmin;
            let info = make_glyph_outline(m, bitmap);
            self.ligature_glyphs
                .insert(key, LigatureGlyph { info, xmin });
        }
        &self.ligature_glyphs[&key]
    }

    pub fn get(&mut self, c: char, px: f32, bold: bool, italic: bool) -> &GlyphInfo {
        let key = GlyphKey {
            c,
            px: px as u32,
            bold,
            italic,
        };
        if !self.cache.contains_key(&key) {
            let info = self.resolve_glyph(c, px, bold, italic);
            self.cache.insert(key.clone(), info);
        }
        self.cache.get(&key).unwrap()
    }

    /// Measure metrics for a character without caching the bitmap.
    pub fn metrics(&self, c: char, px: f32, bold: bool) -> Metrics {
        let font = if bold { &self.bold_font } else { &self.font };
        font.rasterize(c, px).0
    }

    // Keep old API for status bar rendering compatibility (always returns grayscale alpha).
    pub fn rasterize(&mut self, c: char, px: f32, bold: bool) -> (&[u8], u32, u32) {
        let info = self.get(c, px, bold, false);
        (info.bitmap.as_slice(), info.width, info.height)
    }

    fn select_primary_font(&self, bold: bool, italic: bool) -> &Font {
        match (bold, italic) {
            (true, true) => &self.bold_italic_font,
            (true, false) => &self.bold_font,
            (false, true) => &self.italic_font,
            (false, false) => &self.font,
        }
    }

    fn try_resolve_from_fallbacks(&self, c: char, px: f32) -> Option<GlyphInfo> {
        for fb in &self.fallbacks {
            if fb.has_glyph(c) {
                let (m, bitmap) = fb.rasterize(c, px);
                if !bitmap.is_empty() {
                    return Some(make_glyph_outline(m, bitmap));
                }
            }
        }
        None
    }

    /// The font's own line extent as `(ascent, descent)` in pixels, both
    /// positive, with the line gap split between them. Only reported on macOS,
    /// where rows follow the font's natural line height like native terminals;
    /// elsewhere `None` keeps the tighter legacy cell.
    pub fn natural_line_extent(&self, px: f32) -> Option<(f32, f32)> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let lm = self.font.horizontal_line_metrics(px)?;
        let half_gap = lm.line_gap.max(0.0) / 2.0;
        Some((lm.ascent + half_gap, -lm.descent + half_gap))
    }

    /// Height above the baseline of the cell's vertical centre, matching how
    /// `FontMetrics::compute` sizes a cell.
    fn cell_center(&self, px: f32) -> f32 {
        if let Some((ascent, descent)) = self.natural_line_extent(px) {
            return (ascent - descent) / 2.0;
        }
        let ascent = self.font.metrics('M', px).height as f32;
        let descent = self.font.metrics('g', px).ymin.min(0) as f32;
        (ascent + descent) / 2.0
    }

    fn resolve_glyph(&mut self, c: char, px: f32, bold: bool, italic: bool) -> GlyphInfo {
        use unicode_width::UnicodeWidthChar;
        let is_wide = UnicodeWidthChar::width(c).unwrap_or(1) >= 2;

        // Wide chars (emoji, CJK) skip the primary font entirely.
        if !is_wide {
            let primary = self.select_primary_font(bold, italic);
            if primary.has_glyph(c) {
                let (m, bitmap) = primary.rasterize(c, px);
                return make_glyph_outline(m, bitmap);
            }
        }

        if let Some(renderer) = &self.ft_emoji
            && let Some(info) = renderer.rasterize(c, px as u32)
        {
            return info;
        }

        // Narrow symbols (❤, ⚠, ✔ …) prefer a monochrome text glyph and only
        // use the emoji font when no fallback has one; wide chars prefer emoji.
        if !is_wide && let Some(info) = self.try_resolve_from_fallbacks(c, px) {
            return info;
        }

        if let Some(renderer) = &self.sbix_emoji
            && let Some(info) = renderer.rasterize(c, px as u32, self.cell_center(px))
        {
            return info;
        }

        if let Some(info) = self.try_resolve_from_fallbacks(c, px) {
            return info;
        }

        // Tofu box □ so the cell is visibly non-empty.
        let primary = self.select_primary_font(bold, false);
        let (m, bm) = primary.rasterize('\u{25A1}', px);
        make_glyph_outline(m, bm)
    }
}

fn load_color_emoji_renderer() -> Option<ColorEmojiRenderer> {
    let source = SystemSource::new();
    let names = &[FamilyName::Title("Noto Color Emoji".to_string())];
    let handle = source.select_best_match(names, &Properties::new()).ok()?;
    let path = match handle {
        Handle::Path { path, .. } => path,
        _ => return None,
    };
    let renderer = ColorEmojiRenderer::new(&path)?;
    log::info!("Loaded color emoji renderer: {}", path.display());
    Some(renderer)
}

/// Apple Color Emoji lives at a fixed system path on macOS. It is opened
/// directly rather than through font-kit, whose macOS source returns the whole
/// ~190 MB file as an in-memory copy.
const APPLE_COLOR_EMOJI_PATH: &str = "/System/Library/Fonts/Apple Color Emoji.ttc";

fn load_sbix_emoji_renderer() -> Option<SbixEmojiRenderer> {
    let path = std::path::Path::new(APPLE_COLOR_EMOJI_PATH);
    let renderer = SbixEmojiRenderer::open(path, 0)?;
    log::info!("Loaded sbix color emoji renderer: {}", path.display());
    Some(renderer)
}

fn load_system_font(family: &str, bold: bool, italic: bool) -> Option<(Font, FaceSource)> {
    let source = SystemSource::new();
    let mut props = Properties::new();
    props.weight = if bold { Weight::BOLD } else { Weight::NORMAL };
    props.style = if italic { Style::Italic } else { Style::Normal };

    // Look up the requested family only. Appending the generic monospace
    // family here made a missing font resolve to whatever the system calls
    // "monospace" (Courier New on macOS) instead of the bundled fallback.
    // The generic family stays reachable by asking for it by name.
    let name = if family.eq_ignore_ascii_case("monospace") {
        FamilyName::Monospace
    } else {
        FamilyName::Title(family.to_string())
    };
    let Ok(handle) = source.select_best_match(&[name], &props) else {
        if !bold && !italic {
            log::warn!("Font family {family:?} not found; using the bundled JetBrains Mono");
        }
        return None;
    };

    // font_kit returns the closest match even when the exact style is unavailable.
    // Verify the selected file is actually italic by inspecting its path; if not,
    // return None so the caller falls back to the bundled italic font.
    if italic && let Handle::Path { ref path, .. } = handle {
        let name = path.to_string_lossy().to_lowercase();
        if !name.contains("italic") && !name.contains("oblique") {
            return None;
        }
    }

    let source = match &handle {
        Handle::Path { path, .. } => FaceSource::File(path.clone()),
        Handle::Memory { bytes, .. } => FaceSource::Memory(bytes.clone()),
    };
    let bytes = font_bytes(handle)?;
    let font = Font::from_bytes(bytes.as_slice(), FontSettings::default()).ok()?;
    log::info!(
        "Loaded {}{} font: {}",
        if bold { "bold" } else { "regular" },
        if italic { " italic" } else { "" },
        family
    );
    Some((font, source))
}

fn font_bytes(handle: Handle) -> Option<Vec<u8>> {
    match handle {
        Handle::Path { path, .. } => std::fs::read(&path).ok(),
        Handle::Memory { bytes, .. } => Some(bytes.to_vec()),
    }
}

/// Load a font honouring its index inside a collection file (`.ttc`).
fn font_from_handle(handle: Handle) -> Option<Font> {
    let collection_index = match &handle {
        Handle::Path { font_index, .. } | Handle::Memory { font_index, .. } => *font_index,
    };
    let bytes = font_bytes(handle)?;
    let settings = FontSettings {
        collection_index,
        ..FontSettings::default()
    };
    Font::from_bytes(bytes.as_slice(), settings).ok()
}

fn load_fallback(bold: bool, italic: bool) -> (Font, FaceSource) {
    let data: &[u8] = match (bold, italic) {
        (true, true) => include_bytes!("../../assets/JetBrainsMono-BoldItalic.ttf"),
        (true, false) => include_bytes!("../../assets/JetBrainsMono-Bold.ttf"),
        (false, true) => include_bytes!("../../assets/JetBrainsMono-Italic.ttf"),
        (false, false) => include_bytes!("../../assets/JetBrainsMono-Regular.ttf"),
    };
    let font =
        Font::from_bytes(data, FontSettings::default()).expect("embedded fallback font failed");
    (font, FaceSource::Bundled(data))
}

/// Bilinear downscale for RGBA bitmaps. Works in straight-alpha space.
pub(super) fn scale_rgba_bilinear(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let mut dst = vec![0u8; (dst_w * dst_h * 4) as usize];
    let x_ratio = src_w as f32 / dst_w as f32;
    let y_ratio = src_h as f32 / dst_h as f32;

    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let sx = (dx as f32 + 0.5) * x_ratio - 0.5;
            let sy = (dy as f32 + 0.5) * y_ratio - 0.5;
            let x0 = (sx.floor() as i32).clamp(0, src_w as i32 - 1) as u32;
            let y0 = (sy.floor() as i32).clamp(0, src_h as i32 - 1) as u32;
            let x1 = (x0 + 1).min(src_w - 1);
            let y1 = (y0 + 1).min(src_h - 1);
            let fx = (sx - sx.floor()).clamp(0.0, 1.0);
            let fy = (sy - sy.floor()).clamp(0.0, 1.0);

            let get = |x: u32, y: u32, ch: usize| -> f32 {
                src[((y * src_w + x) * 4) as usize + ch] as f32
            };
            let dst_idx = ((dy * dst_w + dx) * 4) as usize;
            for ch in 0..4usize {
                let v = (1.0 - fy) * ((1.0 - fx) * get(x0, y0, ch) + fx * get(x1, y0, ch))
                    + fy * ((1.0 - fx) * get(x0, y1, ch) + fx * get(x1, y1, ch));
                dst[dst_idx + ch] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    dst
}

/// Outline system fonts tried in order when the primary font lacks a glyph.
fn load_fallback_fonts() -> Vec<Font> {
    let source = SystemSource::new();
    let props = Properties::new();
    let families = [
        "Noto Sans Symbols2", // fc-list: "Noto Sans Symbols2" (no space before 2)
        "Noto Sans Symbols",
        "DejaVu Sans",
        "Noto Sans",
        // macOS system fonts; absent on Linux, where the lookup simply misses.
        "Menlo",
        "Apple Symbols",
        "STIX Two Math",
    ];
    let mut fonts = Vec::new();
    for family in &families {
        let names = &[FamilyName::Title(family.to_string())];
        if let Ok(handle) = source.select_best_match(names, &props)
            && let Some(font) = font_from_handle(handle)
        {
            log::info!("Loaded glyph fallback font: {}", family);
            fonts.push(font);
        }
    }
    fonts
}

#[cfg(test)]
#[path = "glyph_test.rs"]
mod tests;
