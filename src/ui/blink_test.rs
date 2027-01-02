use super::*;

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn phase_starts_shown_and_alternates_every_interval() {
    let i = MS(500);
    assert!(phase_visible(MS(0), i));
    assert!(phase_visible(MS(499), i));
    assert!(!phase_visible(MS(500), i));
    assert!(!phase_visible(MS(999), i));
    assert!(phase_visible(MS(1000), i));
    assert!(!phase_visible(MS(1500), i));
    // Far from the epoch the phase is still exact.
    assert!(phase_visible(MS(500 * 1_000_000), i));
    assert!(!phase_visible(MS(500 * 1_000_001), i));
}

#[test]
fn zero_interval_never_hides() {
    assert!(phase_visible(MS(0), Duration::ZERO));
    assert!(phase_visible(MS(12_345), Duration::ZERO));
    assert_eq!(until_next_toggle(MS(12_345), Duration::ZERO), None);
}

#[test]
fn until_next_toggle_counts_down_to_the_flip() {
    let i = MS(500);
    assert_eq!(until_next_toggle(MS(0), i), Some(MS(500)));
    assert_eq!(until_next_toggle(MS(120), i), Some(MS(380)));
    assert_eq!(until_next_toggle(MS(499), i), Some(MS(1)));
    assert_eq!(until_next_toggle(MS(500), i), Some(MS(500)));
    assert_eq!(until_next_toggle(MS(1730), i), Some(MS(270)));
}

#[test]
fn tick_is_none_when_nothing_blinks_on_screen() {
    assert_eq!(tick(true, false, true, MS(700), MS(500)), None);
}

#[test]
fn tick_is_none_when_disabled_or_interval_zero() {
    assert_eq!(tick(false, true, true, MS(700), MS(500)), None);
    assert_eq!(tick(true, true, true, MS(700), Duration::ZERO), None);
}

#[test]
fn tick_only_waits_while_the_drawn_phase_is_current() {
    // 120 ms in: shown phase, and the last frame drew it shown.
    assert_eq!(
        tick(true, true, true, MS(120), MS(500)),
        Some(Tick {
            redraw: false,
            wake_in: MS(380)
        })
    );
    // 700 ms in: hidden phase, and the last frame drew it hidden.
    assert_eq!(
        tick(true, true, false, MS(700), MS(500)),
        Some(Tick {
            redraw: false,
            wake_in: MS(300)
        })
    );
}

#[test]
fn tick_redraws_when_the_phase_flipped_since_the_last_frame() {
    assert_eq!(
        tick(true, true, true, MS(700), MS(500)),
        Some(Tick {
            redraw: true,
            wake_in: MS(300)
        })
    );
    assert_eq!(
        tick(true, true, false, MS(1010), MS(500)),
        Some(Tick {
            redraw: true,
            wake_in: MS(490)
        })
    );
}
