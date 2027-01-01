//! Kitty keyboard protocol negotiation state ("progressive enhancement").
//!
//! A program asks for enhanced key reporting with `CSI > flags u` (push),
//! `CSI = flags ; mode u` (set) and `CSI < n u` (pop), and reads the current
//! value with `CSI ? u`. Each screen (main / alternate) owns one
//! [`KittyKeyboard`]. See <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>.

/// Flag 1: "disambiguate escape codes" — the only enhancement mmterm encodes.
pub const DISAMBIGUATE: u8 = 0b1;

/// Enhancements that change how mmterm encodes keys. The other flag bits are
/// accepted and stored, but never reported back and never acted on.
pub const SUPPORTED_FLAGS: u8 = DISAMBIGUATE;

/// The five flag bits the protocol defines.
const KNOWN_FLAGS: u8 = 0b1_1111;

/// Saved entries kept per screen; pushing past this drops the oldest one.
pub const MAX_STACK: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KittyKeyboard {
    /// Flags requested for this screen (all known bits, supported or not).
    flags: u8,
    /// Flags to return to on pop, oldest first.
    saved: Vec<u8>,
}

impl KittyKeyboard {
    /// The enhancements actually in effect: the requested flags masked to the
    /// ones mmterm implements. This is what `CSI ? u` reports.
    pub fn flags(&self) -> u8 {
        self.flags & SUPPORTED_FLAGS
    }

    /// `CSI > flags u`: remember the current flags and make `flags` current.
    pub fn push(&mut self, flags: u16) {
        if self.saved.len() >= MAX_STACK {
            self.saved.remove(0);
        }
        self.saved.push(self.flags);
        self.flags = known(flags);
    }

    /// `CSI < n u`: drop `n` entries. Popping past the bottom of the stack
    /// leaves every enhancement off.
    pub fn pop(&mut self, n: usize) {
        for _ in 0..n {
            match self.saved.pop() {
                Some(previous) => self.flags = previous,
                None => {
                    self.flags = 0;
                    return;
                }
            }
        }
    }

    /// `CSI = flags ; mode u`: change the current flags in place.
    /// Mode 1 replaces them, 2 sets the given bits, 3 clears the given bits;
    /// any other mode is ignored.
    pub fn set(&mut self, flags: u16, mode: u16) {
        let flags = known(flags);
        match mode {
            1 => self.flags = flags,
            2 => self.flags |= flags,
            3 => self.flags &= !flags,
            _ => {}
        }
    }

    /// Forget everything, as on a full terminal reset (RIS).
    pub fn reset(&mut self) {
        self.flags = 0;
        self.saved.clear();
    }

    #[cfg(test)]
    pub(crate) fn depth(&self) -> usize {
        self.saved.len()
    }
}

fn known(flags: u16) -> u8 {
    (flags & u16::from(KNOWN_FLAGS)) as u8
}

#[cfg(test)]
#[path = "kitty_keyboard_test.rs"]
mod tests;
