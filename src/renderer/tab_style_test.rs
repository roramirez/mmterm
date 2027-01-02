use super::{TabColors, TabLook, fill_circle, fill_some, mix};
use crate::theme::default_theme;
use crate::ui::tabs::TabMark;

#[test]
fn mix_moves_a_color_towards_another() {
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 0), 0xFF00_0000);
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 100), 0xFFFF_FFFF);
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 50), 0xFF80_8080);
    // Channels are mixed on their own, and the result is opaque.
    assert_eq!(mix(0x00FF_0000, 0x0000_00FF, 50), 0xFF80_0080);
    // Symmetric: dark towards light moves as far as light towards dark.
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 10) & 0xFF, 26);
    assert_eq!(mix(0xFFFF_FFFF, 0xFF00_0000, 10) & 0xFF, 255 - 26 + 1);
    // Out-of-range percentages are clamped.
    assert_eq!(mix(0xFF00_0000, 0xFFFF_FFFF, 250), 0xFFFF_FFFF);
}

#[test]
fn fill_circle_fills_the_middle_and_leaves_the_corners() {
    for d in [1u32, 2, 7, 14] {
        let bw = d + 4;
        let mut buf = vec![0u32; (bw * bw) as usize];
        fill_circle(&mut buf, bw, 2, 2, d, 1);
        let at = |x: u32, y: u32| buf[(y * bw + x) as usize];
        assert_eq!(at(2 + d / 2, 2 + d / 2), 1, "centre of a {d}px dot");
        // Nothing outside the bounding box.
        let painted = buf.iter().filter(|&&p| p == 1).count() as u32;
        assert!(painted <= d * d);
        for (i, &p) in buf.iter().enumerate() {
            let (x, y) = (i as u32 % bw, i as u32 / bw);
            if p == 1 {
                assert!((2..2 + d).contains(&x) && (2..2 + d).contains(&y));
            }
        }
        if d >= 7 {
            assert_eq!(at(2, 2), 0, "corner of a {d}px dot");
            assert_eq!(at(1 + d, 1 + d), 0);
        }
    }
    // Off the buffer: clipped, not a panic.
    fill_circle(&mut [0u32; 4], 2, 5, 5, 7, 1);
}

#[test]
fn fill_some_draws_only_when_there_is_a_color() {
    let mut buf = vec![0u32; 16];
    fill_some(&mut buf, 4, [1, 1, 2, 2], None);
    assert!(buf.iter().all(|&p| p == 0));
    fill_some(&mut buf, 4, [1, 1, 2, 2], Some(7));
    assert_eq!(buf.iter().filter(|&&p| p == 7).count(), 4);
    assert_eq!(buf[5], 7);
}

#[test]
fn tab_colors_are_distinct_steps_between_background_and_foreground() {
    let theme = default_theme();
    let c = TabColors::new(&theme);
    let steps = [c.bg, c.hover, c.active, c.dim, c.name, c.name_active];
    for pair in steps.windows(2) {
        assert_ne!(pair[0], pair[1]);
    }
}

fn look(is_active: bool, hovered: bool, mark: TabMark) -> TabLook {
    TabLook {
        is_active,
        hovered,
        mark,
    }
}

#[test]
fn the_active_tab_is_lifted_more_than_a_hovered_one() {
    let c = TabColors::new(&default_theme());
    assert_eq!(look(false, false, TabMark::None).background(&c), None);
    assert_eq!(
        look(false, true, TabMark::None).background(&c),
        Some(c.hover)
    );
    assert_eq!(
        look(true, false, TabMark::None).background(&c),
        Some(c.active)
    );
    assert_eq!(
        look(true, true, TabMark::None).background(&c),
        Some(c.active)
    );
}

#[test]
fn the_edge_is_the_accent_when_active_and_red_when_a_command_failed() {
    let c = TabColors::new(&default_theme());
    assert_eq!(look(true, false, TabMark::None).edge(&c), Some(c.accent));
    assert_eq!(look(false, false, TabMark::Failed).edge(&c), Some(c.failed));
    assert_eq!(look(false, true, TabMark::None).edge(&c), None);
    assert_eq!(look(false, false, TabMark::Activity).edge(&c), None);
    assert_eq!(look(false, false, TabMark::Bell).edge(&c), None);
}

#[test]
fn output_and_bell_are_dots_and_a_failed_command_is_not() {
    let c = TabColors::new(&default_theme());
    assert_eq!(
        look(false, false, TabMark::Activity).dot(&c),
        Some(c.failed)
    );
    assert_eq!(look(false, false, TabMark::Bell).dot(&c), Some(c.bell));
    assert_eq!(look(false, false, TabMark::Failed).dot(&c), None);
    assert_eq!(look(false, false, TabMark::None).dot(&c), None);
}

#[test]
fn the_active_tab_has_an_accent_number_and_a_full_strength_name() {
    let c = TabColors::new(&default_theme());
    assert_eq!(
        look(true, false, TabMark::None).text(&c),
        (c.accent, c.name_active)
    );
    assert_eq!(look(false, true, TabMark::None).text(&c), (c.dim, c.name));
}
