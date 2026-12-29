//! Cross-platform All-Drives File Manager & Vault category breakdown commands.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct DriveInfo {
    pub name: String,
    pub label: String,
    pub root: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuickPlace {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirEntryItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub ext: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct StorageBreakdown {
    pub videos: u64,
    pub images: u64,
    pub documents: u64,
    pub other: u64,
    pub total_scanned: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirListing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<DirEntryItem>,
    pub breakdown: StorageBreakdown,
}

pub fn categorize(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "folder";
    }
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" => "video",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "heif" | "svg" => "image",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"
        | "json" | "xml" | "rs" | "kt" | "js" | "jsx" | "ts" | "tsx" | "py" | "toml" => {
            "document"
        }
        _ => "other",
    }
}

pub fn list_system_drives() -> Vec<DriveInfo> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "Get-CimInstance Win32_LogicalDisk | Select-Object DeviceID,VolumeName,Size,FreeSpace,DriveType | ConvertTo-Json -Compress";
        if let Ok(output) = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-Command", script])
            .output()
        {
            if let Ok(raw) = String::from_utf8(output.stdout) {
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                        let items = match val {
                            serde_json::Value::Array(arr) => arr,
                            single => vec![single],
                        };
                        let mut drives = Vec::new();
                        for item in items {
                            let Some(id) = item.get("DeviceID").and_then(|v| v.as_str()) else {
                                continue;
                            };
                            let root = format!("{id}\\");
                            let label = item
                                .get("VolumeName")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_owned();
                            let total = item.get("Size").and_then(|v| v.as_u64()).unwrap_or(0);
                            let free = item.get("FreeSpace").and_then(|v| v.as_u64()).unwrap_or(0);
                            let dtype = item.get("DriveType").and_then(|v| v.as_u64()).unwrap_or(3);
                            let kind = match dtype {
                                2 => "Removable",
                                4 => "Network",
                                5 => "Optical",
                                _ => "Local Disk",
                            }
                            .to_owned();
                            if total > 0 || Path::new(&root).exists() {
                                drives.push(DriveInfo {
                                    name: id.to_owned(),
                                    label: if label.is_empty() {
                                        kind.clone()
                                    } else {
                                        label
                                    },
                                    root,
                                    total_bytes: total,
                                    free_bytes: free,
                                    kind,
                                });
                            }
                        }
                        if !drives.is_empty() {
                            return drives;
                        }
                    }
                }
            }
        }

        let mut drives = Vec::new();
        for letter in b'A'..=b'Z' {
            let root = format!("{}:\\", letter as char);
            let p = Path::new(&root);
            if p.exists() {
                let free = fs2::available_space(p).unwrap_or(0);
                let total = fs2::total_space(p).unwrap_or(free);
                drives.push(DriveInfo {
                    name: format!("{}:", letter as char),
                    label: "Local Disk".to_owned(),
                    root,
                    total_bytes: total,
                    free_bytes: free,
                    kind: "Local Disk".to_owned(),
                });
            }
        }
        drives
    }

    #[cfg(not(windows))]
    {
        let mut drives = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
            for line in mounts.lines() {
                let mut parts = line.split_whitespace();
                let (Some(_dev), Some(mount), Some(fstype)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    continue;
                };
                let interesting = matches!(
                    fstype,
                    "ext4" | "ext3" | "btrfs" | "xfs" | "f2fs" | "ntfs" | "ntfs3" | "vfat" | "exfat" | "fuseblk" | "apfs"
                );
                let is_user_mount = mount == "/"
                    || mount == "/home"
                    || mount.starts_with("/mnt/")
                    || mount.starts_with("/media/")
                    || mount.starts_with("/run/media/");
                if (interesting || is_user_mount) && seen.insert(mount.to_owned()) {
                    let p = Path::new(mount);
                    let total = fs2::total_space(p).unwrap_or(0);
                    if total == 0 {
                        continue;
                    }
                    let free = fs2::available_space(p).unwrap_or(0);
                    let name = if mount == "/" {
                        "Root /".to_owned()
                    } else {
                        p.file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| mount.to_owned())
                    };
                    drives.push(DriveInfo {
                        name,
                        label: fstype.to_owned(),
                        root: mount.to_owned(),
                        total_bytes: total,
                        free_bytes: free,
                        kind: fstype.to_owned(),
                    });
                }
            }
        }
        if drives.is_empty() {
            let p = Path::new("/");
            drives.push(DriveInfo {
                name: "Root /".to_owned(),
                label: "System".to_owned(),
                root: "/".to_owned(),
                total_bytes: fs2::total_space(p).unwrap_or(0),
                free_bytes: fs2::available_space(p).unwrap_or(0),
                kind: "System".to_owned(),
            });
        }
        drives
    }
}

