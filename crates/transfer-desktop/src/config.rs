//! Persistent desktop configuration and guaranteed-writable directory resolution.
//!
//! Directory probes are cached via `OnceLock` so `.qt_write_probe` runs at most once per launch.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use transfer_protocol::ConflictPolicy;

#[derive(Debug, Clone)]
pub struct DesktopConfig {
    pub theme: String,
    pub theme_material: String,
    pub theme_palette: String,
    pub particle_count: u32,
    pub conflict_policy: String,
    pub vault_root: Option<PathBuf>,
    pub onboarding_done: bool,
    pub auto_accept: bool,
    pub keep_awake: bool,
    pub close_to_tray: bool,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_owned(),
            theme_material: "solid".to_owned(),
            theme_palette: "midnight".to_owned(),
            particle_count: 6000,
            conflict_policy: "auto_rename".to_owned(),
            vault_root: None,
            onboarding_done: false,
            auto_accept: true,
            keep_awake: true,
            close_to_tray: true,
        }
    }
}

static CONFIG_DIR: OnceLock<PathBuf> = OnceLock::new();
static WEBVIEW_DIR: OnceLock<PathBuf> = OnceLock::new();

fn is_dir_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".qt_write_probe");
    match std::fs::write(&probe, b"ok") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn resolve_writable_dir(candidates: Vec<PathBuf>) -> PathBuf {
    for candidate in &candidates {
        if is_dir_writable(candidate) {
            return candidate.clone();
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(std::env::temp_dir)
}

/// Returns the cached writable WebView2 data directory (avoids `os error 5` if `%LOCALAPPDATA%` is restricted).
pub fn webview_data_dir() -> PathBuf {
    WEBVIEW_DIR
        .get_or_init(|| {
            let mut candidates = Vec::new();
            #[cfg(windows)]
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                candidates.push(PathBuf::from(local).join("app.quicktransfer.desktop"));
            }
            #[cfg(not(windows))]
            if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
                candidates.push(PathBuf::from(xdg).join("app.quicktransfer.desktop"));
            } else if let Some(home) = std::env::var_os("HOME") {
                candidates.push(
                    PathBuf::from(home)
                        .join(".local")
                        .join("share")
                        .join("app.quicktransfer.desktop"),
                );
            }
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("QuickTransfer_WebView"));
                }
            }
            candidates.push(std::env::temp_dir().join("QuickTransfer_WebView"));
            resolve_writable_dir(candidates)
        })
        .clone()
}

/// Returns the cached writable configuration directory (holds `desktop_config.txt` and `themes/`).
pub fn config_dir() -> &'static Path {
    CONFIG_DIR
        .get_or_init(|| {
            let mut candidates = Vec::new();
            #[cfg(windows)]
            if let Some(appdata) = std::env::var_os("APPDATA") {
                candidates.push(PathBuf::from(appdata).join("QuickTransfer"));
            }
            #[cfg(not(windows))]
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
                candidates.push(PathBuf::from(xdg).join("QuickTransfer"));
            } else if let Some(home) = std::env::var_os("HOME") {
                candidates.push(PathBuf::from(home).join(".config").join("QuickTransfer"));
            }
            if let Ok(exe) = std::env::current_exe() {
                if let Some(dir) = exe.parent() {
                    candidates.push(dir.join("QuickTransfer_Config"));
                }
            }
            candidates.push(std::env::temp_dir().join("QuickTransfer_Config"));
            resolve_writable_dir(candidates)
        })
        .as_path()
}

pub fn config_file_path() -> PathBuf {
    config_dir().join("desktop_config.txt")
}

pub fn load_config() -> DesktopConfig {
    let mut cfg = DesktopConfig::default();
    let Ok(raw) = std::fs::read_to_string(config_file_path()) else {
        return cfg;
    };
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim();
        match k.trim() {
            "theme" if val == "light" || val == "dark" => cfg.theme = val.to_owned(),
            "theme_material" if matches!(val, "solid" | "mica" | "frosted" | "rays") => {
                cfg.theme_material = val.to_owned();
            }
            "theme_palette" if !val.is_empty() => cfg.theme_palette = val.to_owned(),
            "particle_count" => {
                if let Ok(n) = val.parse::<u32>() {
                    cfg.particle_count = n.min(16_500);
                }
            }
            "conflict_policy" if matches!(val, "auto_rename" | "skip" | "overwrite") => {
                cfg.conflict_policy = val.to_owned();
            }
            "vault" if !val.is_empty() => cfg.vault_root = Some(PathBuf::from(val)),
            "onboarding_done" => cfg.onboarding_done = val == "true" || val == "1",
            "auto_accept" => cfg.auto_accept = val != "false" && val != "0",
            "keep_awake" => cfg.keep_awake = val != "false" && val != "0",
            "close_to_tray" => cfg.close_to_tray = val != "false" && val != "0",
            _ => {}
        }
    }
    cfg
}

pub fn save_config(cfg: &DesktopConfig) {
    let path = config_file_path();
    let mut out = format!(
        "theme={}\ntheme_material={}\ntheme_palette={}\nparticle_count={}\nconflict_policy={}\nonboarding_done={}\nauto_accept={}\nkeep_awake={}\nclose_to_tray={}\n",
        cfg.theme,
        cfg.theme_material,
        cfg.theme_palette,
        cfg.particle_count,
        cfg.conflict_policy,
        cfg.onboarding_done,
        cfg.auto_accept,
        cfg.keep_awake,
        cfg.close_to_tray
    );
    if let Some(vault) = &cfg.vault_root {
        out.push_str(&format!("vault={}\n", vault.display()));
    }
    let _ = std::fs::write(path, out);
}

pub fn parse_conflict_policy(raw: &str) -> ConflictPolicy {
    match raw {
        "skip" => ConflictPolicy::Skip,
        "overwrite" => ConflictPolicy::Overwrite,
        _ => ConflictPolicy::AutoRename,
    }
}

pub fn host_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "QuickTransfer PC".to_owned())
}
