use super::*;

#[test]
fn starts_with_no_enhancements() {
    let k = KittyKeyboard::default();
    assert_eq!(k.flags(), 0);
    assert_eq!(k.depth(), 0);
}

#[test]
fn push_makes_flags_current_and_pop_restores_previous() {
    let mut k = KittyKeyboard::default();
    k.push(1);
    assert_eq!(k.flags(), 1);
    k.push(0);
    assert_eq!(k.flags(), 0);
    k.pop(1);
    assert_eq!(k.flags(), 1);
    k.pop(1);
    assert_eq!(k.flags(), 0);
}

#[test]
fn pop_several_entries_at_once() {
    let mut k = KittyKeyboard::default();
    k.push(1);
    k.push(1);
    k.push(0);
    k.pop(2);
    assert_eq!(k.flags(), 1);
    assert_eq!(k.depth(), 1);
}

#[test]
fn pop_past_the_bottom_turns_everything_off() {
    let mut k = KittyKeyboard::default();
    k.set(1, 1);
    k.push(1);
    k.pop(5);
    assert_eq!(k.flags(), 0);
    assert_eq!(k.depth(), 0);
}

#[test]
fn pop_on_empty_stack_clears_flags_set_in_place() {
    let mut k = KittyKeyboard::default();
    k.set(1, 1);
    k.pop(1);
    assert_eq!(k.flags(), 0);
}

#[test]
fn pop_zero_is_a_no_op() {
    let mut k = KittyKeyboard::default();
    k.push(1);
    k.pop(0);
    assert_eq!(k.flags(), 1);
    assert_eq!(k.depth(), 1);
}

#[test]
fn stack_is_bounded_and_drops_the_oldest_entry() {
    let mut k = KittyKeyboard::default();
    for _ in 0..(MAX_STACK + 20) {
        k.push(1);
    }
    assert_eq!(k.depth(), MAX_STACK);
    assert_eq!(k.flags(), 1);
    // Every surviving entry was pushed over flags = 1, except that the very
    // first one (flags = 0) has been evicted.
    k.pop(MAX_STACK);
    assert_eq!(k.flags(), 1);
    k.pop(1);
    assert_eq!(k.flags(), 0);
}

#[test]
fn set_modes_replace_add_and_remove() {
    let mut k = KittyKeyboard::default();
    k.set(1, 1);
    assert_eq!(k.flags(), 1);
    k.set(0, 1);
    assert_eq!(k.flags(), 0);
    k.set(1, 2);
    assert_eq!(k.flags(), 1);
    k.set(4, 2);
    assert_eq!(k.flags(), 1, "adding another bit keeps flag 1");
    k.set(4, 3);
    assert_eq!(k.flags(), 1, "removing another bit keeps flag 1");
    k.set(1, 3);
    assert_eq!(k.flags(), 0);
}

#[test]
fn set_with_unknown_mode_is_ignored() {
    let mut k = KittyKeyboard::default();
    k.set(1, 1);
    k.set(0, 7);
    assert_eq!(k.flags(), 1);
}

#[test]
fn set_does_not_change_stack_depth() {
    let mut k = KittyKeyboard::default();
    k.push(0);
    k.set(1, 1);
    assert_eq!(k.depth(), 1);
    k.pop(1);
    assert_eq!(k.flags(), 0);
}

#[test]
fn unsupported_flags_are_stored_but_not_reported() {
    let mut k = KittyKeyboard::default();
    k.push(0b1_1111);
    assert_eq!(k.flags(), DISAMBIGUATE);
    k.set(0b1_1110, 1);
    assert_eq!(k.flags(), 0);
    // The stored bits survive: adding flag 1 back and then removing the
    // others still leaves flag 1.
    k.set(1, 2);
    k.set(0b1_1110, 3);
    assert_eq!(k.flags(), DISAMBIGUATE);
}

#[test]
fn bits_outside_the_protocol_are_dropped() {
    let mut k = KittyKeyboard::default();
    k.push(0xffe0);
    assert_eq!(k.flags(), 0);
    k.push(0x0101);
    assert_eq!(k.flags(), 1);
}

#[test]
fn reset_clears_flags_and_stack() {
    let mut k = KittyKeyboard::default();
    k.push(1);
    k.push(1);
    k.reset();
    assert_eq!(k, KittyKeyboard::default());
}
