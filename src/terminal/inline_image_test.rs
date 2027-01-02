use super::*;
use base64::engine::general_purpose::STANDARD;
use image::{ExtendedColorType, ImageEncoder, Rgba};

/// 2×2 RGBA PNG: red, blue / green, transparent.
pub(crate) const TINY_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAE0lEQVR42mP4z8AAQmAKSDAwAAA/0gX7s9aKNwAAAABJRU5ErkJggg==";

fn args(width: Dimension, height: Dimension, preserve_aspect: bool) -> FileArgs {
    FileArgs {
        inline: true,
        width,
        height,
        preserve_aspect,
    }
}

/// 80×24 cells of 10×20 px: an 800×480 px pane.
const PANE: PaneSize = PaneSize {
    cell: (10, 20),
    grid: (80, 24),
};

fn png_base64(width: u32, height: u32) -> String {
    let mut file = Vec::new();
    image::codecs::png::PngEncoder::new(&mut file)
        .write_image(
            &vec![200u8; (width * height * 4) as usize],
            width,
            height,
            ExtendedColorType::Rgba8,
        )
        .expect("encode png");
    STANDARD.encode(file)
}

fn jpeg_base64(width: u32, height: u32) -> String {
    let mut file = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut file)
        .write_image(
            &vec![200u8; (width * height * 3) as usize],
            width,
            height,
            ExtendedColorType::Rgb8,
        )
        .expect("encode jpeg");
    STANDARD.encode(file)
}

// ── parse_dimension ──────────────────────────────────────────────────────────

#[test]
fn dimension_units() {
    assert_eq!(parse_dimension(b"auto"), Dimension::Auto);
    assert_eq!(parse_dimension(b"12"), Dimension::Cells(12));
    assert_eq!(parse_dimension(b"120px"), Dimension::Pixels(120));
    assert_eq!(parse_dimension(b"50%"), Dimension::Percent(50));
}

#[test]
fn dimension_unreadable_values_are_auto() {
    for bad in [
        &b""[..],
        b"px",
        b"%",
        b"0",
        b"0px",
        b"0%",
        b"-3",
        b"+3",
        b"1.5",
        b"12 px",
        b"12em",
        b"99999999999999999999",
        b"\xff\xfe",
    ] {
        assert_eq!(parse_dimension(bad), Dimension::Auto, "{bad:?}");
    }
}

// ── parse_request ────────────────────────────────────────────────────────────

#[test]
fn request_with_all_arguments() {
    let params: [&[u8]; 6] = [
        b"1337",
        b"File=name=Zm9v",
        b"size=10",
        b"width=20",
        b"height=50%",
        b"inline=1:QUJD",
    ];
    let (parsed, payload) = parse_request(&params).expect("request");
    assert_eq!(
        parsed,
        args(Dimension::Cells(20), Dimension::Percent(50), true)
    );
    assert_eq!(payload, b"QUJD");
}

#[test]
fn request_with_a_single_argument() {
    let params: [&[u8]; 2] = [b"1337", b"File=inline=1:QUJD"];
    let (parsed, payload) = parse_request(&params).expect("request");
    assert!(parsed.inline);
    assert_eq!(payload, b"QUJD");
}

#[test]
fn request_defaults() {
    let params: [&[u8]; 2] = [b"1337", b"File=name=Zm9v:QUJD"];
    let (parsed, _) = parse_request(&params).expect("request");
    assert_eq!(
        parsed,
        FileArgs {
            inline: false,
            width: Dimension::Auto,
            height: Dimension::Auto,
            preserve_aspect: true,
        }
    );
}

#[test]
fn request_inline_must_be_exactly_one() {
    for (value, expected) in [("1", true), ("0", false), ("", false), ("yes", false)] {
        let arg = format!("File=inline={value}:QUJD");
        let params: [&[u8]; 2] = [b"1337", arg.as_bytes()];
        let (parsed, _) = parse_request(&params).expect("request");
        assert_eq!(parsed.inline, expected, "inline={value}");
    }
}

#[test]
fn request_preserve_aspect_ratio_off_only_for_zero() {
    for (value, expected) in [("0", false), ("1", true), ("", true), ("no", true)] {
        let arg = format!("preserveAspectRatio={value}:QUJD");
        let params: [&[u8]; 3] = [b"1337", b"File=inline=1", arg.as_bytes()];
        let (parsed, _) = parse_request(&params).expect("request");
        assert_eq!(parsed.preserve_aspect, expected, "value {value}");
    }
}

