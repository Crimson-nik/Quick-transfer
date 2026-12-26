//! Cross-platform filename and relative path sanitization (Zip-Slip & Windows safety).

use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors returned when an incoming relative path is unsafe or invalid.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SanitizeError {
    #[error("File path is empty.")]
    Empty,
    #[error("File path contains a null byte.")]
    NullByte,
    #[error("Absolute paths are not allowed.")]
    AbsolutePath,
    #[error("Parent directory traversal ('..') is not allowed.")]
    PathTraversal,
    #[error("Drive-letter or UNC paths are not allowed.")]
    DrivePrefix,
}

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

fn is_windows_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let upper = stem.to_ascii_uppercase();
    WINDOWS_RESERVED_NAMES.contains(&upper.as_str())
}

/// Sanitizes a single filename component while preserving Unicode and emoji.
pub fn sanitize_filename(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let is_bad = matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            || (ch as u32) < 0x20;
        if is_bad {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    // Windows strips trailing dots and spaces silently, risking collisions.
    let trimmed = cleaned.trim_end_matches(['.', ' ']);
    let base = if trimmed.is_empty() {
        "file"
    } else {
        trimmed
    };

    if is_reserved_windows_name(base) {
        format!("_{base}")
    } else {
        base.to_owned()
    }
}

/// Validates and normalizes an incoming relative path to forward-slash segments.
/// Rejects path traversal, absolute paths, UNC/drive prefixes, and null bytes.
pub fn sanitize_relative_path(raw: &str) -> Result<String, SanitizeError> {
    if raw.is_empty() {
        return Err(SanitizeError::Empty);
    }
    if raw.contains('\0') {
        return Err(SanitizeError::NullByte);
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(SanitizeError::AbsolutePath);
    }
    if is_windows_drive_prefix(raw) {
        return Err(SanitizeError::DrivePrefix);
    }

    let mut segments = Vec::new();
    for part in raw.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(SanitizeError::PathTraversal);
        }
        if is_windows_drive_prefix(part) {
            return Err(SanitizeError::DrivePrefix);
        }
        segments.push(sanitize_filename(part));
    }

    if segments.is_empty() {
        return Err(SanitizeError::Empty);
    }

    Ok(segments.join("/"))
}

/// Computes an auto-renamed sibling path, e.g. `photo.jpg` -> `photo (1).jpg`
/// or `backup.tar.gz` -> `backup (1).tar.gz`.
pub fn resolve_conflict_path(target: &Path, suffix_index: u32) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new(""));
    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");

    let (stem, ext) = split_double_extension(file_name);
    let new_name = if ext.is_empty() {
        format!("{stem} ({suffix_index})")
    } else {
        format!("{stem} ({suffix_index}).{ext}")
    };
    parent.join(new_name)
}

fn split_double_extension(file_name: &str) -> (&str, &str) {
    let lower = file_name.to_ascii_lowercase();
    for compound in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] {
        if lower.ends_with(compound) && file_name.len() > compound.len() {
            let split = file_name.len() - compound.len();
            return (&file_name[..split], &file_name[split + 1..]);
        }
    }
    match file_name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, ext),
        _ => (file_name, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_and_unicode_paths() {
        assert_eq!(sanitize_relative_path("photo.jpg").unwrap(), "photo.jpg");
        assert_eq!(
            sanitize_relative_path("Trips/2026/beach 🏖️.png").unwrap(),
            "Trips/2026/beach 🏖️.png"
        );
        assert_eq!(
            sanitize_relative_path("folder\\nested\\doc.pdf").unwrap(),
            "folder/nested/doc.pdf"
        );
    }

    #[test]
    fn blocks_traversal_and_absolute_paths() {
        assert_eq!(sanitize_relative_path("../secret"), Err(SanitizeError::PathTraversal));
        assert_eq!(sanitize_relative_path("a/../../b"), Err(SanitizeError::PathTraversal));
        assert_eq!(sanitize_relative_path("/etc/passwd"), Err(SanitizeError::AbsolutePath));
        assert_eq!(sanitize_relative_path("\\\\server\\share\\x"), Err(SanitizeError::AbsolutePath));
        assert_eq!(sanitize_relative_path("C:\\Windows\\win.ini"), Err(SanitizeError::DrivePrefix));
        assert_eq!(sanitize_relative_path("bad\0name"), Err(SanitizeError::NullByte));
    }

    #[test]
    fn sanitizes_windows_reserved_and_trailing_chars() {
        assert_eq!(sanitize_relative_path("CON").unwrap(), "_CON");
        assert_eq!(sanitize_relative_path("aux.txt").unwrap(), "_aux.txt");
        assert_eq!(sanitize_relative_path("lpt1.tar.gz").unwrap(), "_lpt1.tar.gz");
        assert_eq!(sanitize_relative_path("file:name?.txt ").unwrap(), "file_name_.txt");
        assert_eq!(sanitize_relative_path("trailing...").unwrap(), "trailing");
        assert_eq!(sanitize_relative_path("...").unwrap(), "file");
    }

    #[test]
    fn conflict_rename_handles_compound_and_dotfiles() {
        assert_eq!(
            resolve_conflict_path(Path::new("dir/photo.jpg"), 1),
            PathBuf::from("dir/photo (1).jpg")
        );
        assert_eq!(
            resolve_conflict_path(Path::new("dir/backup.tar.gz"), 2),
            PathBuf::from("dir/backup (2).tar.gz")
        );
        assert_eq!(
            resolve_conflict_path(Path::new(".gitignore"), 1),
            PathBuf::from(".gitignore (1)")
        );
    }
}
