//! Resumable HTTPS-only desktop auto-updater backed by GitHub Releases (`desktop-latest`).
//!
//! Mirrors the Android `UpdateChecker` workflow: downloads into `config_dir()/updates/`,
//! verifies SHA-256 before launching the installer, and preserves the verified file so
//! switching views or restarting never forces a re-download.

use crate::config::config_dir;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

pub const DESKTOP_UPDATE_URL: &str =
    "https://github.com/Crimson-nik/Quick-transfer/releases/download/desktop-latest/desktop-update.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopUpdateManifest {
    pub build_number: u64,
    pub version_name: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub windows_name: String,
    #[serde(default)]
    pub windows_url: String,
    #[serde(default)]
    pub windows_sha256: String,
    #[serde(default)]
    pub linux_name: String,
    #[serde(default)]
    pub linux_url: String,
    #[serde(default)]
    pub linux_sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesktopUpdateStatus {
    pub current_version: String,
    pub current_build: u64,
    pub update_available: bool,
    pub ready_to_install: bool,
    pub manifest: Option<DesktopUpdateManifest>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
struct UpdateProgressPayload {
    progress: f32,
    bytes_done: u64,
    total_bytes: u64,
    done: bool,
}

pub fn current_build_number() -> u64 {
    option_env!("QT_BUILD_NUM")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0)
}

fn updates_dir() -> PathBuf {
    let dir = config_dir().join("updates");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn pending_meta_path() -> PathBuf {
    updates_dir().join("pending.json")
}

fn platform_asset(m: &DesktopUpdateManifest) -> Result<(&str, &str, &str), String> {
    #[cfg(windows)]
    {
        if m.windows_url.is_empty() {
            return Err("No Windows installer listed in desktop-update.json.".into());
        }
        Ok((&m.windows_name, &m.windows_url, &m.windows_sha256))
    }
    #[cfg(not(windows))]
    {
        if m.linux_url.is_empty() {
            return Err("No Linux installer listed in desktop-update.json.".into());
        }
        Ok((&m.linux_name, &m.linux_url, &m.linux_sha256))
    }
}

fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<bool, String> {
    if expected_hex.trim().is_empty() {
        return Ok(true);
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual = hex::encode(hasher.finalize());
    Ok(actual.eq_ignore_ascii_case(expected_hex.trim()))
}

fn safe_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "QuickTransfer-Setup.exe".to_owned()
    } else {
        cleaned
    }
}

