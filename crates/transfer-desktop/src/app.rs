//! Main Elm-architecture desktop application for QuickTransfer (pure Rust `iced` + `wgpu`).

use crate::ambient::{AmbientBackground, QrCanvas};
use crate::platform::{
    default_device_name, format_bytes, format_speed, open_target, read_clipboard_text,
    show_in_folder, write_clipboard_text,
};
use crate::theme::{
    badge_style, bubble_style, card_style, chip_button, drop_overlay_style, input_style,
    primary_button, sidebar_style, subtle_button, Palette,
};
use iced::event::{self, Event};
use iced::time;
use iced::widget::{
    button, canvas, column, container, horizontal_space, progress_bar, row, scrollable, stack,
    text, text_input, vertical_space, Column, Row,
};
use iced::window;
use iced::{Alignment, Element, Length, Subscription, Task, Theme};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    pair_with_peer, send_clipboard, send_directory, send_file, short_fingerprint, CheckStatus,
    DoctorReport, EngineConfig, EngineEvent, QuickTransferEngine, SendOptions, Vault,
};
use transfer_discovery::{list_lan_ipv4_strings, parse_manual_addr};
use transfer_protocol::{
    ChatMessageKind, ClipboardKind, ClipboardPayload, ConflictPolicy, QrPairingPayload,
    DEFAULT_PORT,
};
use transfer_storage::{ChatMessage, ChatThreadSummary, ExportMode, TransferDirection, TrustedPeer};

/// Active right-hand panel view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveView {
    Chat(String),
    Pair,
    Vault,
    Doctor,
}

/// Live in-flight transfer progress tracked in the chat thread.
#[derive(Debug, Clone)]
pub struct ActiveTransfer {
    pub rel_path: String,
    pub sent: u64,
    pub total: u64,
    pub speed_bps: f64,
}

/// Cached view model of a chat message including live resolved disk path.
#[derive(Debug, Clone)]
pub struct ChatRow {
    pub msg: ChatMessage,
    pub accessible_path: Option<String>,
    pub has_vault_copy: bool,
    pub export_count: usize,
}

/// Application state.
pub struct QuickTransferApp {
    engine: Option<Arc<QuickTransferEngine>>,
    is_dark: bool,
    view: ActiveView,
    peers: Vec<TrustedPeer>,
    threads: HashMap<String, ChatThreadSummary>,
    messages: Vec<ChatRow>,
    composer: String,
    pair_addr_input: String,
    pair_pin_input: String,
    pair_uri_input: String,
    current_qr: Option<QrPairingPayload>,
    current_qr_uri: String,
    doctor_report: Option<DoctorReport>,
    vault_free_bytes: u64,
    active_transfers: HashMap<String, ActiveTransfer>,
    status_toast: Option<String>,
    startup_error: Option<String>,
    is_drag_hovering: bool,
    ambient_phase: f32,
}

impl std::fmt::Debug for QuickTransferApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuickTransferApp")
            .field("view", &self.view)
            .field("peers", &self.peers.len())
            .field("messages", &self.messages.len())
            .finish()
    }
}

/// All UI and async messages.
#[derive(Debug, Clone)]
pub enum Message {
    EngineStarted(Result<Arc<QuickTransferEngine>, String>),
    Tick,
    ToggleTheme,
    OpenView(ActiveView),
    SelectPeer(String),
    ComposerChanged(String),
    SendChat,
    ChatSent(Result<String, String>),
    PickAndSendFile,
    PickAndSendFolder,
    SendPaths(Vec<PathBuf>),
    EngineNotice(String),
    TransferProgressUpdate {
        key: String,
        rel_path: String,
        sent: u64,
        total: u64,
        speed_bps: f64,
    },
    TransferFinished(Result<String, String>),
    PushClipboard,
    ClipboardResult(Result<String, String>),
    OpenAttachment(String),
    ShowAttachmentInFolder(String),
    SaveAs {
        msg_id: String,
        filename: String,
        mode: ExportMode,
    },
    SaveAsCompleted(Result<String, String>),
    OpenVaultFolder,
    CleanupVault,
    ReclaimVault,
    MaintenanceDone(Result<String, String>),
    RefreshQr,
    CopyQrUri,
    PairAddrChanged(String),
    PairPinChanged(String),
    PairUriChanged(String),
    SubmitPairManual,
    SubmitPairUri,
    PairCompleted(Result<TrustedPeer, String>),
    RunDoctor,
    CopyFirewallCmd,
    WindowEvent(Event),
}

impl QuickTransferApp {
    /// Initializes app state and launches the embedded TLS 1.3 Rust engine.
    pub fn boot() -> (Self, Task<Message>) {
        let app = Self {
            engine: None,
            is_dark: true,
            view: ActiveView::Pair,
            peers: Vec::new(),
            threads: HashMap::new(),
            messages: Vec::new(),
            composer: String::new(),
            pair_addr_input: String::new(),
            pair_pin_input: String::new(),
            pair_uri_input: String::new(),
            current_qr: None,
            current_qr_uri: String::new(),
            doctor_report: None,
            vault_free_bytes: 0,
            active_transfers: HashMap::new(),
            status_toast: Some("Starting QuickTransfer encrypted engine…".into()),
            startup_error: None,
            is_drag_hovering: false,
            ambient_phase: 0.0,
        };

        let task = Task::perform(
            async move {
                let config = EngineConfig {
                    display_name: default_device_name(),
                    vault_root: Vault::default_root(),
                    listen_port: DEFAULT_PORT,
                    default_auto_accept: true,
                    enable_discovery: true,
                };
                QuickTransferEngine::start(config)
                    .await
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            },
            Message::EngineStarted,
        );

        (app, task)
    }

