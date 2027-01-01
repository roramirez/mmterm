use super::*;
use std::path::Path;

#[test]
fn open_missing_file_returns_none() {
    assert!(SbixEmojiRenderer::open(Path::new("/nonexistent/emoji.ttc"), 0).is_none());
}

#[test]
fn open_font_without_sbix_table_returns_none() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/JetBrainsMono-Regular.ttf");
    assert!(SbixEmojiRenderer::open(&path, 0).is_none());
}

#[test]
fn open_non_font_file_returns_none() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(SbixEmojiRenderer::open(&path, 0).is_none());
}

#[cfg(target_os = "macos")]
mod apple_color_emoji {
    use super::*;

    fn renderer() -> SbixEmojiRenderer {
        SbixEmojiRenderer::open(Path::new("/System/Library/Fonts/Apple Color Emoji.ttc"), 0)
            .expect("Apple Color Emoji ships with macOS")
    }

    #[test]
    fn rasterizes_emoji_as_rgba_scaled_to_px() {
        let info = renderer().rasterize('😀', 24, 6.0).expect("emoji glyph");
        assert!(info.color);
        assert_eq!(info.height, 24);
        assert_eq!(info.width, 24);
        assert_eq!(info.bitmap.len(), (info.width * info.height * 4) as usize);
        assert!(info.bitmap.chunks(4).any(|p| p[3] == 255));
        assert!(info.bitmap.chunks(4).any(|p| p[3] == 0));
    }

    #[test]
    fn glyph_is_centred_on_requested_height() {
        let info = renderer().rasterize('😀', 24, 6.0).expect("emoji glyph");
        assert_eq!(info.ymin, -6); // 6 - 24/2
        let info = renderer().rasterize('😀', 40, 0.0).expect("emoji glyph");
        assert_eq!(info.ymin, -20);
    }

    #[test]
    fn scales_to_sizes_between_and_beyond_strikes() {
        for px in [9, 13, 24, 33, 64, 200] {
            let info = renderer().rasterize('🚀', px, 0.0).expect("emoji glyph");
            assert_eq!(info.height, px, "px {px}");
            assert_eq!(info.bitmap.len(), (info.width * info.height * 4) as usize);
        }
    }

    #[test]
    fn zero_px_returns_none() {
        assert!(renderer().rasterize('😀', 0, 0.0).is_none());
    }

    #[test]
    fn char_without_emoji_glyph_returns_none() {
        assert!(renderer().rasterize('\u{E000}', 24, 0.0).is_none());
        assert!(renderer().rasterize('Z', 24, 0.0).is_none());
    }
}
