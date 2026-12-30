//! System snapshot, settings, Vault maintenance, theme folders, clipboard, and firewall commands.

use crate::config::{config_dir, host_device_name, save_config};
use crate::state::{boot_engine, format_bytes, get_engine, spawn_event_forwarder, AppSnapshot, AppState, FirewallStatus};
use crate::themes::{self, CustomThemeDef};
use crate::updater::{self, DesktopUpdateManifest, DesktopUpdateStatus};
use std::sync::Arc;
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;
use transfer_core::{short_fingerprint, DoctorReport};
use transfer_discovery::list_lan_ipv4_strings;
use transfer_protocol::DEFAULT_PORT;

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let startup_error = state.startup_error.lock().ok().and_then(|g| g.clone());
    let engine = state.engine.lock().ok().and_then(|g| g.clone());
    let app_version = env!("CARGO_PKG_VERSION").to_owned();

    let Some(engine) = engine else {
        return AppSnapshot {
            ready: false,
            app_version,
            startup_error,
            theme: cfg.theme,
            theme_material: cfg.theme_material,
            theme_palette: cfg.theme_palette,
            particle_count: cfg.particle_count,
            conflict_policy: cfg.conflict_policy,
            onboarding_done: cfg.onboarding_done,
            auto_accept: cfg.auto_accept,
            keep_awake: cfg.keep_awake,
            close_to_tray: cfg.close_to_tray,
            device_name: host_device_name(),
            device_id: String::new(),
            fingerprint: String::new(),
            port: DEFAULT_PORT,
            lan_ips: list_lan_ipv4_strings(),
            vault_root: cfg
                .vault_root
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            vault_free_bytes: 0,
            peers: Vec::new(),
            threads: Vec::new(),
        };
    };

    let (peers, threads) = engine
        .storage
        .lock()
        .map(|s| {
            (
                s.list_peers().unwrap_or_default(),
                s.list_chat_threads().unwrap_or_default(),
            )
        })
        .unwrap_or_default();

    AppSnapshot {
        ready: true,
        app_version,
        startup_error: None,
        theme: cfg.theme,
        theme_material: cfg.theme_material,
        theme_palette: cfg.theme_palette,
        particle_count: cfg.particle_count,
        conflict_policy: cfg.conflict_policy,
        onboarding_done: cfg.onboarding_done,
        auto_accept: cfg.auto_accept,
        keep_awake: cfg.keep_awake,
        close_to_tray: cfg.close_to_tray,
        device_name: engine.identity.display_name.clone(),
        device_id: engine.identity.device_id.clone(),
        fingerprint: short_fingerprint(&engine.identity.cert_sha256),
        port: engine.bound_addr.port(),
        lan_ips: list_lan_ipv4_strings(),
        vault_root: engine.vault.root().to_string_lossy().to_string(),
        vault_free_bytes: engine.vault.available_space_bytes().unwrap_or(0),
        peers,
        threads,
    }
}

#[tauri::command]
pub fn set_theme_prefs(
    state: State<'_, AppState>,
    theme: String,
    material: String,
    palette: String,
    particle_count: u32,
) -> Result<(), String> {
    let norm_theme = if theme == "light" { "light" } else { "dark" };
    let norm_mat = match material.as_str() {
        "solid" | "mica" | "frosted" | "rays" => material.as_str(),
        _ => "solid",
    };
    let norm_pal = palette.trim();
    if let Ok(mut cfg) = state.config.lock() {
        cfg.theme = norm_theme.to_owned();
        cfg.theme_material = norm_mat.to_owned();
        if !norm_pal.is_empty() {
            cfg.theme_palette = norm_pal.to_owned();
        }
        cfg.particle_count = particle_count.min(16_500);
        save_config(&cfg);
    }
    Ok(())
}

#[tauri::command]
pub fn set_conflict_policy(state: State<'_, AppState>, policy: String) -> Result<(), String> {
    let norm = match policy.as_str() {
        "skip" | "overwrite" | "auto_rename" => policy.as_str(),
        _ => "auto_rename",
    };
    if let Ok(mut cfg) = state.config.lock() {
        cfg.conflict_policy = norm.to_owned();
        save_config(&cfg);
    }
    Ok(())
}

#[tauri::command]
pub fn set_onboarding_done(state: State<'_, AppState>, done: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.onboarding_done = done;
        save_config(&cfg);
    }
}

#[tauri::command]
pub fn set_auto_accept(state: State<'_, AppState>, enabled: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.auto_accept = enabled;
        save_config(&cfg);
    }
}

#[tauri::command]
pub fn set_keep_awake(state: State<'_, AppState>, enabled: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.keep_awake = enabled;
        save_config(&cfg);
    }
    if !enabled {
        state.keep_awake.force_release();
    }
}

