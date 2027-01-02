//! Keys of Normal and Visual mode that need more than one press: counts
//! (`5j`), `gg`, and the character searches (`f<char>`, `;`, `,`).
//!
//! `handle_key` is stateless, so the keys typed so far are kept in
//! `MotionInput` and every key press in Normal or Visual mode is offered to
//! `MotionInput::feed` first.

use winit::keyboard::{Key, NamedKey};

use super::keybindings::Action;
use super::line_motion::FindKind;
use super::mode::InputMode;

/// Largest count accepted; further digits are ignored.
pub const MAX_COUNT: usize = 9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    /// `g` was pressed; a second `g` completes `gg`.
    G,
    /// `f` / `t` / `F` / `T` was pressed; the next character is the target.
    Find(FindKind),
}

/// What `feed` decided about a key press.
pub enum KeyOutcome {
    /// Not a multi-key motion: handle the key as usual, this many times.
    Pass(usize),
    /// The key was taken as part of a sequence that is not complete yet.
    Consumed,
    /// The sequence is complete: run this action.
    Act(Action),
}

/// The keys of an unfinished motion, plus the last character search so `;`
/// and `,` can repeat it. Session-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionInput {
    count: Option<usize>,
    pending: Pending,
    last_find: Option<(FindKind, char)>,
}

impl Default for MotionInput {
    fn default() -> Self {
        Self {
            count: None,
            pending: Pending::None,
            last_find: None,
        }
    }
}

/// Keys that only report a modifier going down; they must not disturb a
/// sequence (`f` then Shift+`X` presses Shift in between).
fn is_modifier_key(key: &Key) -> bool {
    matches!(
        key,
        Key::Named(
            NamedKey::Shift
                | NamedKey::Control
                | NamedKey::Alt
                | NamedKey::AltGraph
                | NamedKey::Super
                | NamedKey::Meta
                | NamedKey::Hyper
                | NamedKey::CapsLock
                | NamedKey::NumLock
                | NamedKey::ScrollLock
                | NamedKey::Fn
                | NamedKey::FnLock
                | NamedKey::Symbol
                | NamedKey::SymbolLock
        )
    )
}

/// The single character a key types, if any. Space is a named key.
fn typed_char(key: &Key) -> Option<char> {
    match key {
        Key::Named(NamedKey::Space) => Some(' '),
        Key::Character(s) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some(c),
                _ => None,
            }
        }
        _ => None,
    }
}

fn find_kind(c: char) -> Option<FindKind> {
    match c {
        'f' => Some(FindKind::Forward),
        't' => Some(FindKind::ForwardTill),
        'F' => Some(FindKind::Backward),
        'T' => Some(FindKind::BackwardTill),
        _ => None,
    }
}

impl MotionInput {
    /// Forget an unfinished sequence (the last character search is kept).
    pub fn reset(&mut self) {
        self.count = None;
        self.pending = Pending::None;
    }

    /// True while a count or an unfinished sequence is waiting for more keys.
    pub fn is_pending(&self) -> bool {
        self.count.is_some() || self.pending != Pending::None
    }

    fn take_count(&mut self) -> usize {
        self.count.take().unwrap_or(1)
    }

    /// Offer a key press. `modified` is true when Ctrl, Alt or Cmd is held
    /// (Shift is part of the character and does not count).
    ///
    /// Outside Normal and Visual mode nothing is taken and any unfinished
    /// sequence is dropped.
    pub fn feed(&mut self, key: &Key, modified: bool, mode: &InputMode) -> KeyOutcome {
        let visual = matches!(mode, InputMode::Visual { .. });
        if !visual && !matches!(mode, InputMode::Normal) {
            self.reset();
            return KeyOutcome::Pass(1);
        }
        if is_modifier_key(key) || matches!(key, Key::Dead(_) | Key::Unidentified(_)) {
            return KeyOutcome::Pass(1);
        }
        if modified {
            // A shortcut ends any sequence; a count still applies to it
            // (`3` then Ctrl+D).
            self.pending = Pending::None;
            return KeyOutcome::Pass(self.take_count());
        }
        if *key == Key::Named(NamedKey::Escape) {
            // Escape cancels an unfinished sequence without leaving the mode.
            let was_pending = self.is_pending();
            self.reset();
            return if was_pending {
                KeyOutcome::Consumed
            } else {
                KeyOutcome::Pass(1)
            };
        }
        let Some(c) = typed_char(key) else {
            // Arrows, PageUp, …: not part of a sequence, but a count applies.
            self.pending = Pending::None;
            return KeyOutcome::Pass(self.take_count());
        };
        match std::mem::replace(&mut self.pending, Pending::None) {
            Pending::Find(kind) => {
                self.last_find = Some((kind, c));
                return KeyOutcome::Act(Action::VisualFind {
                    kind,
                    ch: c,
                    count: self.take_count(),
                    repeat: false,
                });
            }
            Pending::G => {
                self.count = None;
                if c == 'g' {
                    return KeyOutcome::Act(if visual {
                        Action::VisualTop
                    } else {
                        Action::ScrollToTop
                    });
                }
                // Anything else abandons the `g` and is handled on its own.
            }
            Pending::None => {}
        }
        self.feed_char(c, visual)
    }

    fn feed_char(&mut self, c: char, visual: bool) -> KeyOutcome {
        if let Some(d) = c.to_digit(10)
            && (d > 0 || self.count.is_some())
        {
            let next = self.count.unwrap_or(0) * 10 + d as usize;
            if next <= MAX_COUNT {
                self.count = Some(next);
            }
            return KeyOutcome::Consumed;
        }
        if c == 'g' {
            self.pending = Pending::G;
            return KeyOutcome::Consumed;
        }
        if visual {
            if let Some(kind) = find_kind(c) {
                self.pending = Pending::Find(kind);
                return KeyOutcome::Consumed;
            }
            if c == ';' || c == ',' {
                let count = self.take_count();
                let Some((kind, ch)) = self.last_find else {
                    return KeyOutcome::Consumed;
                };
                return KeyOutcome::Act(Action::VisualFind {
                    kind: if c == ',' { kind.reversed() } else { kind },
                    ch,
                    count,
                    repeat: true,
                });
            }
        }
        KeyOutcome::Pass(self.take_count())
    }
}

#[cfg(test)]
#[path = "motion_keys_test.rs"]
mod tests;