    pub fn title(&self) -> String {
        match &self.engine {
            Some(e) => format!("QuickTransfer — {} (:{} )", e.identity.display_name, e.bound_addr.port()),
            None => "QuickTransfer".to_owned(),
        }
    }

    pub fn theme(&self) -> Theme {
        if self.is_dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let tick = time::every(Duration::from_millis(50)).map(|_| Message::Tick);
        let win = event::listen().map(Message::WindowEvent);
        if let Some(engine) = &self.engine {
            let events = engine.events.clone();
            let ev_sub = Subscription::run_with_id(
                "engine-events",
                iced::stream::channel(64, move |mut output| {
                    let mut rx = events.subscribe();
                    async move {
                        use iced::futures::SinkExt;
                        loop {
                            match rx.recv().await {
                                Ok(EngineEvent::TransferProgress {
                                    job_id,
                                    rel_path,
                                    verified_bytes,
                                    total_bytes,
                                    ..
                                }) => {
                    let _ = output
                        .send(Message::TransferProgressUpdate {
                            key: job_id,
                            rel_path,
                            sent: verified_bytes,
                            total: total_bytes,
                            speed_bps: 0.0,
                        })
                        .await;
                                }
                                Ok(EngineEvent::TransferCompleted {
                                    rel_path,
                                    total_bytes,
                                    ..
                                }) => {
                                    let _ = output
                                        .send(Message::EngineNotice(format!(
                                            "Received {rel_path} ({}) in Vault!",
                                            format_bytes(total_bytes)
                                        )))
                                        .await;
                                }
                                Ok(EngineEvent::ChatMessageReceived { message }) => {
                                    let _ = output
                                        .send(Message::EngineNotice(format!(
                                            "{}: {}",
                                            message.peer_name, message.body
                                        )))
                                        .await;
                                }
                                Ok(EngineEvent::PeerPaired { peer }) => {
                                    let _ = output
                                        .send(Message::EngineNotice(format!(
                                            "Paired with {}!",
                                            peer.display_name
                                        )))
                                        .await;
                                }
                                Ok(EngineEvent::ClipboardReceived { peer_name, preview, .. }) => {
                                    let _ = output
                                        .send(Message::EngineNotice(format!(
                                            "Clipboard from {peer_name}: {preview}"
                                        )))
                                        .await;
                                }
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                            }
                        }
                    }
                }),
            );
            Subscription::batch([tick, win, ev_sub])
        } else {
            Subscription::batch([tick, win])
        }
    }

    fn reload_state(&mut self) {
        let Some(engine) = &self.engine else { return };
        self.vault_free_bytes = engine.vault.available_space_bytes().unwrap_or(0);
        if let Ok(store) = engine.storage.lock() {
            self.peers = store.list_peers().unwrap_or_default();
            self.threads = store
                .list_chat_threads()
                .unwrap_or_default()
                .into_iter()
                .map(|t| (t.peer_id.clone(), t))
                .collect();

            if let ActiveView::Chat(peer_id) = &self.view {
                let raw = store.list_chat_messages(peer_id, 200).unwrap_or_default();
                self.messages = raw
                    .into_iter()
                    .map(|msg| {
                        let accessible_path = store.resolve_accessible_path(&msg.msg_id).ok().flatten();
                        let export_count = store
                            .list_file_exports(&msg.msg_id)
                            .map(|v| v.len())
                            .unwrap_or(0);
                        let has_vault_copy = msg
                            .vault_path
                            .as_deref()
                            .map(|p| std::path::Path::new(p).exists())
                            .unwrap_or(false);
                        ChatRow {
                            msg,
                            accessible_path,
                            has_vault_copy,
                            export_count,
                        }
                    })
                    .collect();
            }
        }
    }

    fn active_peer(&self) -> Option<TrustedPeer> {
        let ActiveView::Chat(peer_id) = &self.view else {
            return None;
        };
        self.peers.iter().find(|p| &p.device_id == peer_id).cloned()
    }

    fn peer_addr(peer: &TrustedPeer) -> Option<SocketAddr> {
        let ip = peer.last_ip.as_deref()?;
        let port = peer.last_port?;
        format!("{ip}:{port}").parse().ok()
    }