#[tauri::command]
pub fn set_close_to_tray(state: State<'_, AppState>, enabled: bool) {
    if let Ok(mut cfg) = state.config.lock() {
        cfg.close_to_tray = enabled;
        save_config(&cfg);
    }
}

#[tauri::command]
pub async fn list_custom_themes() -> Vec<CustomThemeDef> {
    tokio::task::spawn_blocking(|| themes::load_custom_themes(config_dir()))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn open_themes_folder() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let dir = themes::themes_dir(config_dir());
        let display = dir.to_string_lossy().to_string();
        open::that_detached(&dir).map_err(|e| format!("Could not open themes folder: {e}"))?;
        Ok(display)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn check_firewall_blocking() -> FirewallStatus {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        // Read Windows Firewall rules directly from HKLM via reg.exe (instant, no CIM/WMI needed,
        // and works even when netsh advfirewall is unavailable or CIM is restricted).
        let reg_out = std::process::Command::new(r"C:\Windows\System32\reg.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules",
            ])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let tcp_port_tag = format!("LPort={DEFAULT_PORT}|");
        let mut has_tcp = false;
        let mut has_udp = false;
        for line in reg_out.lines() {
            if !line.contains("QuickTransfer")
                || !line.contains("Action=Allow|")
                || !line.contains("Active=TRUE|")
                || !line.contains("Dir=In|")
            {
                continue;
            }
            if line.contains(&tcp_port_tag) {
                has_tcp = true;
            }
            if line.contains("LPort=53317|") {
                has_udp = true;
            }
        }
        let mut rules_ok = has_tcp && has_udp;

        if !rules_ok {
            // Secondary fallback via NetSecurity cmdlet if registry view was restricted.
            let ps_count = std::process::Command::new("powershell")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    "@(Get-NetFirewallRule -DisplayName 'QuickTransfer*' -ErrorAction SilentlyContinue | Where-Object { $_.Enabled -eq 'True' -and $_.Action -eq 'Allow' -and $_.Direction -eq 'Inbound' }).Count",
                ])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0);
            rules_ok = ps_count >= 2;
        }

        let profile = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "(Get-NetConnectionProfile | Select-Object -First 1 -ExpandProperty NetworkCategory) -as [string]",
            ])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Any".to_owned());

        let detail = if rules_ok {
            format!("Connected — QuickTransfer App, TCP {DEFAULT_PORT}, UDP 53317, mDNS 5353 allowed ({profile} network).")
        } else if profile.eq_ignore_ascii_case("Public") {
            "Windows Firewall blocks incoming phone connections on Public / Hotspot Wi-Fi.".to_owned()
        } else {
            format!("Add firewall rules so phones can reach port {DEFAULT_PORT} ({profile} network).")
        };

        FirewallStatus {
            allowed: rules_ok,
            profile,
            detail,
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("ufw").arg("status").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("Status: active") {
                let ok = text.contains(&format!("{DEFAULT_PORT}/tcp"));
                return FirewallStatus {
                    allowed: ok,
                    profile: "ufw".to_owned(),
                    detail: if ok {
                        format!("ufw allows TCP {DEFAULT_PORT}.")
                    } else {
                        format!("Run: sudo ufw allow {DEFAULT_PORT}/tcp && sudo ufw allow 53317/udp")
                    },
                };
            }
        }
        if let Ok(out) = std::process::Command::new("firewall-cmd")
            .args(["--state"])
            .output()
        {
            if String::from_utf8_lossy(&out.stdout).trim() == "running" {
                let list = std::process::Command::new("firewall-cmd")
                    .args(["--list-ports"])
                    .output()
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                    .unwrap_or_default();
                let ok = list.contains(&format!("{DEFAULT_PORT}/tcp"));
                return FirewallStatus {
                    allowed: ok,
                    profile: "firewalld".to_owned(),
                    detail: if ok {
                        format!("firewalld allows TCP {DEFAULT_PORT}.")
                    } else {
                        format!("Run: sudo firewall-cmd --add-port={DEFAULT_PORT}/tcp --add-port=53317/udp --permanent && sudo firewall-cmd --reload")
                    },
                };
            }
        }
        FirewallStatus {
            allowed: true,
            profile: "Linux".to_owned(),
            detail: format!("No active ufw/firewalld detected (TCP {DEFAULT_PORT}, UDP 53317)."),
        }
    }
    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        FirewallStatus {
            allowed: true,
            profile: "macOS".to_owned(),
            detail: format!("Allow incoming connections when prompted (TCP {DEFAULT_PORT}, UDP 53317)."),
        }
    }
}