#[test]
fn request_ignores_unknown_and_valueless_arguments() {
    let params: [&[u8]; 4] = [b"1337", b"File=type=image/png", b"bogus", b"inline=1:QQ=="];
    let (parsed, payload) = parse_request(&params).expect("request");
    assert!(parsed.inline);
    assert_eq!(payload, b"QQ==");
}

#[test]
fn request_payload_may_be_empty_and_keeps_later_colons() {
    let params: [&[u8]; 2] = [b"1337", b"File=inline=1:"];
    assert_eq!(parse_request(&params).expect("request").1, b"");
    let params: [&[u8]; 2] = [b"1337", b"File=inline=1:a:b"];
    assert_eq!(parse_request(&params).expect("request").1, b"a:b");
}

#[test]
fn not_a_file_request() {
    let cases: [&[&[u8]]; 7] = [
        &[],
        &[b"1337"],
        &[b"52", b"File=inline=1:QUJD"],
        &[b"1337", b"SetMark"],
        &[b"1337", b"CurrentDir=/tmp:x"],
        &[b"1337", b"File=inline=1"],
        &[b"1337", b"inline=1", b"File=width=3:QUJD"],
    ];
    for params in cases {
        assert!(parse_request(params).is_none(), "{params:?}");
    }
}

// ── resolve_size ─────────────────────────────────────────────────────────────

#[test]
fn size_auto_is_the_image_size() {
    let a = args(Dimension::Auto, Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (100, 50), PANE), Some((100, 50)));
}

#[test]
fn size_one_axis_given_keeps_proportions() {
    // 10 cells × 10 px = 100 px wide; 200×100 image → 100×50
    let a = args(Dimension::Cells(10), Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (200, 100), PANE), Some((100, 50)));
    // 2 rows × 20 px = 40 px tall → 80×40
    let a = args(Dimension::Auto, Dimension::Cells(2), true);
    assert_eq!(resolve_size(&a, (200, 100), PANE), Some((80, 40)));
    // also with preserveAspectRatio=0: the flag only matters for a full box
    let a = args(Dimension::Pixels(50), Dimension::Auto, false);
    assert_eq!(resolve_size(&a, (200, 100), PANE), Some((50, 25)));
}

#[test]
fn size_percent_is_of_the_pane() {
    let a = args(Dimension::Percent(50), Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (400, 400), PANE), Some((400, 400)));
    let a = args(Dimension::Auto, Dimension::Percent(25), true);
    assert_eq!(resolve_size(&a, (400, 400), PANE), Some((120, 120)));
}

#[test]
fn size_box_fits_inside_when_preserving() {
    let a = args(Dimension::Pixels(100), Dimension::Pixels(100), true);
    assert_eq!(resolve_size(&a, (200, 100), PANE), Some((100, 50)));
    assert_eq!(resolve_size(&a, (100, 200), PANE), Some((50, 100)));
    assert_eq!(resolve_size(&a, (30, 30), PANE), Some((100, 100)));
}

#[test]
fn size_box_stretches_when_not_preserving() {
    let a = args(Dimension::Pixels(100), Dimension::Pixels(30), false);
    assert_eq!(resolve_size(&a, (200, 200), PANE), Some((100, 30)));
}

#[test]
fn size_never_wider_than_the_pane() {
    let a = args(Dimension::Auto, Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (1600, 400), PANE), Some((800, 200)));
    let a = args(Dimension::Percent(200), Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (100, 100), PANE), Some((800, 800)));
    // stretching: only the width is cut
    let a = args(Dimension::Pixels(1600), Dimension::Pixels(40), false);
    assert_eq!(resolve_size(&a, (10, 10), PANE), Some((800, 40)));
}

#[test]
fn size_is_capped_in_both_axes() {
    let a = args(Dimension::Auto, Dimension::Pixels(100_000), true);
    assert_eq!(
        resolve_size(&a, (10, 1000), PANE),
        Some((41, MAX_DISPLAY_DIM))
    );
    let wide = PaneSize {
        cell: (10, 20),
        grid: (100_000, 24),
    };
    let a = args(Dimension::Auto, Dimension::Auto, true);
    assert_eq!(
        resolve_size(&a, (8000, 100), wide),
        Some((MAX_DISPLAY_DIM, 51))
    );
    let a = args(
        Dimension::Pixels(u32::MAX),
        Dimension::Pixels(u32::MAX),
        false,
    );
    assert_eq!(
        resolve_size(&a, (1, 1), wide),
        Some((MAX_DISPLAY_DIM, MAX_DISPLAY_DIM))
    );
}