    fn regenerate_qr(&mut self) {
        if let Some(engine) = &self.engine {
            let qr = engine.generate_pairing_qr();
            self.current_qr_uri = qr.to_uri().unwrap_or_default();
            self.current_qr = Some(qr);
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::EngineStarted(Ok(engine)) => {
                self.engine = Some(engine.clone());
                self.doctor_report = Some(engine.doctor());
                self.regenerate_qr();
                self.reload_state();
                if let Some(first) = self.peers.first() {
                    self.view = ActiveView::Chat(first.device_id.clone());
                    self.reload_state();
                } else {
                    self.view = ActiveView::Pair;
                }
                self.status_toast = Some(format!(
                    "Ready on port {} · TLS 1.3 pinned",
                    engine.bound_addr.port()
                ));
                Task::none()
            }
            Message::EngineStarted(Err(err)) => {
                self.startup_error = Some(err.clone());
                self.status_toast = Some(err);
                Task::none()
            }
            Message::EngineNotice(note) => {
                self.status_toast = Some(note);
                self.reload_state();
                Task::none()
            }
            Message::Tick => {
                self.ambient_phase += 0.016;
                if ((self.ambient_phase * 100.0) as u64).is_multiple_of(20) {
                    self.reload_state();
                }
                Task::none()
            }
            Message::ToggleTheme => {
                self.is_dark = !self.is_dark;
                Task::none()
            }
            Message::OpenView(view) => {
                self.view = view.clone();
                if view == ActiveView::Doctor {
                    if let Some(engine) = &self.engine {
                        self.doctor_report = Some(engine.doctor());
                    }
                } else if view == ActiveView::Pair && self.current_qr.is_none() {
                    self.regenerate_qr();
                }
                self.reload_state();
                Task::none()
            }
            Message::SelectPeer(peer_id) => {
                self.view = ActiveView::Chat(peer_id);
                self.reload_state();
                Task::none()
            }
            Message::ComposerChanged(val) => {
                self.composer = val;
                Task::none()
            }
            Message::SendChat => {
                let text = self.composer.trim().to_owned();
                if text.is_empty() {
                    return Task::none();
                }
                let (Some(engine), Some(peer)) = (self.engine.clone(), self.active_peer()) else {
                    self.status_toast = Some("Pair and select a device first.".into());
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.status_toast = Some(format!(
                        "No known IP:PORT for {}. Re-pair or refresh discovery.",
                        peer.display_name
                    ));
                    return Task::none();
                };
                self.composer.clear();
                Task::perform(
                    async move {
                        engine
                            .send_message(&peer, addr, &text)
                            .await
                            .map(|m| format!("Message {:?}", m.delivery_status))
                            .map_err(|e| e.to_string())
                    },
                    Message::ChatSent,
                )
            }
            Message::ChatSent(res) => {
                match res {
                    Ok(status) => self.status_toast = Some(status),
                    Err(e) => self.status_toast = Some(e),
                }
                self.reload_state();
                Task::none()
            }
            Message::PickAndSendFile => {
                if self.active_peer().is_none() {
                    self.status_toast = Some("Select a paired device chat first.".into());
                    return Task::none();
                }
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .pick_files()
                            .await
                            .map(|handles| handles.into_iter().map(|h| h.path().to_path_buf()).collect())
                            .unwrap_or_default()
                    },
                    Message::SendPaths,
                )
            }
            Message::PickAndSendFolder => {
                if self.active_peer().is_none() {
                    self.status_toast = Some("Select a paired device chat first.".into());
                    return Task::none();
                }
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .pick_folder()
                            .await
                            .map(|h| vec![h.path().to_path_buf()])
                            .unwrap_or_default()
                    },
                    Message::SendPaths,
                )
            }
            Message::SendPaths(paths) => {
                if paths.is_empty() {
                    return Task::none();
                }
                let (Some(engine), Some(peer)) = (self.engine.clone(), self.active_peer()) else {
                    self.status_toast = Some("Open a paired device chat before dropping files.".into());
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.status_toast = Some(format!("No IP:PORT saved for {}.", peer.display_name));
                    return Task::none();
                };
                let count = paths.len();
                self.status_toast = Some(format!("Sending {count} item(s) to {}…", peer.display_name));
                Task::perform(
                    async move {
                        let mut sent = 0usize;
                        let mut skipped = 0usize;
                        for path in paths {
                            if path.is_dir() {
                                let sum = send_directory(
                                    &engine.identity,
                                    &engine.storage,
                                    &peer,
                                    addr,
                                    &path,
                                    SendOptions {
                                        conflict_policy: ConflictPolicy::AutoRename,
                                        ..Default::default()
                                    },
                                    CancellationToken::new(),
                                    |_| {},
                                )
                                .await
                                .map_err(|e| e.to_string())?;
                                sent += sum.bundled_received + sum.large_files_sent;
                                skipped += sum.bundled_skipped + sum.large_files_skipped;
                            } else if path.is_file() {
                                let res = send_file(
                                    &engine.identity,
                                    &engine.storage,
                                    &peer,
                                    addr,
                                    &path,
                                    None,
                                    SendOptions {
                                        conflict_policy: ConflictPolicy::AutoRename,
                                        ..Default::default()
                                    },
                                    CancellationToken::new(),
                                    |_| {},
                                )
                                .await
                                .map_err(|e| e.to_string())?;
                                if res.skipped_duplicate {
                                    skipped += 1;
                                } else {
                                    sent += 1;
                                }
                            }
                        }
                        Ok(format!("Transfer complete — {sent} sent, {skipped} skipped duplicate(s)."))
                    },
                    Message::TransferFinished,
                )
            }
            Message::TransferProgressUpdate {
                key,
                rel_path,
                sent,
                total,
                speed_bps,
            } => {
                self.active_transfers.insert(
                    key,
                    ActiveTransfer {
                        rel_path,
                        sent,
                        total,
                        speed_bps,
                    },
                );
                Task::none()
            }
            Message::TransferFinished(res) => {
                self.active_transfers.clear();
                match res {
                    Ok(msg) => self.status_toast = Some(msg),
                    Err(err) => self.status_toast = Some(err),
                }
                self.reload_state();
                Task::none()
            }
            Message::PushClipboard => {
                let (Some(engine), Some(peer)) = (self.engine.clone(), self.active_peer()) else {
                    self.status_toast = Some("Select a paired device first.".into());
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.status_toast = Some("No IP:PORT known for this peer.".into());
                    return Task::none();
                };
                let text = match read_clipboard_text() {
                    Ok(t) => t,
                    Err(e) => {
                        self.status_toast = Some(e);
                        return Task::none();
                    }
                };
                let kind = if text.trim_start().starts_with("http://")
                    || text.trim_start().starts_with("https://")
                {
                    ClipboardKind::Url
                } else {
                    ClipboardKind::Text
                };
                Task::perform(
                    async move {
                        send_clipboard(
                            &engine.identity,
                            &engine.storage,
                            &peer,
                            addr,
                            &ClipboardPayload {
                                kind,
                                text: Some(text),
                                image_base64: None,
                                mime_type: None,
                                auto_open_url: false,
                            },
                        )
                        .await
                        .map(|()| "Clipboard pushed!".to_owned())
                        .map_err(|e| e.to_string())
                    },
                    Message::ClipboardResult,
                )
            }
            Message::ClipboardResult(res) => {
                self.status_toast = Some(res.unwrap_or_else(|e| e));
                Task::none()
            }
            Message::OpenAttachment(path) => {
                if let Err(e) = open_target(&path) {
                    self.status_toast = Some(e);
                }
                Task::none()
            }
            Message::ShowAttachmentInFolder(path) => {
                if let Err(e) = show_in_folder(std::path::Path::new(&path)) {
                    self.status_toast = Some(e);
                }
                Task::none()
            }
            Message::SaveAs {
                msg_id,
                filename,
                mode,
            } => {
                let Some(engine) = self.engine.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let picked = rfd::AsyncFileDialog::new()
                            .set_file_name(&filename)
                            .save_file()
                            .await;
                        let Some(handle) = picked else {
                            return Ok("Save As cancelled.".to_owned());
                        };
                        let res = engine
                            .save_as(&msg_id, handle.path(), mode)
                            .map_err(|e| e.to_string())?;
                        Ok(match mode {
                            ExportMode::Copy => format!(
                                "Saved copy to {} (Vault copy kept safe).",
                                res.saved_path.display()
                            ),
                            ExportMode::Move => format!(
                                "Moved to {} (still accessible from chat!).",
                                res.saved_path.display()
                            ),
                        })
                    },
                    Message::SaveAsCompleted,
                )
            }
            Message::SaveAsCompleted(res) => {
                self.status_toast = Some(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::OpenVaultFolder => {
                if let Some(engine) = &self.engine {
                    let _ = open_target(&engine.vault.root().to_string_lossy());
                }
                Task::none()
            }
            Message::CleanupVault => {
                let Some(engine) = self.engine.clone() else {
                    return Task::none();
                };
                let res = engine
                    .storage
                    .lock()
                    .ok()
                    .and_then(|s| s.active_resumable_job_ids().ok())
                    .map(|ids| engine.vault.cleanup_default_stale(&ids));
                let msg = match res {
                    Some(Ok(n)) => Ok(format!("Removed {n} orphaned stale .part file(s).")),
                    Some(Err(e)) => Err(e.to_string()),
                    None => Err("Storage lock busy.".into()),
                };
                Task::done(Message::MaintenanceDone(msg))
            }
            Message::ReclaimVault => {
                let Some(engine) = self.engine.clone() else {
                    return Task::none();
                };
                let res = engine
                    .storage
                    .lock()
                    .map_err(|_| "Storage lock busy.".to_owned())
                    .and_then(|s| {
                        engine
                            .vault
                            .reclaim_exported_vault_copies(&s)
                            .map_err(|e| e.to_string())
                    });
                let msg = res.map(|(files, bytes)| {
                    format!(
                        "Reclaimed {files} Vault copy/copies ({}) — exported files remain linked in chat!",
                        format_bytes(bytes)
                    )
                });
                Task::done(Message::MaintenanceDone(msg))
            }
            Message::MaintenanceDone(res) => {
                self.status_toast = Some(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::RefreshQr => {
                self.regenerate_qr();
                self.status_toast = Some("Generated fresh 6-digit pairing PIN (5 min TTL).".into());
                Task::none()
            }
            Message::CopyQrUri => {
                self.status_toast = Some(
                    write_clipboard_text(&self.current_qr_uri)
                        .map(|()| "Copied pairing URI to clipboard!".to_owned())
                        .unwrap_or_else(|e| e),
                );
                Task::none()
            }
            Message::PairAddrChanged(v) => {
                self.pair_addr_input = v;
                Task::none()
            }
            Message::PairPinChanged(v) => {
                self.pair_pin_input = v;
                Task::none()
            }
            Message::PairUriChanged(v) => {
                self.pair_uri_input = v;
                Task::none()
            }
            Message::SubmitPairManual => {
                let Some(engine) = self.engine.clone() else {
                    return Task::none();
                };
                let addr = match parse_manual_addr(&self.pair_addr_input, DEFAULT_PORT) {
                    Ok(a) => a,
                    Err(e) => {
                        self.status_toast = Some(e.to_string());
                        return Task::none();
                    }
                };
                let pin = self.pair_pin_input.trim().to_owned();
                if pin.is_empty() {
                    self.status_toast = Some("Enter the 6-digit PIN shown on the other device.".into());
                    return Task::none();
                }
                Task::perform(
                    async move {
                        pair_with_peer(&engine.identity, &engine.storage, addr, &pin, None)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::PairCompleted,
                )
            }
            Message::SubmitPairUri => {
                let Some(engine) = self.engine.clone() else {
                    return Task::none();
                };
                let payload = match QrPairingPayload::parse(&self.pair_uri_input) {
                    Ok(p) => p,
                    Err(e) => {
                        self.status_toast = Some(e.to_string());
                        return Task::none();
                    }
                };
                let Some(first_ip) = payload.ip_list.first().cloned() else {
                    self.status_toast = Some("Pairing URI has no LAN IP address.".into());
                    return Task::none();
                };
                let Ok(addr) = format!("{first_ip}:{}", payload.port).parse::<SocketAddr>() else {
                    self.status_toast = Some("Invalid address inside pairing URI.".into());
                    return Task::none();
                };
                Task::perform(
                    async move {
                        pair_with_peer(
                            &engine.identity,
                            &engine.storage,
                            addr,
                            &payload.one_time_pin,
                            Some(&payload.cert_sha256),
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    Message::PairCompleted,
                )
            }
            Message::PairCompleted(res) => {
                match res {
                    Ok(peer) => {
                        self.pair_pin_input.clear();
                        self.pair_uri_input.clear();
                        self.status_toast = Some(format!("Paired with {}!", peer.display_name));
                        self.view = ActiveView::Chat(peer.device_id);
                        self.reload_state();
                    }
                    Err(e) => self.status_toast = Some(e),
                }
                Task::none()
            }
            Message::RunDoctor => {
                if let Some(engine) = &self.engine {
                    self.doctor_report = Some(engine.doctor());
                    self.status_toast = Some("Diagnostics refreshed.".into());
                }
                Task::none()
            }
            Message::CopyFirewallCmd => {
                if let Some(report) = &self.doctor_report {
                    self.status_toast = Some(
                        write_clipboard_text(&report.firewall_command)
                            .map(|()| "Firewall command copied!".to_owned())
                            .unwrap_or_else(|e| e),
                    );
                }
                Task::none()
            }
            Message::WindowEvent(Event::Window(window::Event::FileHovered(_))) => {
                self.is_drag_hovering = true;
                Task::none()
            }
            Message::WindowEvent(Event::Window(window::Event::FilesHoveredLeft)) => {
                self.is_drag_hovering = false;
                Task::none()
            }
            Message::WindowEvent(Event::Window(window::Event::FileDropped(path))) => {
                self.is_drag_hovering = false;
                Task::done(Message::SendPaths(vec![path]))
            }
            Message::WindowEvent(_) => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = Palette::from_dark(self.is_dark);

        let bg = canvas(AmbientBackground {
            phase: self.ambient_phase,
            palette: p,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let main_content = match &self.view {
            ActiveView::Chat(_) => self.view_chat(p),
            ActiveView::Pair => self.view_pair(p),
            ActiveView::Vault => self.view_vault(p),
            ActiveView::Doctor => self.view_doctor(p),
        };

        let layout = row![
            self.view_sidebar(p),
            container(main_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(20),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let mut layers: Vec<Element<'_, Message>> = vec![bg.into(), layout.into()];

        if self.is_drag_hovering {
            layers.push(
                container(
                    container(
                        column![
                            text("Drop files or folders to beam").size(26).color(p.accent),
                            text("Encrypted TLS 1.3 · Adaptive chunk resume · Saved in Vault")
                                .size(14)
                                .color(p.text_muted),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center),
                    )
                    .padding(40)
                    .style(drop_overlay_style(p)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
            );
        }

        stack(layers).into()
    }

    fn view_sidebar(&self, p: Palette) -> Element<'_, Message> {
        let port_label = self
            .engine
            .as_ref()
            .map(|e| format!("TLS 1.3 · Port {}", e.bound_addr.port()))
            .unwrap_or_else(|| "Starting engine…".into());

        let header = column![
            row![
                container(text("QT").size(14).color(if p.is_dark {
                    iced::Color::from_rgb8(9, 14, 20)
                } else {
                    iced::Color::WHITE
                }))
                .padding([5, 9])
                .style(badge_style(p.accent, if p.is_dark {
                    iced::Color::from_rgb8(9, 14, 20)
                } else {
                    iced::Color::WHITE
                })),
                column![
                    text("QuickTransfer").size(18).color(p.text_primary),
                    text(port_label).size(11).color(p.text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .padding([18, 16]);

        let mut peer_list = Column::new().spacing(6);
        if self.peers.is_empty() {
            peer_list = peer_list.push(
                container(
                    text("No paired devices yet.\nClick Pair Device to scan QR or enter a PIN.")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding(12),
            );
        } else {
            for peer in &self.peers {
                let is_selected = self.view == ActiveView::Chat(peer.device_id.clone());
                let sub = self
                    .threads
                    .get(&peer.device_id)
                    .map(|t| format!("{} · {}", peer.platform.as_str(), format_bytes(t.vault_bytes)))
                    .unwrap_or_else(|| peer.platform.as_str().to_owned());

                let item = button(
                    column![
                        row![
                            container(text("●").size(10).color(p.success)),
                            text(peer.display_name.clone()).size(14),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        text(sub).size(11).color(p.text_muted),
                    ]
                    .spacing(2),
                )
                .width(Length::Fill)
                .padding([10, 12])
                .style(subtle_button(p, is_selected))
                .on_press(Message::SelectPeer(peer.device_id.clone()));

                peer_list = peer_list.push(item);
            }
        }

        let nav = column![
            button(text("+  Pair Device").size(13))
                .width(Length::Fill)
                .padding([9, 12])
                .style(primary_button(p))
                .on_press(Message::OpenView(ActiveView::Pair)),
            button(text("Vault Storage").size(13))
                .width(Length::Fill)
                .padding([9, 12])
                .style(subtle_button(p, self.view == ActiveView::Vault))
                .on_press(Message::OpenView(ActiveView::Vault)),
            button(text("Network Doctor").size(13))
                .width(Length::Fill)
                .padding([9, 12])
                .style(subtle_button(p, self.view == ActiveView::Doctor))
                .on_press(Message::OpenView(ActiveView::Doctor)),
            button(text(if self.is_dark { "Light Mode" } else { "Dark Mode" }).size(13))
                .width(Length::Fill)
                .padding([9, 12])
                .style(subtle_button(p, false))
                .on_press(Message::ToggleTheme),
        ]
        .spacing(8)
        .padding([12, 12]);

        let footer = self.status_toast.as_deref().unwrap_or("Ready");

        container(
            column![
                header,
                container(text("PAIRED DEVICES").size(10).color(p.text_muted)).padding([4, 16]),
                scrollable(peer_list.padding([4, 12])).height(Length::Fill),
                nav,
                container(text(footer).size(11).color(p.text_muted))
                    .width(Length::Fill)
                    .padding([10, 14]),
            ]
            .height(Length::Fill),
        )
        .width(264)
        .height(Length::Fill)
        .style(sidebar_style(p))
        .into()
    }

    fn view_chat(&self, p: Palette) -> Element<'_, Message> {
        let Some(peer) = self.active_peer() else {
            return container(
                column![
                    text("Welcome to QuickTransfer").size(26).color(p.text_primary),
                    text("Pair your phone or Linux PC to chat and beam files directly over Wi-Fi.")
                        .size(14)
                        .color(p.text_muted),
                    button(text("Pair a Device").size(14))
                        .padding([10, 20])
                        .style(primary_button(p))
                        .on_press(Message::OpenView(ActiveView::Pair)),
                ]
                .spacing(14)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
        };

        let header = container(
            row![
                column![
                    text(peer.display_name.clone()).size(20).color(p.text_primary),
                    text(format!(
                        "{} · pinned {}",
                        peer.platform.as_str(),
                        short_fingerprint(&peer.cert_sha256)
                    ))
                    .size(12)
                    .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                button(text("Send Clipboard").size(12))
                    .padding([7, 12])
                    .style(chip_button(p))
                    .on_press(Message::PushClipboard),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([14, 18])
        .style(card_style(p));

        let mut list = Column::new().spacing(10).width(Length::Fill);
        if self.messages.is_empty() {
            list = list.push(
                container(
                    text("No messages yet. Type below or drag & drop files/folders anywhere here!")
                        .size(13)
                        .color(p.text_muted),
                )
                .width(Length::Fill)
                .padding(40)
                .center_x(Length::Fill),
            );
        } else {
            for row_item in &self.messages {
                let m = &row_item.msg;
                let is_self = m.direction == TransferDirection::Send;
                let is_attachment = matches!(
                    m.kind,
                    ChatMessageKind::File | ChatMessageKind::Image | ChatMessageKind::Video
                );

                let bubble_content: Element<'_, Message> = if is_attachment {
                    let fname = m
                        .original_filename
                        .clone()
                        .unwrap_or_else(|| m.body.clone());
                    let size_lbl = m.total_bytes.map(format_bytes).unwrap_or_default();
                    let loc_lbl = if row_item.has_vault_copy {
                        "In Vault"
                    } else if row_item.accessible_path.is_some() {
                        "Saved externally (linked)"
                    } else {
                        "File moved or missing"
                    };

                    let mut actions = Row::new().spacing(6);
                    if let Some(path) = &row_item.accessible_path {
                        actions = actions
                            .push(
                                button(text("Open").size(11))
                                    .padding([5, 10])
                                    .style(chip_button(p))
                                    .on_press(Message::OpenAttachment(path.clone())),
                            )
                            .push(
                                button(text("Show").size(11))
                                    .padding([5, 10])
                                    .style(chip_button(p))
                                    .on_press(Message::ShowAttachmentInFolder(path.clone())),
                            )
                            .push(
                                button(text("Save As…").size(11))
                                    .padding([5, 10])
                                    .style(chip_button(p))
                                    .on_press(Message::SaveAs {
                                        msg_id: m.msg_id.clone(),
                                        filename: fname.clone(),
                                        mode: ExportMode::Copy,
                                    }),
                            );
                        if row_item.has_vault_copy {
                            actions = actions.push(
                                button(text("Move to…").size(11))
                                    .padding([5, 10])
                                    .style(chip_button(p))
                                    .on_press(Message::SaveAs {
                                        msg_id: m.msg_id.clone(),
                                        filename: fname.clone(),
                                        mode: ExportMode::Move,
                                    }),
                            );
                        }
                    }

                    column![
                        row![
                            container(text(m.kind.as_str().to_uppercase()).size(10))
                                .padding([2, 7])
                                .style(badge_style(p.accent_soft, p.accent)),
                            text(size_lbl).size(11).color(if is_self {
                                iced::Color::from_rgba8(255, 255, 255, 0.8)
                            } else {
                                p.text_muted
                            }),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(fname).size(15),
                        text(format!(
                            "{loc_lbl}{}",
                            if row_item.export_count > 0 {
                                format!(" · {} export(s)", row_item.export_count)
                            } else {
                                String::new()
                            }
                        ))
                        .size(11)
                        .color(if is_self {
                            iced::Color::from_rgba8(255, 255, 255, 0.72)
                        } else {
                            p.text_muted
                        }),
                        actions,
                    ]
                    .spacing(6)
                    .into()
                } else {
                    column![
                        text(m.body.clone()).size(14),
                        text(format!("{:?}", m.delivery_status))
                            .size(10)
                            .color(if is_self {
                                iced::Color::from_rgba8(255, 255, 255, 0.65)
                            } else {
                                p.text_muted
                            }),
                    ]
                    .spacing(3)
                    .into()
                };

                let bubble = container(bubble_content)
                    .max_width(520)
                    .padding([11, 14])
                    .style(bubble_style(p, is_self));

                let aligned = if is_self {
                    row![horizontal_space(), bubble]
                } else {
                    row![bubble, horizontal_space()]
                };
                list = list.push(aligned);
            }
        }

        // Optional live transfer bar.
        let mut active_col = Column::new().spacing(6);
        for t in self.active_transfers.values() {
            let frac = if t.total == 0 {
                1.0
            } else {
                t.sent as f32 / t.total as f32
            };
            active_col = active_col.push(
                container(
                    column![
                        row![
                            text(t.rel_path.clone()).size(12).color(p.text_primary),
                            horizontal_space(),
                            text(format!(
                                "{:.0}% · {}",
                                frac * 100.0,
                                format_speed(t.speed_bps)
                            ))
                            .size(12)
                            .color(p.accent),
                        ],
                        progress_bar(0.0..=1.0, frac).height(6),
                    ]
                    .spacing(5),
                )
                .padding([10, 14])
                .style(card_style(p)),
            );
        }

        let composer = container(
            row![
                button(text("+ File").size(12))
                    .padding([9, 12])
                    .style(chip_button(p))
                    .on_press(Message::PickAndSendFile),
                button(text("+ Folder").size(12))
                    .padding([9, 12])
                    .style(chip_button(p))
                    .on_press(Message::PickAndSendFolder),
                text_input("Type a message or paste a link…", &self.composer)
                    .padding([10, 12])
                    .style(input_style(p))
                    .on_input(Message::ComposerChanged)
                    .on_submit(Message::SendChat),
                button(text("Send").size(13))
                    .padding([10, 18])
                    .style(primary_button(p))
                    .on_press(Message::SendChat),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([12, 14])
        .style(card_style(p));

        column![
            header,
            scrollable(list.padding([8, 4])).height(Length::Fill),
            active_col,
            composer,
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }

    fn view_pair(&self, p: Palette) -> Element<'_, Message> {
        let pin = self
            .current_qr
            .as_ref()
            .map(|q| q.one_time_pin.clone())
            .unwrap_or_else(|| "------".into());
        let ips = list_lan_ipv4_strings();
        let port = self.engine.as_ref().map(|e| e.bound_addr.port()).unwrap_or(DEFAULT_PORT);

        let qr_widget: Element<'_, Message> = if !self.current_qr_uri.is_empty() {
            container(
                canvas(QrCanvas {
                    payload: self.current_qr_uri.clone(),
                })
                .width(210)
                .height(210),
            )
            .padding(10)
            .style(card_style(p))
            .into()
        } else {
            text("Starting TLS identity…").color(p.text_muted).into()
        };

        let left = container(
            column![
                text("Share This Device").size(20).color(p.text_primary),
                text("Scan with QuickTransfer on Android or paste the URI on another PC.")
                    .size(13)
                    .color(p.text_muted),
                qr_widget,
                text(format!("6-Digit PIN:  {pin}")).size(22).color(p.accent),
                text(format!("LAN: {} · Port {port}", if ips.is_empty() { "No IPv4".into() } else { ips.join(", ") }))
                    .size(12)
                    .color(p.text_muted),
                row![
                    button(text("Copy Pairing URI").size(12))
                        .padding([8, 14])
                        .style(primary_button(p))
                        .on_press(Message::CopyQrUri),
                    button(text("New PIN").size(12))
                        .padding([8, 14])
                        .style(chip_button(p))
                        .on_press(Message::RefreshQr),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::FillPortion(1))
        .padding(24)
        .style(card_style(p));

        let right = container(
            column![
                text("Connect to Another Device").size(20).color(p.text_primary),
                text("Option A — Manual IP:PORT + 6-digit PIN").size(13).color(p.text_muted),
                text_input("192.168.1.42:53318", &self.pair_addr_input)
                    .padding([10, 12])
                    .style(input_style(p))
                    .on_input(Message::PairAddrChanged),
                text_input("6-digit PIN", &self.pair_pin_input)
                    .padding([10, 12])
                    .style(input_style(p))
                    .on_input(Message::PairPinChanged)
                    .on_submit(Message::SubmitPairManual),
                button(text("Pair with PIN").size(13))
                    .padding([10, 18])
                    .style(primary_button(p))
                    .on_press(Message::SubmitPairManual),
                vertical_space().height(12),
                text("Option B — Paste Pairing URI").size(13).color(p.text_muted),
                text_input("quicktransfer://pair?data=...", &self.pair_uri_input)
                    .padding([10, 12])
                    .style(input_style(p))
                    .on_input(Message::PairUriChanged)
                    .on_submit(Message::SubmitPairUri),
                button(text("Pair from URI").size(13))
                    .padding([10, 18])
                    .style(subtle_button(p, false))
                    .on_press(Message::SubmitPairUri),
            ]
            .spacing(10),
        )
        .width(Length::FillPortion(1))
        .padding(24)
        .style(card_style(p));

        column![
            text("Pair & Trust Devices").size(24).color(p.text_primary),
            row![left, right].spacing(18),
        ]
        .spacing(16)
        .into()
    }

    fn view_vault(&self, p: Palette) -> Element<'_, Message> {
        let vault_path = self
            .engine
            .as_ref()
            .map(|e| e.vault.root().display().to_string())
            .unwrap_or_default();

        let mut breakdown = Column::new().spacing(8);
        for t in self.threads.values() {
            breakdown = breakdown.push(
                container(
                    row![
                        text(t.peer_name.clone()).size(14).color(p.text_primary),
                        horizontal_space(),
                        text(format!(
                            "{} msgs · {}",
                            t.message_count,
                            format_bytes(t.vault_bytes)
                        ))
                        .size(13)
                        .color(p.accent),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([12, 16])
                .style(card_style(p)),
            );
        }

        column![
            text("QuickTransfer Vault").size(24).color(p.text_primary),
            container(
                column![
                    text(vault_path).size(13).color(p.text_muted),
                    text(format!("Free Disk Space: {}", format_bytes(self.vault_free_bytes)))
                        .size(18)
                        .color(p.success),
                    row![
                        button(text("Open Vault Folder").size(12))
                            .padding([8, 14])
                            .style(primary_button(p))
                            .on_press(Message::OpenVaultFolder),
                        button(text("Reclaim Exported Copies").size(12))
                            .padding([8, 14])
                            .style(chip_button(p))
                            .on_press(Message::ReclaimVault),
                        button(text("Clean Stale .part").size(12))
                            .padding([8, 14])
                            .style(chip_button(p))
                            .on_press(Message::CleanupVault),
                    ]
                    .spacing(10),
                    text("Smart Save As keeps files accessible inside chat even after you Move or Reclaim them from the Vault.")
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(10),
            )
            .width(Length::Fill)
            .padding(20)
            .style(card_style(p)),
            text("Per-Device Vault Usage").size(16).color(p.text_primary),
            scrollable(breakdown).height(Length::Fill),
        ]
        .spacing(14)
        .into()
    }

    fn view_doctor(&self, p: Palette) -> Element<'_, Message> {
        let mut checks_col = Column::new().spacing(8);
        let mut fw_cmd = String::new();
        let mut tips: Vec<String> = Vec::new();

        if let Some(report) = &self.doctor_report {
            fw_cmd = report.firewall_command.clone();
            tips = report.fallback_tips.clone();
            for c in &report.checks {
                let (tag, col) = match c.status {
                    CheckStatus::Pass => ("PASS", p.success),
                    CheckStatus::Warn => ("WARN", p.warning),
                    CheckStatus::Fail => ("FAIL", p.danger),
                };
                checks_col = checks_col.push(
                    container(
                        column![
                            row![
                                container(text(tag).size(10))
                                    .padding([3, 8])
                                    .style(badge_style(
                                        iced::Color::from_rgba(col.r, col.g, col.b, 0.16),
                                        col,
                                    )),
                                text(c.name.clone()).size(14).color(p.text_primary),
                                horizontal_space(),
                                text(c.detail.clone()).size(12).color(p.text_muted),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                            text(c.hint.clone().unwrap_or_default()).size(11).color(p.warning),
                        ]
                        .spacing(4),
                    )
                    .padding([12, 16])
                    .style(card_style(p)),
                );
            }
        }

        let mut tips_col = Column::new().spacing(4);
        for tip in tips {
            tips_col = tips_col.push(text(format!("• {tip}")).size(12).color(p.text_muted));
        }

        column![
            row![
                text("Network Diagnostics (Doctor)").size(24).color(p.text_primary),
                horizontal_space(),
                button(text("Re-run").size(12))
                    .padding([8, 14])
                    .style(primary_button(p))
                    .on_press(Message::RunDoctor),
            ]
            .align_y(Alignment::Center),
            checks_col,
            container(
                column![
                    text("Firewall Allow Rule").size(14).color(p.text_primary),
                    text(fw_cmd).size(12).color(p.accent),
                    button(text("Copy Firewall Command").size(12))
                        .padding([7, 12])
                        .style(chip_button(p))
                        .on_press(Message::CopyFirewallCmd),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(16)
            .style(card_style(p)),
            container(tips_col)
                .width(Length::Fill)
                .padding(16)
                .style(card_style(p)),
        ]
        .spacing(12)
        .into()
    }
}
