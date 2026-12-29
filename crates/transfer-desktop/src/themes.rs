//! RustyFiles-compatible custom `theme.toml` folder loader.
//!
//! Reads `<config_dir>/themes/<ThemeName>/theme.toml` supporting `[dark]` and `[light]`
//! tables with `#RRGGBB` / `#RRGGBBAA` hex color values (zero extra crate dependencies).

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct CustomThemeDef {
    pub id: String,
    pub name: String,
    pub dark: HashMap<String, String>,
    pub light: HashMap<String, String>,
}

/// Returns the user themes directory (`<config_dir>/themes`) and seeds a commented
/// example file (`Example_Nord/theme.toml`) on first visit if empty.
pub fn themes_dir(config_dir: &Path) -> PathBuf {
    let dir = config_dir.join("themes");
    let _ = std::fs::create_dir_all(&dir);
    let example_dir = dir.join("Custom_Example");
    let example_file = example_dir.join("theme.toml");
    if std::fs::read_dir(&dir)
        .ok()
        .is_some_and(|mut it| it.next().is_none())
    {
        let _ = std::fs::create_dir_all(&example_dir);
        let sample = r##"# QuickTransfer Custom Theme (RustyFiles theme.toml format)
# Duplicate this folder, rename it, and tweak any hex colors (#RRGGBB or #RRGGBBAA).
# Omitted keys fall back to the active built-in palette.

[dark]
window_bg = "#0c1324"
content_bg = "#131c31"
sidebar_bg = "#0e1629"
accent = "#4cc3ff"
text = "#f1f5ff"
muted = "#8ca1c7"
border = "#283654"

[light]
window_bg = "#eef2f8"
content_bg = "#ffffff"
sidebar_bg = "#e6ecf5"
accent = "#0066cc"
text = "#0f172a"
muted = "#5b6b84"
border = "#cbd5e1"
"##;
        let _ = std::fs::write(&example_file, sample);
    }
    dir
}

pub fn load_custom_themes(config_dir: &Path) -> Vec<CustomThemeDef> {
    let dir = themes_dir(config_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let toml_path = path.join("theme.toml");
        let Ok(raw) = std::fs::read_to_string(&toml_path) else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let (dark, light) = parse_theme_toml(&raw);
        out.push(CustomThemeDef {
            id: format!("custom:{name}"),
            name,
            dark,
            light,
        });
    }
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

fn parse_theme_toml(raw: &str) -> (HashMap<String, String>, HashMap<String, String>) {
    let mut dark = HashMap::new();
    let mut light = HashMap::new();
    let mut section = "";

    for line in raw.lines() {
        let trimmed = strip_toml_comment(line).trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed[1..trimmed.len() - 1].trim();
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().trim_matches('"').trim_matches('\'').trim();
        if !is_valid_hex(val) {
            continue;
        }
        match section {
            "dark" => {
                dark.insert(key, val.to_owned());
            }
            "light" => {
                light.insert(key, val.to_owned());
            }
            _ => {}
        }
    }
    (dark, light)
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut quote_char = '"';
    for (idx, ch) in line.char_indices() {
        if (ch == '"' || ch == '\'') && !in_quotes {
            in_quotes = true;
            quote_char = ch;
        } else if in_quotes && ch == quote_char {
            in_quotes = false;
        } else if ch == '#' && !in_quotes {
            return &line[..idx];
        }
    }
    line
}

fn is_valid_hex(val: &str) -> bool {
    let Some(hex) = val.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}