#[tauri::command]
pub async fn check_firewall() -> FirewallStatus {
    tokio::task::spawn_blocking(check_firewall_blocking)
        .await
        .unwrap_or_else(|_| FirewallStatus {
            allowed: false,
            profile: "Unknown".to_owned(),
            detail: "Could not query firewall state.".to_owned(),
        })
}

#[tauri::command]
pub async fn allow_firewall() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let tmp_dir = config_dir();
            let _ = std::fs::create_dir_all(tmp_dir);
            let ps_path = tmp_dir.join("qt_allow_firewall.ps1");
            let err_path = tmp_dir.join("qt_allow_firewall.err");
            let _ = std::fs::remove_file(&err_path);

            let err_escaped = err_path.to_string_lossy().replace('\'', "''");
            let exe_rule = std::env::current_exe()
                .ok()
                .map(|p| {
                    let exe_esc = p.to_string_lossy().replace('\'', "''");
                    format!(
                        "  New-NetFirewallRule -DisplayName 'QuickTransfer App' -Direction Inbound -Action Allow -Program '{exe_esc}' -Profile Any | Out-Null\n"
                    )
                })
                .unwrap_or_default();
            let script = format!(
                "$ErrorActionPreference = 'Stop'\n\
                 try {{\n\
                   Get-NetFirewallRule -DisplayName 'QuickTransfer*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule -ErrorAction SilentlyContinue\n\
                 {exe_rule}\
                   New-NetFirewallRule -DisplayName 'QuickTransfer TCP {DEFAULT_PORT}' -Direction Inbound -Action Allow -Protocol TCP -LocalPort {DEFAULT_PORT} -Profile Any | Out-Null\n\
                   New-NetFirewallRule -DisplayName 'QuickTransfer UDP 53317' -Direction Inbound -Action Allow -Protocol UDP -LocalPort 53317 -Profile Any | Out-Null\n\
                   New-NetFirewallRule -DisplayName 'QuickTransfer mDNS 5353' -Direction Inbound -Action Allow -Protocol UDP -LocalPort 5353 -Profile Any | Out-Null\n\
                   exit 0\n\
                 }} catch {{\n\
                   $_ | Out-String | Set-Content -Path '{err_escaped}' -Encoding UTF8\n\
                   exit 1\n\
                 }}\n"
            );
            std::fs::write(&ps_path, script)
                .map_err(|e| format!("Could not prepare firewall script: {e}"))?;

            // CRITICAL: quote `-File "<path>"` explicitly so spaces in folder names
            // (e.g. "Vibe-Coding Projects") are preserved when passed through Start-Process -Verb RunAs.
            let ps_arg_path = ps_path.to_string_lossy().replace('"', "");
            let arg_line = format!(
                "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{ps_arg_path}\""
            );
            let arg_line_ps = arg_line.replace('\'', "''");
            let launcher = format!(
                "try {{ $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '{arg_line_ps}'; if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode }} catch {{ $_ | Out-String | Set-Content -Path '{err_escaped}' -Encoding UTF8; exit 2 }}"
            );

            let status = std::process::Command::new("powershell")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &launcher,
                ])
                .status()
                .map_err(|e| format!("Could not launch firewall prompt: {e}"))?;

            let err_detail = std::fs::read_to_string(&err_path)
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            let _ = std::fs::remove_file(&ps_path);
            let _ = std::fs::remove_file(&err_path);

            if status.success() && check_firewall_blocking().allowed {
                Ok(format!(
                    "Windows Firewall updated for TCP {DEFAULT_PORT}, UDP 53317, and mDNS 5353."
                ))
            } else if let Some(msg) = err_detail {
                Err(format!("Firewall update failed: {msg}"))
            } else if status.code() == Some(2) {
                Err("Administrator prompt was cancelled.".to_owned())
            } else if !status.success() {
                Err("Firewall permission was cancelled or failed.".to_owned())
            } else {
                Err("Firewall rules were applied but could not be verified. Click Check in a moment.".to_owned())
            }
        }
        #[cfg(not(windows))]
        {
            Ok(format!("Run: sudo ufw allow {DEFAULT_PORT}/tcp && sudo ufw allow 53317/udp"))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn write_clipboard(text: String) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .map_err(|e| format!("Clipboard write failed: {e}"))
}