fn load_ready_manifest() -> Option<(DesktopUpdateManifest, PathBuf)> {
    let raw = std::fs::read_to_string(pending_meta_path()).ok()?;
    let m: DesktopUpdateManifest = serde_json::from_str(&raw).ok()?;
    let cur = current_build_number();
    if cur > 0 && cur >= m.build_number {
        let _ = std::fs::remove_file(pending_meta_path());
        return None;
    }
    let (name, _url, sha) = platform_asset(&m).ok()?;
    let file = updates_dir().join(safe_filename(name));
    if !file.is_file() {
        return None;
    }
    if verify_file_sha256(&file, sha).ok() != Some(true) {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    Some((m, file))
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

pub async fn check_for_update() -> DesktopUpdateStatus {
    let current_version = env!("CARGO_PKG_VERSION").to_owned();
    let current_build = current_build_number();
    let ready = load_ready_manifest();

    let client = match http_client() {
        Ok(c) => c,
        Err(e) => {
            return DesktopUpdateStatus {
                current_version,
                current_build,
                update_available: ready.is_some(),
                ready_to_install: ready.is_some(),
                manifest: ready.map(|(m, _)| m),
                message: format!("Network client error: {e}"),
            };
        }
    };

    let resp = client
        .get(DESKTOP_UPDATE_URL)
        .header("Accept", "application/json")
        .header("Cache-Control", "no-cache")
        .send()
        .await;

    let body = match resp {
        Ok(r) if r.status().is_success() => match r.text().await {
            Ok(t) => t,
            Err(e) => {
                return DesktopUpdateStatus {
                    current_version,
                    current_build,
                    update_available: ready.is_some(),
                    ready_to_install: ready.is_some(),
                    manifest: ready.map(|(m, _)| m),
                    message: format!("Could not read update feed: {e}"),
                };
            }
        },
        Ok(r) => {
            let code = r.status().as_u16();
            return DesktopUpdateStatus {
                current_version,
                current_build,
                update_available: ready.is_some(),
                ready_to_install: ready.is_some(),
                manifest: ready.map(|(m, _)| m),
                message: if code == 404 {
                    "No desktop update manifest published yet.".to_owned()
                } else {
                    format!("Update server returned HTTP {code}.")
                },
            };
        }
        Err(e) => {
            return DesktopUpdateStatus {
                current_version,
                current_build,
                update_available: ready.is_some(),
                ready_to_install: ready.is_some(),
                manifest: ready.map(|(m, _)| m),
                message: format!("Offline or unreachable: {e}"),
            };
        }
    };

    let manifest: DesktopUpdateManifest = match serde_json::from_str(&body) {
        Ok(m) => m,
        Err(e) => {
            return DesktopUpdateStatus {
                current_version,
                current_build,
                update_available: false,
                ready_to_install: false,
                manifest: None,
                message: format!("Invalid update manifest: {e}"),
            };
        }
    };

    let Ok((_name, url, _sha)) = platform_asset(&manifest) else {
        return DesktopUpdateStatus {
            current_version,
            current_build,
            update_available: false,
            ready_to_install: false,
            manifest: None,
            message: "No installer available for this platform.".to_owned(),
        };
    };
    if !url.starts_with("https://") {
        return DesktopUpdateStatus {
            current_version,
            current_build,
            update_available: false,
            ready_to_install: false,
            manifest: None,
            message: "Rejected insecure non-HTTPS update URL.".to_owned(),
        };
    }

    let newer = manifest.build_number > current_build;
    if !newer {
        let _ = std::fs::remove_file(pending_meta_path());
        return DesktopUpdateStatus {
            current_version: current_version.clone(),
            current_build,
            update_available: false,
            ready_to_install: false,
            manifest: None,
            message: format!("You're on the latest version (v{current_version}, build {current_build})."),
        };
    }

    let is_ready = ready
        .as_ref()
        .is_some_and(|(m, _)| m.build_number == manifest.build_number);
    DesktopUpdateStatus {
        current_version,
        current_build,
        update_available: true,
        ready_to_install: is_ready,
        message: if is_ready {
            format!("v{} ready to install!", manifest.version_name)
        } else {
            format!("Update available: v{} (build {})", manifest.version_name, manifest.build_number)
        },
        manifest: Some(manifest),
    }
}

pub fn cached_status() -> DesktopUpdateStatus {
    let current_version = env!("CARGO_PKG_VERSION").to_owned();
    let current_build = current_build_number();
    if let Some((m, _)) = load_ready_manifest() {
        return DesktopUpdateStatus {
            current_version,
            current_build,
            update_available: true,
            ready_to_install: true,
            message: format!("v{} downloaded & verified — ready to install!", m.version_name),
            manifest: Some(m),
        };
    }
    DesktopUpdateStatus {
        current_version: current_version.clone(),
        current_build,
        update_available: false,
        ready_to_install: false,
        manifest: None,
        message: format!("v{current_version} (build {current_build})"),
    }
}

pub async fn download_and_verify(
    app: &AppHandle,
    manifest: &DesktopUpdateManifest,
) -> Result<String, String> {
    let (raw_name, url, sha) = platform_asset(manifest)?;
    if !url.starts_with("https://") {
        return Err("Rejected insecure non-HTTPS installer URL.".into());
    }
    let fname = safe_filename(raw_name);
    let final_path = updates_dir().join(&fname);
    let part_path = updates_dir().join(format!("{fname}.part"));

    if final_path.is_file() && verify_file_sha256(&final_path, sha)? {
        let _ = std::fs::write(
            pending_meta_path(),
            serde_json::to_string_pretty(manifest).unwrap_or_default(),
        );
        return Ok(final_path.to_string_lossy().to_string());
    }

    let mut offset = std::fs::metadata(&part_path)
        .map(|m| m.len())
        .unwrap_or(0);
    let client = http_client()?;
    let mut req = client.get(url);
    if offset > 0 {
        req = req.header("Range", format!("bytes={offset}-"));
    }
    let resp = req.send().await.map_err(|e| format!("Download failed: {e}"))?;
    let status = resp.status();
    let resumed = status == reqwest::StatusCode::PARTIAL_CONTENT && offset > 0;
    if !resumed && !status.is_success() {
        if status.as_u16() == 416 {
            let _ = std::fs::remove_file(&part_path);
        }
        return Err(format!("Download failed (HTTP {}).", status.as_u16()));
    }
    if !resumed {
        offset = 0;
    }

    let total = resp
        .content_length()
        .map(|rem| offset + rem)
        .unwrap_or(0);
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(resumed)
        .truncate(!resumed)
        .open(&part_path)
        .await
        .map_err(|e| e.to_string())?;

    let mut done = offset;
    let mut stream = resp.bytes_stream();
    let mut last_pct: i32 = -1;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Download interrupted: {e}"))?;
        file.write_all(&bytes).await.map_err(|e| e.to_string())?;
        done += bytes.len() as u64;
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pct = (frac * 100.0) as i32;
        if pct != last_pct {
            last_pct = pct;
            let _ = app.emit(
                "qt-update-progress",
                UpdateProgressPayload {
                    progress: frac,
                    bytes_done: done,
                    total_bytes: total,
                    done: false,
                },
            );
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    if !verify_file_sha256(&part_path, sha)? {
        let _ = std::fs::remove_file(&part_path);
        return Err("Installer failed SHA-256 verification. Please retry.".into());
    }

    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }
    std::fs::rename(&part_path, &final_path).map_err(|e| e.to_string())?;
    let _ = std::fs::write(
        pending_meta_path(),
        serde_json::to_string_pretty(manifest).unwrap_or_default(),
    );
    let _ = app.emit(
        "qt-update-progress",
        UpdateProgressPayload {
            progress: 1.0,
            bytes_done: done,
            total_bytes: total.max(done),
            done: true,
        },
    );
    Ok(final_path.to_string_lossy().to_string())
}

pub fn launch_cached_installer() -> Result<String, String> {
    let Some((m, path)) = load_ready_manifest() else {
        return Err("No downloaded update ready yet.".into());
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Stdio;
        let escaped = path.to_string_lossy().replace('"', "");
        std::process::Command::new(r"C:\Windows\System32\rundll32.exe")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .raw_arg(format!("url.dll,FileProtocolHandler \"{escaped}\""))
            .spawn()
            .map_err(|e| format!("Could not launch installer: {e}"))?;
        Ok(format!("Launched installer for v{}.", m.version_name))
    }
    #[cfg(not(windows))]
    {
        let parent = path.parent().unwrap_or(&path);
        open::that_detached(parent).map_err(|e| format!("Could not open folder: {e}"))?;
        Ok(format!("Opened installer folder for v{}.", m.version_name))
    }
}
