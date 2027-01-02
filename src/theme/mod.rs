use std::path::{Path, PathBuf};

use crate::config::parse_hex;
use crate::terminal::grid::{Color, GridColors};

mod custom;
pub use custom::{ThemeWatch, create_theme};

const BUNDLED: &[(&str, &str)] = &[
    ("default", include_str!("themes/default.toml")),
    (
        "catppuccin-mocha",
        include_str!("themes/catppuccin-mocha.toml"),
    ),
    ("dracula", include_str!("themes/dracula.toml")),
    ("gruvbox-dark", include_str!("themes/gruvbox-dark.toml")),
    ("monokai", include_str!("themes/monokai.toml")),
    ("nord", include_str!("themes/nord.toml")),
    ("one-dark", include_str!("themes/one-dark.toml")),
    ("solarized-dark", include_str!("themes/solarized-dark.toml")),
    ("tokyo-night", include_str!("themes/tokyo-night.toml")),
    ("ereader", include_str!("themes/ereader.toml")),
    ("totoro", include_str!("themes/totoro.toml")),
];

/// All colors needed to render a mmterm session.
#[derive(Debug, Clone)]
pub struct ResolvedTheme {
    pub foreground: Color,
    pub background: Color,
    pub cursor: Color,
    pub selection: Color,
    pub palette: [Color; 16],
    // UI chrome
    pub search_match: Color,
    pub search_current: Color,
    pub scrollbar: Color,
    pub badge: Color,
    pub separator: Color,
    // Overlay chrome (config panel + command palette backgrounds). Every other
    // overlay color maps to the fields above / the palette in the renderer, so
    // only the two panel backgrounds need dedicated theme fields.
    pub overlay_bg: Color,
    pub overlay_bg_sel: Color,
}

impl ResolvedTheme {
    /// The colors a pane's grid takes from the theme.
    pub fn grid_colors(&self) -> GridColors {
        GridColors {
            fg: self.foreground,
            bg: self.background,
            cursor: self.cursor,
            selection: self.selection,
            palette: self.palette,
        }
    }
}

/// Raw TOML shape of a theme file.
#[derive(serde::Deserialize)]
struct ThemeFile {
    foreground: String,
    background: String,
    color0: String,
    color1: String,
    color2: String,
    color3: String,
    color4: String,
    color5: String,
    color6: String,
    color7: String,
    color8: String,
    color9: String,
    color10: String,
    color11: String,
    color12: String,
    color13: String,
    color14: String,
    color15: String,
    // Optional UI fields — derived from palette if absent.
    cursor: Option<String>,
    selection: Option<String>,
    search_match: Option<String>,
    search_current: Option<String>,
    scrollbar: Option<String>,
    badge: Option<String>,
    separator: Option<String>,
    overlay_bg: Option<String>,
    overlay_bg_sel: Option<String>,
}

/// Linear mix of two colors, `t` in 0.0..=1.0 (0 → a, 1 → b).
fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color::rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

/// Parses one `#rrggbb` theme color, naming the field when it is malformed so
/// a typo in a hand-written theme is reported instead of rendering as black.
fn color(field: &str, value: &str) -> Result<Color, String> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(parse_hex(hex))
    } else {
        Err(format!("{field} = \"{value}\" is not a #rrggbb color"))
    }
}

/// An optional UI color, or `fallback` when the theme file leaves it out.
fn optional(field: &str, value: &Option<String>, fallback: Color) -> Result<Color, String> {
    value.as_deref().map_or(Ok(fallback), |v| color(field, v))
}

fn resolve_palette(tf: &ThemeFile) -> Result<[Color; 16], String> {
    let raw = [
        &tf.color0,
        &tf.color1,
        &tf.color2,
        &tf.color3,
        &tf.color4,
        &tf.color5,
        &tf.color6,
        &tf.color7,
        &tf.color8,
        &tf.color9,
        &tf.color10,
        &tf.color11,
        &tf.color12,
        &tf.color13,
        &tf.color14,
        &tf.color15,
    ];
    let mut palette = [Color::BLACK; 16];
    for (i, value) in raw.iter().enumerate() {
        palette[i] = color(&format!("color{i}"), value)?;
    }
    Ok(palette)
}

fn resolve(tf: &ThemeFile) -> Result<ResolvedTheme, String> {
    let palette = resolve_palette(tf)?;
    let background = color("background", &tf.background)?;
    Ok(ResolvedTheme {
        foreground: color("foreground", &tf.foreground)?,
        background,
        cursor: optional("cursor", &tf.cursor, palette[15])?,
        selection: optional("selection", &tf.selection, palette[0])?,
        search_match: optional("search_match", &tf.search_match, palette[3])?,
        search_current: optional("search_current", &tf.search_current, palette[1])?,
        scrollbar: optional("scrollbar", &tf.scrollbar, palette[8])?,
        badge: optional("badge", &tf.badge, palette[2])?,
        separator: optional("separator", &tf.separator, palette[0])?,
        // Panel background: a touch lighter than the terminal background so the
        // overlay reads as a raised surface over the dimmed terminal. The
        // selected row is lighter still. Both default-derive from the theme.
        overlay_bg: optional(
            "overlay_bg",
            &tf.overlay_bg,
            mix(background, palette[8], 0.12),
        )?,
        overlay_bg_sel: optional(
            "overlay_bg_sel",
            &tf.overlay_bg_sel,
            mix(background, palette[8], 0.28),
        )?,
        palette,
    })
}

/// Returns the built-in default theme (catppuccin-mocha).
pub fn default_theme() -> ResolvedTheme {
    let tf: ThemeFile = toml::from_str(BUNDLED[0].1).expect("bundled default.toml is invalid");
    resolve(&tf).expect("bundled default.toml has an invalid color")
}

/// Returns `~/.config/mmterm/themes/`.
pub fn themes_dir() -> PathBuf {
    dirs_next::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mmterm")
        .join("themes")
}

/// Writes bundled theme files to `themes_dir` if they do not yet exist.
/// Never overwrites user edits.
pub fn install_bundled_themes(themes_dir: &Path) {
    if let Err(e) = std::fs::create_dir_all(themes_dir) {
        log::warn!("Could not create themes dir {}: {e}", themes_dir.display());
        return;
    }
    for (name, content) in BUNDLED {
        let path = themes_dir.join(format!("{name}.toml"));
        if !path.exists()
            && let Err(e) = std::fs::write(&path, content)
        {
            log::warn!("Could not write theme {name}: {e}");
        }
    }
}

/// Loads a theme by name from `themes_dir/<name>.toml`.
/// Returns an error string if the file is missing or malformed.
pub fn load_theme(name: &str, themes_dir: &Path) -> Result<ResolvedTheme, String> {
    let path = themes_dir.join(format!("{name}.toml"));
    let raw = std::fs::read_to_string(&path).map_err(|_| {
        format!(
            "theme \"{name}\" not found — check {}",
            themes_dir.display()
        )
    })?;
    let tf: ThemeFile =
        toml::from_str(&raw).map_err(|e| format!("invalid theme \"{name}\": {e}"))?;
    resolve(&tf).map_err(|e| format!("invalid theme \"{name}\": {e}"))
}

/// Returns available theme names from `themes_dir`, sorted alphabetically.
pub fn list_themes(themes_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(themes_dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("toml") {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

#[cfg(test)]
#[path = "theme_test.rs"]
mod tests;
