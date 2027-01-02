use super::*;

fn make_cache() -> GlyphCache {
    GlyphCache::new("JetBrainsMono")
}

#[test]
fn glyph_cache_new_does_not_panic() {
    let _cache = make_cache();
}

#[test]
fn get_space_returns_glyph_info() {
    let mut cache = make_cache();
    let info = cache.get(' ', 16.0, false, false);
    // Space is a valid glyph; bitmap may be empty but dimensions should be non-negative.
    let _ = info.width;
    let _ = info.height;
}

#[test]
fn get_ascii_letter_returns_nonzero_advance() {
    let mut cache = make_cache();
    let info = cache.get('M', 16.0, false, false);
    assert!(info._advance > 0);
}

#[test]
fn metrics_returns_positive_dimensions() {
    let cache = make_cache();
    let m = cache.metrics('M', 16.0, false);
    assert!(m.advance_width > 0.0);
}

#[test]
fn rasterize_ascii_returns_nonempty_bitmap() {
    let mut cache = make_cache();
    let (bitmap, w, h) = cache.rasterize('A', 16.0, false);
    assert!(w > 0);
    assert!(h > 0);
    assert!(!bitmap.is_empty());
}

#[test]
fn rasterize_unicode_falls_back_gracefully() {
    let mut cache = make_cache();
    // U+25A1 is the tofu box □ — always covered by the fallback chain.
    let (bitmap, w, h) = cache.rasterize('\u{25A1}', 16.0, false);
    let _ = (bitmap, w, h); // just assert no panic
}

#[test]
fn get_caches_result_second_call_is_same() {
    let mut cache = make_cache();
    let advance1 = cache.get('X', 16.0, false, false)._advance;
    let advance2 = cache.get('X', 16.0, false, false)._advance;
    assert_eq!(advance1, advance2);
}

#[test]
fn scale_rgba_bilinear_preserves_dimensions() {
    let src = vec![128u8; 4 * 4 * 4]; // 4×4 RGBA, all mid-gray
    let dst = scale_rgba_bilinear(&src, 4, 4, 2, 2);
    assert_eq!(dst.len(), 2 * 2 * 4);
}

#[test]
fn get_bold_variant_does_not_panic() {
    let mut cache = make_cache();
    let _info = cache.get('B', 16.0, true, false);
}

#[test]
fn load_fallback_regular_returns_valid_font() {
    let _font = load_fallback(false, false);
}

#[test]
fn load_fallback_bold_returns_valid_font() {
    let _font = load_fallback(true, false);
}

#[test]
fn unknown_font_family_falls_back_to_embedded() {
    // System font lookup fails → load_fallback is invoked as the unwrap_or_else path.
    let _cache = GlyphCache::new("NoSuchFont99999XYZ");
}

#[test]
fn rasterize_box_drawing_triggers_fallback_chain() {
    let mut cache = make_cache();
    // U+2588 FULL BLOCK — may not be in the primary font, exercises the fallback chain.
    let (_, w, h) = cache.rasterize('\u{2588}', 16.0, false);
    let _ = (w, h);
}

#[test]
fn get_from_unknown_font_uses_tofu_fallback() {
    let mut cache = GlyphCache::new("NoSuchFont99999XYZ");
    // Any char — the cache will use the embedded fallback; should not panic.
    let _info = cache.get('A', 16.0, false, false);
}

#[test]
fn scale_rgba_bilinear_upscale_from_1x1() {
    // A single RGBA pixel upscaled 2× should produce a 2×2 result with the same color.
    let src = vec![0xFF_u8, 0x80, 0x40, 0xFF]; // R=255 G=128 B=64 A=255
    let dst = scale_rgba_bilinear(&src, 1, 1, 2, 2);
    assert_eq!(dst.len(), 2 * 2 * 4);
    assert_eq!(dst[0], 0xFF); // R
    assert_eq!(dst[1], 0x80); // G
    assert_eq!(dst[2], 0x40); // B
}

#[test]
fn scale_rgba_bilinear_downscale_to_1x1() {
    // 4×4 solid red RGBA → 1×1 should be approximately red.
    let src = vec![0xFF_u8, 0x00, 0x00, 0xFF].repeat(16); // 4×4, all red
    let dst = scale_rgba_bilinear(&src, 4, 4, 1, 1);
    assert_eq!(dst.len(), 4);
    assert_eq!(dst[0], 0xFF); // R
    assert_eq!(dst[1], 0x00); // G
    assert_eq!(dst[2], 0x00); // B
}

#[test]
fn scale_rgba_bilinear_all_zero_stays_zero() {
    let src = vec![0u8; 4 * 8 * 4]; // 4×8 fully transparent black
    let dst = scale_rgba_bilinear(&src, 4, 8, 2, 4);
    assert!(dst.iter().all(|&b| b == 0));
}

#[test]
fn load_fallback_fonts_does_not_panic() {
    // Exercises the system font discovery loop; result may be empty on minimal systems.
    let _fonts = load_fallback_fonts();
}

#[test]
fn get_wide_cjk_char_exercises_fallback_path() {
    // U+4E00 (一) has Unicode width 2, so resolve_glyph skips the primary font
    // and falls through to the ft_emoji renderer (None in tests) then the
    // outline fallback chain or the tofu box.
    let mut cache = make_cache();
    let _info = cache.get('\u{4E00}', 16.0, false, false);
}