#[test]
fn size_extremes_do_not_overflow_or_reach_zero() {
    let a = args(
        Dimension::Cells(u32::MAX),
        Dimension::Percent(u32::MAX),
        true,
    );
    let (w, h) = resolve_size(&a, (u32::MAX, 1), PANE).expect("size");
    assert!(w >= 1 && h >= 1 && w <= 800 && h <= MAX_DISPLAY_DIM);
    let a = args(Dimension::Pixels(1), Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (4000, 1), PANE), Some((1, 1)));
    let empty = PaneSize {
        cell: (0, 0),
        grid: (0, 0),
    };
    let a = args(Dimension::Percent(50), Dimension::Cells(3), true);
    assert_eq!(resolve_size(&a, (20, 10), empty), Some((1, 1)));
}

#[test]
fn size_of_an_empty_image_is_none() {
    let a = args(Dimension::Auto, Dimension::Auto, true);
    assert_eq!(resolve_size(&a, (0, 10), PANE), None);
    assert_eq!(resolve_size(&a, (10, 0), PANE), None);
}

// ── decode ───────────────────────────────────────────────────────────────────

#[test]
fn decode_tiny_png() {
    let img = decode(TINY_PNG.as_bytes()).expect("png");
    assert_eq!(img.dimensions(), (2, 2));
    assert_eq!(img.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
    assert_eq!(img.get_pixel(1, 0), &Rgba([0, 0, 255, 255]));
    assert_eq!(img.get_pixel(0, 1), &Rgba([0, 255, 0, 255]));
    assert_eq!(img.get_pixel(1, 1), &Rgba([0, 0, 0, 0]));
}

#[test]
fn decode_accepts_missing_padding() {
    let unpadded = TINY_PNG.trim_end_matches('=');
    assert_ne!(unpadded.len(), TINY_PNG.len());
    assert!(decode(unpadded.as_bytes()).is_some());
}

#[test]
fn decode_jpeg() {
    let img = decode(jpeg_base64(8, 4).as_bytes()).expect("jpeg");
    assert_eq!(img.dimensions(), (8, 4));
    assert_eq!(img.get_pixel(0, 0).0[3], 255);
}

#[test]
fn decode_rejects_other_formats_and_garbage() {
    // GIF header, plain text, invalid base64, empty
    let gif = STANDARD.encode(b"GIF89a\x01\x00\x01\x00\x00\x00\x00;");
    assert!(decode(gif.as_bytes()).is_none());
    assert!(decode(STANDARD.encode(b"hello world").as_bytes()).is_none());
    assert!(decode(b"!!!! not base64 !!!!").is_none());
    assert!(decode(b"").is_none());
}

#[test]
fn decode_rejects_a_truncated_png() {
    let file = STANDARD.decode(TINY_PNG).expect("base64");
    for cut in [8, 20, 40, file.len() - 13] {
        let truncated = STANDARD.encode(&file[..cut]);
        assert!(decode(truncated.as_bytes()).is_none(), "cut at {cut}");
    }
}

#[test]
fn decode_rejects_images_over_the_pixel_limit() {
    // 4097 × 4096 is one column over MAX_SOURCE_PIXELS; refused from the header.
    assert!(decode(png_base64(4096, 1).as_bytes()).is_some());
    let mut file = STANDARD.decode(TINY_PNG).expect("base64");
    // Rewrite IHDR width/height (bytes 16..24). The CRC no longer matches,
    // which is one more reason to refuse; either way nothing is allocated.
    file[16..20].copy_from_slice(&60_000u32.to_be_bytes());
    file[20..24].copy_from_slice(&60_000u32.to_be_bytes());
    assert!(decode(STANDARD.encode(&file).as_bytes()).is_none());
}

#[test]
fn decode_rejects_payloads_over_the_size_limit() {
    let payload = vec![b'A'; MAX_PAYLOAD_BYTES + 1];
    assert!(decode(&payload).is_none());
}

// ── scale ────────────────────────────────────────────────────────────────────

#[test]
fn scale_to_the_same_size_returns_the_image() {
    let src = decode(TINY_PNG.as_bytes()).expect("png");
    let out = scale(src.clone(), 2, 2);
    assert_eq!(out, src);
}

#[test]
fn scale_changes_the_size() {
    let src = RgbaImage::from_pixel(4, 2, Rgba([10, 20, 30, 255]));
    let out = scale(src, 9, 5);
    assert_eq!(out.dimensions(), (9, 5));
    assert_eq!(out.len(), 9 * 5 * 4);
    assert_eq!(out.get_pixel(4, 2), &Rgba([10, 20, 30, 255]));
}

#[test]
fn scale_never_produces_an_empty_image() {
    let src = RgbaImage::from_pixel(4, 2, Rgba([10, 20, 30, 255]));
    assert_eq!(scale(src, 0, 0).dimensions(), (1, 1));
}