pub fn list_quick_places(vault_root: Option<&Path>) -> Vec<QuickPlace> {
    let mut places = Vec::new();
    if let Some(vault) = vault_root {
        places.push(QuickPlace {
            label: "Vault".to_owned(),
            path: vault.to_string_lossy().to_string(),
        });
    }
    let add = |list: &mut Vec<QuickPlace>, label: &str, opt: Option<PathBuf>| {
        if let Some(p) = opt {
            if p.exists() {
                list.push(QuickPlace {
                    label: label.to_owned(),
                    path: p.to_string_lossy().to_string(),
                });
            }
        }
    };
    add(&mut places, "Home", dirs::home_dir());
    add(&mut places, "Downloads", dirs::download_dir());
    add(&mut places, "Desktop", dirs::desktop_dir());
    add(&mut places, "Documents", dirs::document_dir());
    add(&mut places, "Pictures", dirs::picture_dir());
    add(&mut places, "Videos", dirs::video_dir());
    add(&mut places, "Music", dirs::audio_dir());
    places
}

pub fn list_directory(path: &str, show_hidden: bool) -> Result<DirListing, String> {
    let dir = Path::new(path);
    let reader = std::fs::read_dir(dir).map_err(|e| format!("Cannot open '{path}': {e}"))?;
    let mut entries = Vec::new();
    let mut breakdown = StorageBreakdown::default();

    for entry in reader.flatten().take(1_500) {
        let name = entry.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let p = entry.path();
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size_bytes = if is_dir {
            0
        } else {
            meta.as_ref().map_or(0, |m| m.len())
        };
        let modified_secs = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let ext = if is_dir {
            String::new()
        } else {
            name.rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default()
        };
        let cat = categorize(&name, is_dir);
        if !is_dir {
            breakdown.total_scanned = breakdown.total_scanned.saturating_add(size_bytes);
            match cat {
                "video" => breakdown.videos = breakdown.videos.saturating_add(size_bytes),
                "image" => breakdown.images = breakdown.images.saturating_add(size_bytes),
                "document" => breakdown.documents = breakdown.documents.saturating_add(size_bytes),
                _ => breakdown.other = breakdown.other.saturating_add(size_bytes),
            }
        }
        entries.push(DirEntryItem {
            name,
            path: p.to_string_lossy().to_string(),
            is_dir,
            size_bytes,
            modified_secs,
            ext,
            category: cat.to_owned(),
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    Ok(DirListing {
        path: dir.to_string_lossy().to_string(),
        parent: dir.parent().map(|p| p.to_string_lossy().to_string()),
        entries,
        breakdown,
    })
}

pub fn scan_vault_breakdown(vault_root: &Path) -> StorageBreakdown {
    let mut out = StorageBreakdown::default();
    let mut stack = vec![
        vault_root.join("Images"),
        vault_root.join("Videos"),
        vault_root.join("Documents"),
        vault_root.join("Audio"),
        vault_root.join("Archives"),
        vault_root.join("Apps"),
        vault_root.join("Other"),
        vault_root.join("media"),
    ];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 4_000 {
                return out;
            }
            let p = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                stack.push(p);
            } else {
                let len = meta.len();
                out.total_scanned = out.total_scanned.saturating_add(len);
                match categorize(&entry.file_name().to_string_lossy(), false) {
                    "video" => out.videos = out.videos.saturating_add(len),
                    "image" => out.images = out.images.saturating_add(len),
                    "document" => out.documents = out.documents.saturating_add(len),
                    _ => out.other = out.other.saturating_add(len),
                }
            }
        }
    }
    out
}

fn validate_single_segment(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err("Enter a valid name.".to_owned());
    }
    if trimmed.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("Name cannot contain / \\ : * ? \" < > |".to_owned());
    }
    let sanitized = transfer_protocol::sanitize_filename(trimmed);
    if sanitized != trimmed {
        return Err(format!("Reserved or invalid OS name. Try '{sanitized}'."));
    }
    Ok(sanitized)
}

pub fn create_folder(parent: &str, name: &str) -> Result<String, String> {
    let safe = validate_single_segment(name)?;
    let target = Path::new(parent).join(safe);
    if target.exists() {
        return Err("A file or folder with that name already exists.".to_owned());
    }
    std::fs::create_dir_all(&target).map_err(|e| format!("Could not create folder: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

pub fn rename_entry(path: &str, new_name: &str) -> Result<String, String> {
    let safe = validate_single_segment(new_name)?;
    let src = Path::new(path);
    if !src.exists() {
        return Err("Item no longer exists.".to_owned());
    }
    let Some(parent) = src.parent() else {
        return Err("Cannot rename a drive root.".to_owned());
    };
    let dest = parent.join(safe);
    if dest.exists() {
        return Err("Another item already has that name.".to_owned());
    }
    std::fs::rename(src, &dest).map_err(|e| format!("Could not rename item: {e}"))?;
    Ok(dest.to_string_lossy().to_string())
}

pub fn delete_entry(path: &str) -> Result<(), String> {
    let target = Path::new(path);
    if !target.exists() {
        return Err("Item no longer exists.".to_owned());
    }
    if target.parent().is_none() {
        return Err("Refusing to delete a drive root.".to_owned());
    }
    if target.is_dir() {
        std::fs::remove_dir_all(target).map_err(|e| format!("Could not delete folder: {e}"))
    } else {
        std::fs::remove_file(target).map_err(|e| format!("Could not delete file: {e}"))
    }
}