#[tauri::command]
pub async fn pick_vault_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Choose QuickTransfer Storage Folder")
        .pick_folder()
        .await;
    let Some(handle) = picked else {
        return Ok(None);
    };
    let chosen = handle.path().to_path_buf();
    let new_engine = boot_engine(chosen.clone()).await?;

    if let Ok(mut cancel_guard) = state.event_cancel.lock() {
        cancel_guard.cancel();
        let next_cancel = CancellationToken::new();
        spawn_event_forwarder(app, Arc::clone(&new_engine), next_cancel.clone());
        *cancel_guard = next_cancel;
    }

    if let Ok(mut eng_guard) = state.engine.lock() {
        *eng_guard = Some(new_engine);
    }
    if let Ok(mut err_guard) = state.startup_error.lock() {
        *err_guard = None;
    }
    if let Ok(mut cfg) = state.config.lock() {
        cfg.vault_root = Some(chosen.clone());
        save_config(&cfg);
    }

    Ok(Some(chosen.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn reclaim_vault(state: State<'_, AppState>) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    let (count, bytes) = engine
        .vault
        .reclaim_exported_vault_copies(&store)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Freed {} across {count} exported file(s).",
        format_bytes(bytes)
    ))
}

#[tauri::command]
pub fn cleanup_vault(state: State<'_, AppState>) -> Result<String, String> {
    let engine = get_engine(&state)?;
    let active_ids = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?
        .active_resumable_job_ids()
        .map_err(|e| e.to_string())?;
    let removed = engine
        .vault
        .cleanup_default_stale(&active_ids)
        .map_err(|e| e.to_string())?;
    Ok(format!("Removed {removed} stale partial file(s)."))
}

#[tauri::command]
pub async fn remove_firewall() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let tmp_dir = config_dir();
            let _ = std::fs::create_dir_all(tmp_dir);
            let ps_path = tmp_dir.join("qt_remove_firewall.ps1");
            let err_path = tmp_dir.join("qt_remove_firewall.err");
            let _ = std::fs::remove_file(&err_path);

            let err_escaped = err_path.to_string_lossy().replace('\'', "''");
            let script = format!(
                "$ErrorActionPreference = 'Stop'\n\
                 try {{\n\
                   Get-NetFirewallRule -DisplayName 'QuickTransfer*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule -ErrorAction SilentlyContinue\n\
                   exit 0\n\
                 }} catch {{\n\
                   $_ | Out-String | Set-Content -Path '{err_escaped}' -Encoding UTF8\n\
                   exit 1\n\
                 }}\n"
            );
            std::fs::write(&ps_path, script)
                .map_err(|e| format!("Could not prepare firewall script: {e}"))?;

            let ps_arg_path = ps_path.to_string_lossy().replace('"', "");
            let arg_line = format!(
                "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{ps_arg_path}\""
            );
            let arg_line_ps = arg_line.replace('\'', "''");
            let launcher = format!(
                "try {{ $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '{arg_line_ps}'; if ($null -eq $p) {{ exit 1 }}; exit $p.ExitCode }} catch {{ $_ | Out-String | Set-Content -Path '{err_escaped}' -Encoding UTF8; exit 2 }}"
            );
            let status = std::process::Command::new("powershell")
                .creation_flags(CREATE_NO_WINDOW)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &launcher,
                ])
                .status()
                .map_err(|e| format!("Could not launch firewall prompt: {e}"))?;

            let err_detail = std::fs::read_to_string(&err_path)
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            let _ = std::fs::remove_file(&ps_path);
            let _ = std::fs::remove_file(&err_path);

            if status.success() && !check_firewall_blocking().allowed {
                Ok("Removed all QuickTransfer Windows Firewall rules.".to_owned())
            } else if let Some(msg) = err_detail {
                Err(format!("Could not remove firewall rules: {msg}"))
            } else if status.code() == Some(2) {
                Err("Administrator prompt was cancelled.".to_owned())
            } else {
                Err("Firewall removal cancelled or incomplete. Click Check to refresh.".to_owned())
            }
        }
        #[cfg(not(windows))]
        {
            Ok(format!("Run: sudo ufw delete allow {DEFAULT_PORT}/tcp && sudo ufw delete allow 53317/udp"))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn check_desktop_update() -> DesktopUpdateStatus {
    updater::check_for_update().await
}

#[tauri::command]
pub fn get_cached_desktop_update() -> DesktopUpdateStatus {
    updater::cached_status()
}

#[tauri::command]
pub async fn download_desktop_update(
    app: AppHandle,
    manifest: DesktopUpdateManifest,
) -> Result<String, String> {
    updater::download_and_verify(&app, &manifest).await
}

#[tauri::command]
pub fn install_desktop_update() -> Result<String, String> {
    updater::launch_cached_installer()
}

#[tauri::command]
pub async fn open_config_folder() -> Result<String, String> {
    tokio::task::spawn_blocking(|| {
        let dir = config_dir();
        let display = dir.to_string_lossy().to_string();
        open::that_detached(dir).map_err(|e| format!("Could not open config folder: {e}"))?;
        Ok(display)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn run_doctor(state: State<'_, AppState>) -> Result<DoctorReport, String> {
    let engine = get_engine(&state)?;
    Ok(engine.doctor())
}
