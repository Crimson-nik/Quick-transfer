//! Fast iterative pure-Rust file search for Android (and desktop/tests).
//!
//! Avoids deep recursion stacks, skips inaccessible Android scoped dirs (`Android/data`,
//! `Android/obb`) and hidden dot-entries, ranks exact/prefix/substring matches, and caps
//! visited directories so search stays responsive even on large 128–512 GB phones.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use transfer_core::category_folder;

const MAX_VISITED_DIRS: usize = 12_000;
const MAX_DEPTH: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchEntry {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_secs: u64,
    pub category: String,
    pub parent_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResponse {
    pub elapsed_ms: u64,
    pub scanned_dirs: usize,
    pub truncated: bool,
    pub entries: Vec<SearchEntry>,
}

fn should_skip_dir(path: &Path, name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    let lowered = name.to_ascii_lowercase();
    if matches!(
        lowered.as_str(),
        "lost+found" | ".thumbnails" | ".trash" | "cache" | "code_cache"
    ) {
        return true;
    }
    // Scoped Android app-private trees reject directory listing on Android 11+.
    if lowered == "data" || lowered == "obb" {
        if let Some(parent) = path.parent().and_then(|p| p.file_name()) {
            if parent.to_string_lossy().eq_ignore_ascii_case("android") {
                return true;
            }
        }
    }
    false
}

fn match_rank(name_lower: &str, query_lower: &str) -> Option<u8> {
    if query_lower.is_empty() {
        return Some(3);
    }
    if name_lower == query_lower {
        Some(0)
    } else if name_lower.starts_with(query_lower) {
        Some(1)
    } else if name_lower.contains(query_lower) {
        Some(2)
    } else {
        None
    }
}

fn matches_category(cat: &str, filter_lower: &str) -> bool {
    if filter_lower.is_empty() || filter_lower == "all" {
        return true;
    }
    match filter_lower {
        "images" => cat.eq_ignore_ascii_case("Images"),
        "videos" => cat.eq_ignore_ascii_case("Videos"),
        "audio" => cat.eq_ignore_ascii_case("Audio"),
        "documents" => cat.eq_ignore_ascii_case("Documents"),
        "archives" => cat.eq_ignore_ascii_case("Archives"),
        "apps" | "apks" => cat.eq_ignore_ascii_case("Apps"),
        _ => cat.eq_ignore_ascii_case(filter_lower),
    }
}

/// Performs a bounded iterative DFS search rooted at `root`.
pub fn search_files(
    root: &Path,
    query: &str,
    max_results: usize,
    category_filter: &str,
) -> SearchResponse {
    let start = std::time::Instant::now();
    let q_lower = query.trim().to_ascii_lowercase();
    let filter_lower = category_filter.trim().to_ascii_lowercase();
    let limit = max_results.clamp(1, 300);

    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut visited = 0usize;
    let mut truncated = false;
    let mut scored: Vec<(u8, bool, SearchEntry)> = Vec::new();

    while let Some((dir, depth)) = stack.pop() {
        if visited >= MAX_VISITED_DIRS {
            truncated = true;
            break;
        }
        visited += 1;

        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        let parent_str = dir.to_string_lossy().to_string();

        for item in read_dir.flatten() {
            let file_name = item.file_name();
            let name = file_name.to_string_lossy();
            if name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            let is_dir = file_type.is_dir();

            if is_dir && should_skip_dir(&path, &name) {
                continue;
            }

            let name_lower = name.to_ascii_lowercase();
            let category = if is_dir {
                "Folder".to_owned()
            } else {
                category_folder(&name).to_owned()
            };

            let cat_ok = if is_dir {
                filter_lower.is_empty() || filter_lower == "all"
            } else {
                matches_category(&category, &filter_lower)
            };

            if cat_ok {
                if let Some(rank) = match_rank(&name_lower, &q_lower) {
                    let meta = item.metadata().ok();
                    let size = if is_dir {
                        0
                    } else {
                        meta.as_ref().map(|m| m.len()).unwrap_or(0)
                    };
                    let modified_secs = meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);

                    scored.push((
                        rank,
                        is_dir,
                        SearchEntry {
                            path: path.to_string_lossy().to_string(),
                            name: name.to_string(),
                            is_dir,
                            size,
                            modified_secs,
                            category,
                            parent_path: parent_str.clone(),
                        },
                    ));

                    // Early-stop safety cap when gathering matches for very broad queries
                    if q_lower.is_empty() && scored.len() >= limit * 4 {
                        truncated = true;
                        break;
                    }
                    if scored.len() >= limit * 10 {
                        truncated = true;
                        break;
                    }
                }
            }

            if is_dir && depth < MAX_DEPTH {
                stack.push((path, depth + 1));
            }
        }
        if truncated && scored.len() >= limit * 4 {
            break;
        }
    }

    scored.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.2.modified_secs.cmp(&a.2.modified_secs))
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.name.to_ascii_lowercase().cmp(&b.2.name.to_ascii_lowercase()))
    });

    if scored.len() > limit {
        truncated = true;
        scored.truncate(limit);
    }

    SearchResponse {
        elapsed_ms: start.elapsed().as_millis() as u64,
        scanned_dirs: visited,
        truncated,
        entries: scored.into_iter().map(|(_, _, e)| e).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_dir() -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("qt_fs_search_test_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(path: &Path, content: &[u8]) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        let mut f = File::create(path).unwrap();
        f.write_all(content).unwrap();
    }

    #[test]
    fn ranks_exact_prefix_and_contains_and_skips_hidden() {
        let root = temp_dir();
        write_file(&root.join("report"), b"exact");
        write_file(&root.join("report_2026.pdf"), b"prefix");
        write_file(&root.join("sub").join("my_report.pdf"), b"contains");
        write_file(&root.join(".hidden_report.txt"), b"skip");
        write_file(&root.join("Android").join("data").join("report.txt"), b"skip");

        let res = search_files(&root, "report", 20, "all");
        let names: Vec<&str> = res.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["report", "report_2026.pdf", "my_report.pdf"]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn filters_by_category_case_insensitively() {
        let root = temp_dir();
        write_file(&root.join("notes.pdf"), b"doc");
        write_file(&root.join("photo.JPG"), b"img");
        write_file(&root.join("clip.mp4"), b"vid");

        let imgs = search_files(&root, "", 20, "images");
        assert_eq!(imgs.entries.len(), 1);
        assert_eq!(imgs.entries[0].name, "photo.JPG");
        assert_eq!(imgs.entries[0].category, "Images");

        let docs = search_files(&root, "notes", 20, "documents");
        assert_eq!(docs.entries.len(), 1);
        assert_eq!(docs.entries[0].name, "notes.pdf");

        let _ = fs::remove_dir_all(&root);
    }
}