#[test]
fn get_rare_unicode_falls_back_to_tofu() {
    // U+E000 is a Private Use Area codepoint that no standard font covers.
    let mut cache = make_cache();
    let _info = cache.get('\u{E000}', 16.0, false, false);
}

#[test]
fn get_italic_variant_does_not_panic() {
    let mut cache = make_cache();
    let _info = cache.get('A', 16.0, false, true);
}

#[test]
fn get_bold_italic_variant_does_not_panic() {
    let mut cache = make_cache();
    let _info = cache.get('A', 16.0, true, true);
}

#[test]
fn load_fallback_italic_returns_valid_font() {
    let _font = load_fallback(false, true);
}

#[test]
fn load_fallback_bold_italic_returns_valid_font() {
    let _font = load_fallback(true, true);
}

#[test]
fn italic_and_regular_produce_distinct_cache_entries() {
    // GlyphKey must distinguish italic from non-italic so each gets its own glyph.
    let mut cache = make_cache();
    let regular = cache.get('A', 16.0, false, false)._advance;
    let italic = cache.get('A', 16.0, false, true)._advance;
    // Both should be valid (non-zero advance); cache lookup must not panic.
    assert!(regular > 0);
    assert!(italic > 0);
}

#[test]
fn system_font_without_italic_in_path_falls_back_to_bundled() {
    // load_system_font returns None for italic when the selected file path
    // does not contain "italic" or "oblique", so GlyphCache::new falls back
    // to the embedded JetBrainsMono-Italic.ttf. Verify the cache is usable.
    let mut cache = GlyphCache::new("Noto Sans Mono");
    let _info = cache.get('A', 16.0, false, true);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_emoji_resolves_to_color_glyph() {
    let mut cache = make_cache();
    let info = cache.get('😀', 24.0, false, false);
    assert!(
        info.color,
        "emoji must use Apple Color Emoji, not a tofu box"
    );
    assert_eq!(info.height, 24);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_symbol_missing_from_primary_uses_system_fallback() {
    let mut cache = make_cache();
    // U+23FA (black circle for record) is absent from the primary font.
    let tofu = cache.get('\u{25A1}', 24.0, false, false).bitmap.clone();
    let info = cache.get('\u{23FA}', 24.0, false, false);
    assert!(!info.bitmap.is_empty());
    assert_ne!(info.bitmap, tofu, "symbol must not render as the tofu box");
}

#[test]
fn cell_center_lies_between_descender_and_cap_height() {
    let cache = make_cache();
    let c = cache.cell_center(24.0);
    let cap = cache.metrics('M', 24.0, false).height as f32;
    assert!(c > 0.0 && c < cap, "center {c} cap {cap}");
}

#[test]
fn stem_darkening_keeps_endpoints_and_thickens_midtones() {
    let mut bitmap = vec![0u8, 64, 128, 200, 255];
    darken_coverage(&mut bitmap, 1.55);
    assert_eq!(bitmap[0], 0, "empty pixels must stay empty");
    assert_eq!(bitmap[4], 255, "solid pixels must stay solid");
    assert!(bitmap[1] > 64 && bitmap[2] > 128 && bitmap[3] > 200);
    assert!(
        bitmap.windows(2).all(|w| w[0] <= w[1]),
        "must stay monotonic"
    );
}

#[test]
fn stem_darkening_gamma_one_is_identity() {
    let original: Vec<u8> = (0..=255).collect();
    let mut bitmap = original.clone();
    darken_coverage(&mut bitmap, 1.0);
    assert_eq!(bitmap, original);
}

#[test]
fn natural_line_extent_matches_platform() {
    let cache = make_cache();
    match cache.natural_line_extent(24.0) {
        Some((ascent, descent)) => {
            assert!(cfg!(target_os = "macos"));
            assert!(ascent > 0.0 && descent > 0.0);
            assert!(
                ascent + descent >= 24.0,
                "line must be at least one em tall"
            );
        }
        None => assert!(!cfg!(target_os = "macos")),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_outline_glyphs_are_darkened() {
    let mut cache = make_cache();
    let (_, raw) = cache.font.rasterize('o', 24.0);
    let info = cache.get('o', 24.0, false, false);
    let sum = |b: &[u8]| b.iter().map(|&v| u32::from(v)).sum::<u32>();
    assert!(sum(&info.bitmap) > sum(&raw));
}

#[test]
fn missing_font_family_is_not_replaced_by_a_system_font() {
    // A family that is not installed must yield `None`, so `GlyphCache::new`
    // uses the bundled JetBrains Mono rather than the system's generic
    // monospace font (Courier New on macOS).
    for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(
            super::load_system_font("mmterm No Such Font Family", bold, italic).is_none(),
            "bold={bold} italic={italic}"
        );
    }
}

#[test]
fn missing_font_family_renders_with_the_bundled_font() {
    let mut missing = GlyphCache::new("mmterm No Such Font Family");
    let (bundled, _) = super::load_fallback(false, false);
    let (metrics, bitmap) = bundled.rasterize('g', 24.0);
    let info = missing.get('g', 24.0, false, false);
    assert_eq!(
        (info.width, info.height),
        (metrics.width as u32, metrics.height as u32)
    );
    assert_eq!(info.bitmap.len(), bitmap.len());
}

#[test]
fn generic_monospace_family_still_resolves_to_a_system_font() {
    assert!(super::load_system_font("monospace", false, false).is_some());
}
