//! Key handling shared by the single-line text prompts (scrollback search,
//! command palette, screenshot name, tab rename).

use winit::keyboard::{Key, NamedKey};

/// The text a key press types into a text prompt, if any. The space bar
/// arrives as a named key, not as a character, so it is mapped here once for
/// every prompt.
pub fn typed_text(key: &Key) -> Option<&str> {
    match key {
        Key::Named(NamedKey::Space) => Some(" "),
        Key::Character(s) => Some(s.as_str()),
        _ => None,
    }
}

/// The prompt text after an editing key: `Backspace` removes the last
/// character and a typing key (see [`typed_text`]) appends its text. `None`
/// for any other key, which leaves the prompt untouched.
pub fn edited_text(text: &str, key: &Key) -> Option<String> {
    let mut edited = text.to_string();
    match key {
        Key::Named(NamedKey::Backspace) => {
            edited.pop();
        }
        key => edited.push_str(typed_text(key)?),
    }
    Some(edited)
}

#[cfg(test)]
#[path = "prompt_test.rs"]
mod tests;
