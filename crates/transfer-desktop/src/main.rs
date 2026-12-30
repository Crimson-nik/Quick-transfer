//! QuickTransfer Desktop entry point (Tauri v2 shell over Rust `transfer-core`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod fs_cmds;
mod keep_awake;
mod state;
mod themes;
mod tray;
mod updater;

use config::{load_config, webview_data_dir};
use state::{boot_engine, spawn_event_forwarder, AppState};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tauri::{Manager, WebviewWindowBuilder};
use tokio_util::sync::CancellationToken;
use transfer_core::Vault;

fn install_crash_logger() {
    let log_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir);
    let log_path = log_dir.join("quicktransfer-crash.log");
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log_path, format!("QuickTransfer panic: {info}\n"));
        default_hook(info);
    }));
}

fn main() {
    install_crash_logger();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    tauri::Builder::default()
        .manage(AppState {
            engine: Mutex::new(None),
            startup_error: Mutex::new(None),
            config: Mutex::new(load_config()),
            event_cancel: Mutex::new(CancellationToken::new()),
            active_cancels: Mutex::new(HashMap::new()),
            keep_awake: keep_awake::KeepAwakeManager::default(),
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let wv_data_dir = webview_data_dir();
            if let Some(win_cfg) = app.config().app.windows.first().cloned() {
                let win = WebviewWindowBuilder::from_config(&handle, &win_cfg)?
                    .data_directory(wv_data_dir)
                    .build()?;
                let h_close = handle.clone();
                win.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        let hide = h_close
                            .try_state::<AppState>()
                            .and_then(|s| s.config.lock().ok().map(|c| c.close_to_tray))
                            .unwrap_or(false);
                        if hide {
                            api.prevent_close();
                            if let Some(w) = h_close.get_webview_window("main") {
                                let _ = w.hide();
                            }
                        }
                    }
                });
            }
            let _ = tray::setup_tray(&handle);

            let cfg = load_config();
            let initial_vault = cfg.vault_root.clone().unwrap_or_else(Vault::default_root);
            let boot = tauri::async_runtime::block_on(boot_engine(initial_vault));
            let state = app.state::<AppState>();
            match boot {
                Ok(eng) => {
                    let cancel = CancellationToken::new();
                    spawn_event_forwarder(handle, Arc::clone(&eng), cancel.clone());
                    if let Ok(mut g) = state.engine.lock() {
                        *g = Some(eng);
                    }
                    if let Ok(mut c) = state.event_cancel.lock() {
                        *c = cancel;
                    }
                }
                Err(err) => {
                    if let Ok(mut e) = state.startup_error.lock() {
                        *e = Some(err);
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // system
            commands::system::get_snapshot,
            commands::system::set_theme_prefs,
            commands::system::set_conflict_policy,
            commands::system::set_onboarding_done,
            commands::system::set_auto_accept,
            commands::system::set_keep_awake,
            commands::system::set_close_to_tray,
            commands::system::list_custom_themes,
            commands::system::open_themes_folder,
            commands::system::check_firewall,
            commands::system::allow_firewall,
            commands::system::remove_firewall,
            commands::system::check_desktop_update,
            commands::system::get_cached_desktop_update,
            commands::system::download_desktop_update,
            commands::system::install_desktop_update,
            commands::system::open_config_folder,
            commands::system::write_clipboard,
            commands::system::pick_vault_folder,
            commands::system::reclaim_vault,
            commands::system::cleanup_vault,
            commands::system::run_doctor,
            // pairing
            commands::pairing::generate_qr,
            commands::pairing::pair_manual,
            commands::pairing::pair_uri,
            commands::pairing::list_discovered,
            commands::pairing::scan_network,
            commands::pairing::request_pair,
            commands::pairing::poll_pair_status,
            commands::pairing::list_pending_pairs,
            commands::pairing::respond_pair,
            commands::pairing::forget_peer,
            commands::pairing::reconnect_peer,
            commands::pairing::probe_peers,
            // transfers & chat
            commands::transfers::list_messages,
            commands::transfers::send_chat,
            commands::transfers::send_paths,
            commands::transfers::pick_and_send_files,
            commands::transfers::pick_and_send_folder,
            commands::transfers::cancel_transfer,
            commands::transfers::list_transfer_jobs,
            commands::transfers::delete_transfer_job,
            commands::transfers::retry_transfer_job,
            commands::transfers::push_clipboard,
            commands::transfers::toggle_pin,
            // files
            commands::files::list_drives,
            commands::files::list_quick_places,
            commands::files::list_directory,
            commands::files::search_files,
            commands::files::scan_vault_breakdown,
            commands::files::create_folder,
            commands::files::rename_entry,
            commands::files::delete_entry,
            commands::files::get_media_preview,
            commands::files::open_path,
            commands::files::show_in_folder,
            commands::files::save_as,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickTransfer Desktop");
}
