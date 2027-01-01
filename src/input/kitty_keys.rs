//! Key encoding for the kitty keyboard protocol, enhancement level 1
//! ("disambiguate escape codes").
//!
//! Pure functions: a key plus its modifiers in, the bytes for the PTY out.
//! Whether the enhancement is on is decided by the caller (see
//! `terminal::kitty_keyboard`). Spec:
//! <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>.

use winit::keyboard::{Key, NamedKey};

/// Modifiers reported to the program. Super / Cmd is never reported: mmterm
/// keeps it for its own shortcuts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyMods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

impl KeyMods {
    /// The protocol's modifier parameter: 1 + bitmask (shift 1, alt 2, ctrl 4).
    pub fn param(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl)
    }

    fn any(self) -> bool {
        self.shift || self.alt || self.ctrl
    }
}

/// Encode a key press with "disambiguate escape codes" in effect.
///
/// `base` is the key as it would be with no modifiers held (`1` for a `!`
/// typed with Shift), when the platform can tell; it only matters for text
/// keys pressed with Ctrl or Alt, whose key code is the unshifted character.
///
/// Returns `None` for keys this encoder does not know; the caller then keeps
/// the legacy bytes.
pub fn encode(
    key: &Key,
    base: Option<&Key>,
    mods: KeyMods,
    application_cursor_keys: bool,
) -> Option<Vec<u8>> {
    match key {
        Key::Named(named) => encode_named(*named, mods, application_cursor_keys),
        Key::Character(text) => encode_text(text, base, mods),
        _ => None,
    }
}

fn encode_named(key: NamedKey, mods: KeyMods, application_cursor_keys: bool) -> Option<Vec<u8>> {
    Some(match key {
        // Enter, Tab and Backspace keep their legacy bytes when pressed alone,
        // so a shell stays usable if a program exits without restoring the mode.
        NamedKey::Enter => legacy_or_csi_u(13, b"\r", mods),
        NamedKey::Tab => legacy_or_csi_u(9, b"\t", mods),
        NamedKey::Backspace => legacy_or_csi_u(127, b"\x7f", mods),
        // Esc is the key this mode exists for: never a bare 0x1b.
        NamedKey::Escape => csi_u(27, mods),
        NamedKey::Space => return encode_text(" ", None, mods),
        NamedKey::ArrowUp => csi_letter(b'A', mods, application_cursor_keys),
        NamedKey::ArrowDown => csi_letter(b'B', mods, application_cursor_keys),
        NamedKey::ArrowRight => csi_letter(b'C', mods, application_cursor_keys),
        NamedKey::ArrowLeft => csi_letter(b'D', mods, application_cursor_keys),
        NamedKey::Home => csi_letter(b'H', mods, application_cursor_keys),
        NamedKey::End => csi_letter(b'F', mods, application_cursor_keys),
        // F1–F4 are SS3 keys; unlike the cursor keys they do not depend on DECCKM.
        NamedKey::F1 => csi_letter(b'P', mods, true),
        NamedKey::F2 => csi_letter(b'Q', mods, true),
        // `CSI 1 ; mods R` would be read as a cursor position report, so a
        // modified F3 uses the tilde form.
        NamedKey::F3 if mods.any() => csi_tilde(13, mods),
        NamedKey::F3 => b"\x1bOR".to_vec(),
        NamedKey::F4 => csi_letter(b'S', mods, true),
        other => csi_tilde(tilde_number(other)?, mods),
    })
}

/// Number of the keys sent as `CSI number ~`.
fn tilde_number(key: NamedKey) -> Option<u32> {
    Some(match key {
        NamedKey::Insert => 2,
        NamedKey::Delete => 3,
        NamedKey::PageUp => 5,
        NamedKey::PageDown => 6,
        NamedKey::F5 => 15,
        NamedKey::F6 => 17,
        NamedKey::F7 => 18,
        NamedKey::F8 => 19,
        NamedKey::F9 => 20,
        NamedKey::F10 => 21,
        NamedKey::F11 => 23,
        NamedKey::F12 => 24,
        _ => return None,
    })
}

/// A key that types text. Alone or with Shift it still sends its text; with
/// Ctrl or Alt it becomes `CSI code ; mods u`, `code` being the unshifted key.
fn encode_text(text: &str, base: Option<&Key>, mods: KeyMods) -> Option<Vec<u8>> {
    if !mods.ctrl && !mods.alt {
        return Some(text.as_bytes().to_vec());
    }
    let code = base
        .and_then(base_key_code)
        .or_else(|| text_key_code(text, mods.ctrl))?;
    Some(csi_u(code, mods))
}

fn base_key_code(base: &Key) -> Option<u32> {
    match base {
        Key::Character(text) => text_key_code(text, false),
        Key::Named(NamedKey::Space) => Some(u32::from(b' ')),
        _ => None,
    }
}

/// Key code of a single-character key: its lowercase code point. Text longer
/// than one character (a composed sequence) has no key code.
fn text_key_code(text: &str, ctrl: bool) -> Option<u32> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    if c.is_control() {
        // Some platforms report Ctrl+letter as the control character itself.
        return if ctrl { control_char_key(c) } else { None };
    }
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => Some(l as u32),
        _ => Some(c as u32),
    }
}

/// The key that produces control character `c` when pressed with Ctrl.
fn control_char_key(c: char) -> Option<u32> {
    let n = c as u32;
    match n {
        0 => Some(u32::from(b' ')),
        1..=26 => Some(u32::from(b'a') + n - 1),
        // ESC FS GS RS US ← Ctrl+[ \ ] ^ _
        27..=31 => Some(u32::from(b'[') + n - 27),
        _ => None,
    }
}

fn legacy_or_csi_u(code: u32, legacy: &[u8], mods: KeyMods) -> Vec<u8> {
    if mods.any() {
        csi_u(code, mods)
    } else {
        legacy.to_vec()
    }
}

/// `CSI code u`, or `CSI code ; mods u` when a modifier is held.
fn csi_u(code: u32, mods: KeyMods) -> Vec<u8> {
    if mods.any() {
        format!("\x1b[{};{}u", code, mods.param()).into_bytes()
    } else {
        format!("\x1b[{code}u").into_bytes()
    }
}

/// `CSI number ~`, or `CSI number ; mods ~` when a modifier is held.
fn csi_tilde(number: u32, mods: KeyMods) -> Vec<u8> {
    if mods.any() {
        format!("\x1b[{};{}~", number, mods.param()).into_bytes()
    } else {
        format!("\x1b[{number}~").into_bytes()
    }
}

/// `CSI 1 ; mods letter` when a modifier is held; otherwise the legacy
/// `CSI letter`, or `SS3 letter` when `ss3` (application cursor keys) is set.
fn csi_letter(letter: u8, mods: KeyMods, ss3: bool) -> Vec<u8> {
    if mods.any() {
        let mut bytes = format!("\x1b[1;{}", mods.param()).into_bytes();
        bytes.push(letter);
        bytes
    } else if ss3 {
        vec![0x1b, b'O', letter]
    } else {
        vec![0x1b, b'[', letter]
    }
}

#[cfg(test)]
#[path = "kitty_keys_test.rs"]
mod tests;
