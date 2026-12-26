//! Bottle-Green Frosted-Glass QuickTransfer Desktop UI (pure Rust `iced` + `wgpu`).
//!
//! Features: Mesh gradient + breathing aurora + film grain, frosted glassmorphism cards,
//! floating auto-dismiss toast, chat search + category filter pills, Pin/Star messages,
//! 1-tap OTP & text copy, Bento Grid storage view, persistent custom Vault config,
//! drag-and-drop with backdrop scrim, QR pairing, and human-friendly Settings.

use crate::ambient::{BottleGreenAurora, QrCanvas};
use crate::platform::{
    default_device_name, format_bytes, format_speed, open_target, read_clipboard_text,
    show_in_folder, write_clipboard_text,
};
use crate::theme::{
    badge_style, chip_button, drop_card_style, frosted_bento, frosted_bubble, frosted_card,
    frosted_input, frosted_sidebar, nav_button, primary_button, scrim_overlay, toast_style,
    Palette,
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
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;
use transfer_core::{
    pair_with_peer, send_clipboard, send_directory, send_file, short_fingerprint, CheckStatus,
    DoctorReport, EngineConfig, EngineEvent, QuickTransferEngine, SendOptions, Vault,
};
use transfer_discovery::{list_lan_ipv4_strings, parse_manual_addr};
use transfer_protocol::{
    extract_otp_code, ChatMessageKind, ClipboardKind, ClipboardPayload, ConflictPolicy,
    QrPairingPayload, DEFAULT_PORT,
};
use transfer_storage::{ChatMessage, ChatThreadSummary, ExportMode, TransferDirection, TrustedPeer};

/// Lightweight persistent desktop config (remembers custom storage folder & theme).
#[derive(Debug, Clone, Default)]
struct DesktopConfig {
    vault_root: Option<PathBuf>,
    is_dark: bool,
}

impl DesktopConfig {
    fn path() -> Option<PathBuf> {
        let base = dirs_config_dir()?;
        Some(base.join("QuickTransfer").join("desktop_config.txt"))
    }

    fn load() -> Self {
        let mut cfg = Self {
            vault_root: None,
            is_dark: true,
        };
        if let Some(p) = Self::path() {
            if let Ok(raw) = std::fs::read_to_string(p) {
                for line in raw.lines() {
                    if let Some(v) = line.strip_prefix("vault=") {
                        let trimmed = v.trim();
                        if !trimmed.is_empty() {
                            cfg.vault_root = Some(PathBuf::from(trimmed));
                        }
                    } else if let Some(v) = line.strip_prefix("theme=") {
                        cfg.is_dark = v.trim() != "light";
                    }
                }
            }
        }
        cfg
    }

    fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let vault_line = self
                .vault_root
                .as_ref()
                .map(|v| v.to_string_lossy().to_string())
                .unwrap_or_default();
            let theme_line = if self.is_dark { "dark" } else { "light" };
            let _ = std::fs::write(p, format!("vault={vault_line}\ntheme={theme_line}\n"));
        }
    }
}

fn dirs_config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// Active main panel view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveView {
    Chat(String),
    Connect,
    MyFiles,
    Settings,
}

/// Chat timeline filter chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFilter {
    All,
    Files,
    Media,
    Links,
    Pinned,
}

/// Live in-flight transfer progress.
#[derive(Debug, Clone)]
pub struct ActiveTransfer {
    pub rel_path: String,
    pub sent: u64,
    pub total: u64,
    pub speed_bps: f64,
}

/// Cached view model of a chat message including live resolved disk path & detected OTP.
#[derive(Debug, Clone)]
pub struct ChatRow {
    pub msg: ChatMessage,
    pub accessible_path: Option<String>,
    pub has_vault_copy: bool,
    pub otp_code: Option<String>,
}

/// Auto-dismissing floating toast notification.
#[derive(Debug, Clone)]
struct Toast {
    text: String,
    expires_at: Instant,
}

/// Application state.
pub struct QuickTransferApp {
    engine: Option<Arc<QuickTransferEngine>>,
    config: DesktopConfig,
    view: ActiveView,
    peers: Vec<TrustedPeer>,
    threads: HashMap<String, ChatThreadSummary>,
    messages: Vec<ChatRow>,
    chat_search: String,
    chat_filter: ChatFilter,
    composer: String,
    pair_addr_input: String,
    pair_pin_input: String,
    pair_uri_input: String,
    current_qr: Option<QrPairingPayload>,
    current_qr_uri: String,
    doctor_report: Option<DoctorReport>,
    show_diagnostics: bool,
    vault_free_bytes: u64,
    active_transfers: HashMap<String, ActiveTransfer>,
    toast: Option<Toast>,
    startup_error: Option<String>,
    is_drag_hovering: bool,
    aurora_phase: f32,
    tick_count: u64,
}

impl std::fmt::Debug for QuickTransferApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuickTransferApp")
            .field("view", &self.view)
            .field("peers", &self.peers.len())
            .field("is_dark", &self.config.is_dark)
            .finish()
    }
}

/// All UI & async messages.
#[derive(Debug, Clone)]
pub enum Message {
    EngineStarted(Result<Arc<QuickTransferEngine>, String>),
    EngineNotice(String),
    Tick,
    ToggleTheme,
    OpenView(ActiveView),
    SelectPeer(String),
    ChatSearchChanged(String),
    SetChatFilter(ChatFilter),
    TogglePin { msg_id: String, pinned: bool },
    CopyText(String),
    ComposerChanged(String),
    SendChat,
    ChatSent(Result<String, String>),
    PickAndSendFile,
    PickAndSendFolder,
    SendPaths(Vec<PathBuf>),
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
    PickCustomVaultFolder,
    CustomVaultPicked(Option<PathBuf>),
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
    ToggleDiagnostics,
    RunDoctor,
    CopyFirewallCmd,
    WindowEvent(Event),
}

impl QuickTransferApp {
    pub fn boot() -> (Self, Task<Message>) {
        let config = DesktopConfig::load();
        let initial_root = config.vault_root.clone();

        let app = Self {
            engine: None,
            config,
            view: ActiveView::Connect,
            peers: Vec::new(),
            threads: HashMap::new(),
            messages: Vec::new(),
            chat_search: String::new(),
            chat_filter: ChatFilter::All,
            composer: String::new(),
            pair_addr_input: String::new(),
            pair_pin_input: String::new(),
            pair_uri_input: String::new(),
            current_qr: None,
            current_qr_uri: String::new(),
            doctor_report: None,
            show_diagnostics: false,
            vault_free_bytes: 0,
            active_transfers: HashMap::new(),
            toast: Some(Toast {
                text: "Starting QuickTransfer…".into(),
                expires_at: Instant::now() + Duration::from_secs(4),
            }),
            startup_error: None,
            is_drag_hovering: false,
            aurora_phase: 0.0,
            tick_count: 0,
        };

        (app, Self::start_engine_task(initial_root))
    }

    fn show_toast(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn start_engine_task(custom_root: Option<PathBuf>) -> Task<Message> {
        Task::perform(
            async move {
                let vault_root = custom_root.unwrap_or_else(Vault::default_root);
                let config = EngineConfig {
                    display_name: default_device_name(),
                    vault_root,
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
        )
    }

    pub fn title(&self) -> String {
        match &self.engine {
            Some(e) => format!("QuickTransfer — {}", e.identity.display_name),
            None => "QuickTransfer".to_owned(),
        }
    }

    pub fn theme(&self) -> Theme {
        Palette::from_dark(self.config.is_dark).to_iced_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // Silky 33ms (~30fps) ambient aurora drift; very light CPU/GPU footprint.
        let tick = time::every(Duration::from_millis(33)).map(|_| Message::Tick);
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
                                            "Saved {rel_path} ({})",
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
                                            "Connected to {}",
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
                let raw = if !self.chat_search.trim().is_empty() {
                    store
                        .search_chat_messages(peer_id, &self.chat_search, 200)
                        .unwrap_or_default()
                } else if self.chat_filter == ChatFilter::Pinned {
                    store.list_pinned_messages(peer_id).unwrap_or_default()
                } else {
                    store.list_chat_messages(peer_id, 200).unwrap_or_default()
                };

                self.messages = raw
                    .into_iter()
                    .filter(|m| match self.chat_filter {
                        ChatFilter::All | ChatFilter::Pinned => true,
                        ChatFilter::Files => m.kind == ChatMessageKind::File,
                        ChatFilter::Media => {
                            matches!(m.kind, ChatMessageKind::Image | ChatMessageKind::Video)
                        }
                        ChatFilter::Links => m.kind == ChatMessageKind::Url,
                    })
                    .map(|msg| {
                        let accessible_path =
                            store.resolve_accessible_path(&msg.msg_id).ok().flatten();
                        let has_vault_copy = msg
                            .vault_path
                            .as_deref()
                            .map(|p| std::path::Path::new(p).exists())
                            .unwrap_or(false);
                        let otp_code = if msg.kind == ChatMessageKind::Text {
                            extract_otp_code(&msg.body)
                        } else {
                            None
                        };
                        ChatRow {
                            msg,
                            accessible_path,
                            has_vault_copy,
                            otp_code,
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
                self.startup_error = None;
                self.engine = Some(engine.clone());
                self.doctor_report = Some(engine.doctor());
                self.regenerate_qr();
                self.reload_state();
                if let Some(first) = self.peers.first() {
                    self.view = ActiveView::Chat(first.device_id.clone());
                    self.reload_state();
                } else {
                    self.view = ActiveView::Connect;
                }
                self.show_toast("Ready on Wi-Fi · Encrypted TLS 1.3");
                Task::none()
            }
            Message::EngineStarted(Err(err)) => {
                self.startup_error = Some(err);
                self.show_toast("Pick a writable storage folder to continue");
                self.view = ActiveView::MyFiles;
                Task::none()
            }
            Message::EngineNotice(note) => {
                self.show_toast(note);
                self.reload_state();
                Task::none()
            }
            Message::Tick => {
                self.aurora_phase += 0.025;
                self.tick_count = self.tick_count.saturating_add(1);
                if let Some(t) = &self.toast {
                    if Instant::now() >= t.expires_at {
                        self.toast = None;
                    }
                }
                if self.engine.is_some() && self.tick_count.is_multiple_of(30) {
                    self.reload_state();
                }
                Task::none()
            }
            Message::ToggleTheme => {
                self.config.is_dark = !self.config.is_dark;
                self.config.save();
                Task::none()
            }
            Message::OpenView(view) => {
                self.view = view.clone();
                if view == ActiveView::Connect && self.current_qr.is_none() {
                    self.regenerate_qr();
                } else if view == ActiveView::Settings {
                    if let Some(engine) = &self.engine {
                        self.doctor_report = Some(engine.doctor());
                    }
                }
                self.reload_state();
                Task::none()
            }
            Message::SelectPeer(peer_id) => {
                self.view = ActiveView::Chat(peer_id);
                self.chat_search.clear();
                self.chat_filter = ChatFilter::All;
                self.reload_state();
                Task::none()
            }
            Message::ChatSearchChanged(val) => {
                self.chat_search = val;
                self.reload_state();
                Task::none()
            }
            Message::SetChatFilter(filter) => {
                self.chat_filter = filter;
                self.reload_state();
                Task::none()
            }
            Message::TogglePin { msg_id, pinned } => {
                if let Some(engine) = &self.engine {
                    if let Ok(store) = engine.storage.lock() {
                        let _ = store.set_chat_pinned(&msg_id, !pinned);
                    }
                }
                self.show_toast(if pinned { "Unpinned" } else { "Pinned to chat" });
                self.reload_state();
                Task::none()
            }
            Message::CopyText(val) => {
                let msg = write_clipboard_text(&val)
                    .map(|()| "Copied to clipboard!".to_owned())
                    .unwrap_or_else(|e| e);
                self.show_toast(msg);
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
                    self.show_toast("Connect and select a device first");
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.show_toast(format!("Can't reach {} right now", peer.display_name));
                    return Task::none();
                };
                self.composer.clear();
                Task::perform(
                    async move {
                        engine
                            .send_message(&peer, addr, &text)
                            .await
                            .map(|m| format!("{:?}", m.delivery_status))
                            .map_err(|e| e.to_string())
                    },
                    Message::ChatSent,
                )
            }
            Message::ChatSent(res) => {
                self.show_toast(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::PickAndSendFile => {
                if self.active_peer().is_none() {
                    self.show_toast("Select a device chat first");
                    return Task::none();
                }
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .pick_files()
                            .await
                            .map(|hs| hs.into_iter().map(|h| h.path().to_path_buf()).collect())
                            .unwrap_or_default()
                    },
                    Message::SendPaths,
                )
            }
            Message::PickAndSendFolder => {
                if self.active_peer().is_none() {
                    self.show_toast("Select a device chat first");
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
                    self.show_toast("Open a device chat before dropping files");
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.show_toast(format!("No address saved for {}", peer.display_name));
                    return Task::none();
                };
                self.show_toast(format!("Sending to {}…", peer.display_name));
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
                        Ok(format!("Done — {sent} sent, {skipped} skipped"))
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
                self.show_toast(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::PushClipboard => {
                let (Some(engine), Some(peer)) = (self.engine.clone(), self.active_peer()) else {
                    self.show_toast("Select a device first");
                    return Task::none();
                };
                let Some(addr) = Self::peer_addr(&peer) else {
                    self.show_toast("Can't reach this device right now");
                    return Task::none();
                };
                let text = match read_clipboard_text() {
                    Ok(t) => t,
                    Err(e) => {
                        self.show_toast(e);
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
                        .map(|()| "Pushed clipboard!".to_owned())
                        .map_err(|e| e.to_string())
                    },
                    Message::ClipboardResult,
                )
            }
            Message::ClipboardResult(res) => {
                self.show_toast(res.unwrap_or_else(|e| e));
                Task::none()
            }
            Message::OpenAttachment(path) => {
                if let Err(e) = open_target(&path) {
                    self.show_toast(e);
                }
                Task::none()
            }
            Message::ShowAttachmentInFolder(path) => {
                if let Err(e) = show_in_folder(std::path::Path::new(&path)) {
                    self.show_toast(e);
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
                            return Ok("Cancelled".to_owned());
                        };
                        let res = engine
                            .save_as(&msg_id, handle.path(), mode)
                            .map_err(|e| e.to_string())?;
                        Ok(match mode {
                            ExportMode::Copy => {
                                format!("Saved copy to {}", res.saved_path.display())
                            }
                            ExportMode::Move => {
                                format!("Moved to {} (still in chat!)", res.saved_path.display())
                            }
                        })
                    },
                    Message::SaveAsCompleted,
                )
            }
            Message::SaveAsCompleted(res) => {
                self.show_toast(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::OpenVaultFolder => {
                if let Some(engine) = &self.engine {
                    let _ = open_target(&engine.vault.root().to_string_lossy());
                }
                Task::none()
            }
            Message::PickCustomVaultFolder => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::CustomVaultPicked,
            ),
            Message::CustomVaultPicked(Some(folder)) => {
                self.config.vault_root = Some(folder.clone());
                self.config.save();
                self.show_toast(format!("Switching storage to {}…", folder.display()));
                Self::start_engine_task(Some(folder))
            }
            Message::CustomVaultPicked(None) => Task::none(),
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
                    Some(Ok(n)) => Ok(format!("Removed {n} old temporary file(s)")),
                    Some(Err(e)) => Err(e.to_string()),
                    None => Err("Storage busy — try again".into()),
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
                    .map_err(|_| "Storage busy".to_owned())
                    .and_then(|s| {
                        engine
                            .vault
                            .reclaim_exported_vault_copies(&s)
                            .map_err(|e| e.to_string())
                    });
                let msg = res.map(|(files, bytes)| {
                    format!(
                        "Freed {} ({files} copy/copies kept in your folders)",
                        format_bytes(bytes)
                    )
                });
                Task::done(Message::MaintenanceDone(msg))
            }
            Message::MaintenanceDone(res) => {
                self.show_toast(res.unwrap_or_else(|e| e));
                self.reload_state();
                Task::none()
            }
            Message::RefreshQr => {
                self.regenerate_qr();
                self.show_toast("Generated a fresh 6-digit code");
                Task::none()
            }
            Message::CopyQrUri => {
                let msg = write_clipboard_text(&self.current_qr_uri)
                    .map(|()| "Connect link copied!".to_owned())
                    .unwrap_or_else(|e| e);
                self.show_toast(msg);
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
                        self.show_toast(e.to_string());
                        return Task::none();
                    }
                };
                let pin = self.pair_pin_input.trim().to_owned();
                if pin.is_empty() {
                    self.show_toast("Enter the 6-digit code shown on the other device");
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
                        self.show_toast(e.to_string());
                        return Task::none();
                    }
                };
                let Some(first_ip) = payload.ip_list.first().cloned() else {
                    self.show_toast("Connect link has no IP address");
                    return Task::none();
                };
                let Ok(addr) = format!("{first_ip}:{}", payload.port).parse::<SocketAddr>() else {
                    self.show_toast("Invalid address inside link");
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
                        self.show_toast(format!("Connected to {}", peer.display_name));
                        self.view = ActiveView::Chat(peer.device_id);
                        self.reload_state();
                    }
                    Err(e) => self.show_toast(e),
                }
                Task::none()
            }
            Message::ToggleDiagnostics => {
                self.show_diagnostics = !self.show_diagnostics;
                if self.show_diagnostics {
                    if let Some(engine) = &self.engine {
                        self.doctor_report = Some(engine.doctor());
                    }
                }
                Task::none()
            }
            Message::RunDoctor => {
                if let Some(engine) = &self.engine {
                    self.doctor_report = Some(engine.doctor());
                    self.show_toast("Connection check refreshed");
                }
                Task::none()
            }
            Message::CopyFirewallCmd => {
                if let Some(report) = &self.doctor_report {
                    let msg = write_clipboard_text(&report.firewall_command)
                        .map(|()| "Firewall command copied!".to_owned())
                        .unwrap_or_else(|e| e);
                    self.show_toast(msg);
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
        let p = Palette::from_dark(self.config.is_dark);

        let bg = canvas(BottleGreenAurora {
            phase: self.aurora_phase,
            palette: p,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let main_content = match &self.view {
            ActiveView::Chat(_) => self.view_chat(p),
            ActiveView::Connect => self.view_connect(p),
            ActiveView::MyFiles => self.view_my_files(p),
            ActiveView::Settings => self.view_settings(p),
        };

        let layout = row![
            self.view_sidebar(p),
            container(main_content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(24),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let mut layers: Vec<Element<'_, Message>> = vec![bg.into(), layout.into()];

        // Floating auto-dismiss toast pill in top-right corner!
        if let Some(t) = &self.toast {
            layers.push(
                container(
                    row![
                        horizontal_space(),
                        container(
                            row![
                                text("●").size(8).color(p.accent),
                                text(t.text.clone()).size(12).color(p.text_primary),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 16])
                        .style(toast_style(p)),
                    ]
                    .padding([16, 22]),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            );
        }

        // Backdrop dimming / scrim behind Drag-and-Drop overlay!
        if self.is_drag_hovering {
            layers.push(
                container(
                    container(
                        column![
                            text("Drop files or folders to beam")
                                .size(26)
                                .color(p.accent),
                            text("Direct encrypted Wi-Fi · Zero zipping · Resumes on drop")
                                .size(13)
                                .color(p.text_secondary),
                        ]
                        .spacing(8)
                        .align_x(Alignment::Center),
                    )
                    .padding(44)
                    .style(drop_card_style(p)),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(scrim_overlay(p))
                .into(),
            );
        }

        stack(layers).into()
    }

    fn view_sidebar(&self, p: Palette) -> Element<'_, Message> {
        // Gentle pulsing alpha on the live status dot!
        let pulse = 0.55 + 0.45 * (self.aurora_phase * 1.8).sin();
        let status_dot = if self.engine.is_some() {
            iced::Color::from_rgba(p.success.r, p.success.g, p.success.b, pulse)
        } else if self.startup_error.is_some() {
            p.danger
        } else {
            p.warning
        };
        let status_text = if self.engine.is_some() {
            "Ready on Wi-Fi"
        } else if self.startup_error.is_some() {
            "Pick storage folder"
        } else {
            "Starting…"
        };

        let header = row![
            container(text("QT").size(13).color(p.text_on_accent))
                .padding([7, 10])
                .style(badge_style(p.accent, p.text_on_accent)),
            column![
                text("QuickTransfer").size(17).color(p.text_primary),
                row![
                    text("●").size(9).color(status_dot),
                    text(status_text).size(11).color(p.text_muted),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            ]
            .spacing(1),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding([20, 16]);

        let mut peer_list = Column::new().spacing(5);
        if self.peers.is_empty() {
            peer_list = peer_list.push(
                container(
                    text("No devices connected yet.")
                        .size(12)
                        .color(p.text_muted),
                )
                .padding([8, 12]),
            );
        } else {
            for peer in &self.peers {
                let is_selected = self.view == ActiveView::Chat(peer.device_id.clone());
                let sub = self
                    .threads
                    .get(&peer.device_id)
                    .map(|t| format!("{} · {}", peer.platform.as_str(), format_bytes(t.vault_bytes)))
                    .unwrap_or_else(|| peer.platform.as_str().to_owned());

                peer_list = peer_list.push(
                    button(
                        column![
                            row![
                                text("●").size(8).color(p.success),
                                text(peer.display_name.clone())
                                    .size(14)
                                    .color(if is_selected { p.accent } else { p.text_primary }),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                            text(sub).size(11).color(p.text_muted),
                        ]
                        .spacing(2),
                    )
                    .width(Length::Fill)
                    .padding([10, 13])
                    .style(nav_button(p, is_selected))
                    .on_press(Message::SelectPeer(peer.device_id.clone())),
                );
            }
        }

        let nav = column![
            button(
                text("+  Connect Device")
                    .size(13)
                    .color(p.text_on_accent),
            )
            .width(Length::Fill)
            .padding([11, 14])
            .style(primary_button(p))
            .on_press(Message::OpenView(ActiveView::Connect)),
            button(text("My Files").size(13).color(if self.view == ActiveView::MyFiles {
                p.accent
            } else {
                p.text_secondary
            }))
            .width(Length::Fill)
            .padding([10, 14])
            .style(nav_button(p, self.view == ActiveView::MyFiles))
            .on_press(Message::OpenView(ActiveView::MyFiles)),
            button(text("Settings").size(13).color(if self.view == ActiveView::Settings {
                p.accent
            } else {
                p.text_secondary
            }))
            .width(Length::Fill)
            .padding([10, 14])
            .style(nav_button(p, self.view == ActiveView::Settings))
            .on_press(Message::OpenView(ActiveView::Settings)),
        ]
        .spacing(7)
        .padding([14, 12]);

        container(
            column![
                header,
                container(text("DEVICES").size(10).color(p.text_muted)).padding([4, 16]),
                scrollable(peer_list.padding([4, 10])).height(Length::Fill),
                nav,
            ]
            .height(Length::Fill),
        )
        .width(256)
        .height(Length::Fill)
        .style(frosted_sidebar(p))
        .into()
    }

    fn view_chat(&self, p: Palette) -> Element<'_, Message> {
        let Some(peer) = self.active_peer() else {
            return container(
                container(
                    column![
                        text("Send files like chatting")
                            .size(28)
                            .color(p.text_primary),
                        text("Direct encrypted Wi-Fi · Zero compression · Resumes automatically")
                            .size(14)
                            .color(p.text_secondary),
                        vertical_space().height(6),
                        button(text("Connect a Device").size(14).color(p.text_on_accent))
                            .padding([12, 24])
                            .style(primary_button(p))
                            .on_press(Message::OpenView(ActiveView::Connect)),
                    ]
                    .spacing(12)
                    .align_x(Alignment::Center),
                )
                .padding(44)
                .style(frosted_bento(p, true)),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
        };

        let filter_row = row![
            button(text("All").size(11)).padding([5, 11]).style(chip_button(p, self.chat_filter == ChatFilter::All)).on_press(Message::SetChatFilter(ChatFilter::All)),
            button(text("Files").size(11)).padding([5, 11]).style(chip_button(p, self.chat_filter == ChatFilter::Files)).on_press(Message::SetChatFilter(ChatFilter::Files)),
            button(text("Media").size(11)).padding([5, 11]).style(chip_button(p, self.chat_filter == ChatFilter::Media)).on_press(Message::SetChatFilter(ChatFilter::Media)),
            button(text("Links").size(11)).padding([5, 11]).style(chip_button(p, self.chat_filter == ChatFilter::Links)).on_press(Message::SetChatFilter(ChatFilter::Links)),
            button(text("Pinned").size(11)).padding([5, 11]).style(chip_button(p, self.chat_filter == ChatFilter::Pinned)).on_press(Message::SetChatFilter(ChatFilter::Pinned)),
            horizontal_space(),
            text_input("Search chat…", &self.chat_search)
                .width(190)
                .padding([6, 11])
                .size(12)
                .style(frosted_input(p))
                .on_input(Message::ChatSearchChanged),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let header = container(
            column![
                row![
                    column![
                        text(peer.display_name.clone()).size(20).color(p.text_primary),
                        text(format!("{} · Encrypted Wi-Fi (TLS 1.3 + Auth Token)", peer.platform.as_str()))
                            .size(11)
                            .color(p.text_muted),
                    ]
                    .spacing(2),
                    horizontal_space(),
                    button(text("Send Clipboard").size(12).color(p.text_primary))
                        .padding([7, 14])
                        .style(chip_button(p, false))
                        .on_press(Message::PushClipboard),
                ]
                .align_y(Alignment::Center),
                filter_row,
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .padding([14, 18])
        .style(frosted_card(p));

        let mut list = Column::new().spacing(10).width(Length::Fill);
        if self.messages.is_empty() {
            list = list.push(
                container(
                    text(if !self.chat_search.is_empty() || self.chat_filter != ChatFilter::All {
                        "No messages match this filter."
                    } else {
                        "Say hi or drag & drop any file or folder right here."
                    })
                    .size(13)
                    .color(p.text_muted),
                )
                .width(Length::Fill)
                .padding(52)
                .center_x(Length::Fill),
            );
        } else {
            for row_item in &self.messages {
                let m = &row_item.msg;
                let is_self = m.direction == TransferDirection::Send;
                let txt_primary = if is_self { iced::Color::WHITE } else { p.text_primary };
                let txt_muted = if is_self {
                    iced::Color::from_rgba8(236, 253, 245, 0.78)
                } else {
                    p.text_muted
                };
                let is_attachment = matches!(
                    m.kind,
                    ChatMessageKind::File | ChatMessageKind::Image | ChatMessageKind::Video
                );

                let pin_btn = button(text(if m.is_pinned { "Unpin" } else { "Pin" }).size(10))
                    .padding([3, 9])
                    .style(chip_button(p, m.is_pinned))
                    .on_press(Message::TogglePin {
                        msg_id: m.msg_id.clone(),
                        pinned: m.is_pinned,
                    });

                let content: Element<'_, Message> = if is_attachment {
                    let fname = m.original_filename.clone().unwrap_or_else(|| m.body.clone());
                    let size_lbl = m.total_bytes.map(format_bytes).unwrap_or_default();
                    let loc_lbl = if row_item.has_vault_copy {
                        "In My Files"
                    } else if row_item.accessible_path.is_some() {
                        "Moved (linked in chat)"
                    } else {
                        "File not found"
                    };

                    let mut actions = Row::new().spacing(6).align_y(Alignment::Center);
                    if let Some(path) = &row_item.accessible_path {
                        actions = actions
                            .push(button(text("Open").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::OpenAttachment(path.clone())))
                            .push(button(text("Show").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::ShowAttachmentInFolder(path.clone())))
                            .push(button(text("Save Copy").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::SaveAs { msg_id: m.msg_id.clone(), filename: fname.clone(), mode: ExportMode::Copy }));
                        if row_item.has_vault_copy {
                            actions = actions.push(button(text("Move…").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::SaveAs { msg_id: m.msg_id.clone(), filename: fname.clone(), mode: ExportMode::Move }));
                        }
                    }
                    actions = actions.push(pin_btn);

                    column![
                        row![
                            container(text(m.kind.as_str().to_uppercase()).size(10).color(p.accent))
                                .padding([2, 8])
                                .style(badge_style(p.accent_soft, p.accent)),
                            text(size_lbl).size(11).color(txt_muted),
                            if m.is_pinned { text("· Pinned").size(10).color(p.accent) } else { text("").size(10) },
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        text(fname).size(15).color(txt_primary),
                        text(loc_lbl).size(11).color(txt_muted),
                        actions,
                    ]
                    .spacing(6)
                    .into()
                } else {
                    let mut quick_row = Row::new().spacing(6).align_y(Alignment::Center);
                    quick_row = quick_row.push(
                        button(text("Copy").size(10))
                            .padding([3, 9])
                            .style(chip_button(p, false))
                            .on_press(Message::CopyText(m.body.clone())),
                    );
                    if let Some(otp) = &row_item.otp_code {
                        quick_row = quick_row.push(
                            button(text(format!("Copy OTP {otp}")).size(10).color(p.text_on_accent))
                                .padding([4, 10])
                                .style(primary_button(p))
                                .on_press(Message::CopyText(otp.clone())),
                        );
                    }
                    quick_row = quick_row.push(pin_btn);

                    column![
                        text(m.body.clone()).size(14).color(txt_primary),
                        row![
                            quick_row,
                            horizontal_space(),
                            text(format!("{:?}", m.delivery_status)).size(10).color(txt_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(6)
                    .into()
                };

                let bubble = container(content)
                    .max_width(540)
                    .padding([12, 15])
                    .style(frosted_bubble(p, is_self, m.is_pinned));

                let aligned = if is_self {
                    row![horizontal_space(), bubble]
                } else {
                    row![bubble, horizontal_space()]
                };
                list = list.push(aligned);
            }
        }

        let mut active_col = Column::new().spacing(6);
        for t in self.active_transfers.values() {
            let frac = if t.total == 0 { 1.0 } else { t.sent as f32 / t.total as f32 };
            active_col = active_col.push(
                container(
                    column![
                        row![
                            text(t.rel_path.clone()).size(12).color(p.text_primary),
                            horizontal_space(),
                            text(format!("{:.0}%{}", frac * 100.0, if t.speed_bps > 0.0 { format!(" · {}", format_speed(t.speed_bps)) } else { String::new() }))
                                .size(12)
                                .color(p.accent),
                        ],
                        progress_bar(0.0..=1.0, frac).height(6),
                    ]
                    .spacing(5),
                )
                .padding([10, 14])
                .style(frosted_card(p)),
            );
        }

        let composer = container(
            row![
                button(text("File").size(12)).padding([9, 13]).style(chip_button(p, false)).on_press(Message::PickAndSendFile),
                button(text("Folder").size(12)).padding([9, 13]).style(chip_button(p, false)).on_press(Message::PickAndSendFolder),
                text_input("Type a message or paste a link…", &self.composer)
                    .padding([10, 13])
                    .style(frosted_input(p))
                    .on_input(Message::ComposerChanged)
                    .on_submit(Message::SendChat),
                button(text("Send").size(13).color(p.text_on_accent))
                    .padding([10, 20])
                    .style(primary_button(p))
                    .on_press(Message::SendChat),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([12, 14])
        .style(frosted_card(p));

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

    fn view_connect(&self, p: Palette) -> Element<'_, Message> {
        let pin = self
            .current_qr
            .as_ref()
            .map(|q| q.one_time_pin.clone())
            .unwrap_or_else(|| "------".into());
        let ips = list_lan_ipv4_strings();
        let port = self.engine.as_ref().map(|e| e.bound_addr.port()).unwrap_or(DEFAULT_PORT);

        let qr_widget: Element<'_, Message> = if !self.current_qr_uri.is_empty() {
            container(canvas(QrCanvas { payload: self.current_qr_uri.clone() }).width(204).height(204))
                .padding(10)
                .style(frosted_card(p))
                .into()
        } else {
            text("Waiting for storage folder…").color(p.text_muted).into()
        };

        let left = container(
            column![
                text("Scan on Your Phone").size(20).color(p.text_primary),
                text("Pairs over encrypted TLS 1.3 with a 256-bit private key.")
                    .size(12)
                    .color(p.text_muted),
                qr_widget,
                text(format!("Code: {pin}")).size(26).color(p.accent),
                text(format!("{} · Port {port}", if ips.is_empty() { "Connect to Wi-Fi".into() } else { ips.join(", ") }))
                    .size(12)
                    .color(p.text_muted),
                row![
                    button(text("Copy Link").size(12).color(p.text_on_accent)).padding([9, 16]).style(primary_button(p)).on_press(Message::CopyQrUri),
                    button(text("New Code").size(12)).padding([9, 16]).style(chip_button(p, false)).on_press(Message::RefreshQr),
                ]
                .spacing(8),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::FillPortion(1))
        .padding(24)
        .style(frosted_bento(p, true));

        let right = container(
            column![
                text("Enter a Code").size(20).color(p.text_primary),
                text("Type the address and 6-digit code shown on the other screen.")
                    .size(12)
                    .color(p.text_muted),
                text_input("192.168.1.42:53318", &self.pair_addr_input)
                    .padding([11, 13])
                    .style(frosted_input(p))
                    .on_input(Message::PairAddrChanged),
                text_input("6-digit code", &self.pair_pin_input)
                    .padding([11, 13])
                    .style(frosted_input(p))
                    .on_input(Message::PairPinChanged)
                    .on_submit(Message::SubmitPairManual),
                button(text("Connect").size(13).color(p.text_on_accent))
                    .padding([11, 20])
                    .style(primary_button(p))
                    .on_press(Message::SubmitPairManual),
                vertical_space().height(12),
                text("Or paste a connect link").size(12).color(p.text_muted),
                text_input("quicktransfer://pair?data=...", &self.pair_uri_input)
                    .padding([11, 13])
                    .style(frosted_input(p))
                    .on_input(Message::PairUriChanged)
                    .on_submit(Message::SubmitPairUri),
                button(text("Connect via Link").size(12))
                    .padding([9, 16])
                    .style(chip_button(p, false))
                    .on_press(Message::SubmitPairUri),
            ]
            .spacing(10),
        )
        .width(Length::FillPortion(1))
        .padding(24)
        .style(frosted_bento(p, false));

        column![
            text("Connect Device").size(26).color(p.text_primary),
            row![left, right].spacing(18),
        ]
        .spacing(16)
        .into()
    }

    fn view_my_files(&self, p: Palette) -> Element<'_, Message> {
        let mut content = Column::new().spacing(14);

        if let Some(err) = &self.startup_error {
            content = content.push(
                container(
                    column![
                        text("Storage Folder Needs Permission").size(17).color(p.danger),
                        text(format!("QuickTransfer couldn't write to the default folder ({err}). Pick any writable folder on your PC."))
                            .size(13)
                            .color(p.text_secondary),
                        button(text("Choose Storage Folder…").size(13).color(p.text_on_accent))
                            .padding([10, 20])
                            .style(primary_button(p))
                            .on_press(Message::PickCustomVaultFolder),
                    ]
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding(22)
                .style(frosted_bento(p, true)),
            );
        } else {
            let vault_path = self
                .engine
                .as_ref()
                .map(|e| e.vault.root().display().to_string())
                .unwrap_or_default();

            // Balanced Bento Grid!
            let bento_top = row![
                container(
                    column![
                        text("AVAILABLE SPACE").size(10).color(p.text_muted),
                        text(format_bytes(self.vault_free_bytes)).size(30).color(p.accent),
                        text("Dedicated QuickTransfer Vault").size(12).color(p.text_secondary),
                    ]
                    .spacing(6),
                )
                .width(Length::FillPortion(1))
                .padding(22)
                .style(frosted_bento(p, true)),
                container(
                    column![
                        text("ACTIVE FOLDER").size(10).color(p.text_muted),
                        text(vault_path).size(12).color(p.text_primary),
                        row![
                            button(text("Open Folder").size(12).color(p.text_on_accent)).padding([8, 14]).style(primary_button(p)).on_press(Message::OpenVaultFolder),
                            button(text("Change Folder…").size(12)).padding([8, 14]).style(chip_button(p, false)).on_press(Message::PickCustomVaultFolder),
                        ]
                        .spacing(8),
                    ]
                    .spacing(10),
                )
                .width(Length::FillPortion(2))
                .padding(22)
                .style(frosted_bento(p, false)),
            ]
            .spacing(14);

            let bento_actions = row![
                container(
                    row![
                        column![
                            text("Free Up Space").size(14).color(p.text_primary),
                            text("Remove Vault copies already saved to your folders.").size(11).color(p.text_muted),
                        ]
                        .spacing(2),
                        horizontal_space(),
                        button(text("Reclaim").size(12)).padding([7, 14]).style(chip_button(p, false)).on_press(Message::ReclaimVault),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::FillPortion(1))
                .padding(18)
                .style(frosted_bento(p, false)),
                container(
                    row![
                        column![
                            text("Clean Temp Files").size(14).color(p.text_primary),
                            text("Delete orphaned partial files older than 7 days.").size(11).color(p.text_muted),
                        ]
                        .spacing(2),
                        horizontal_space(),
                        button(text("Clean").size(12)).padding([7, 14]).style(chip_button(p, false)).on_press(Message::CleanupVault),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::FillPortion(1))
                .padding(18)
                .style(frosted_bento(p, false)),
            ]
            .spacing(14);

            content = content.push(bento_top).push(bento_actions);
        }

        let mut breakdown = Column::new().spacing(8);
        for t in self.threads.values() {
            breakdown = breakdown.push(
                container(
                    row![
                        text(t.peer_name.clone()).size(14).color(p.text_primary),
                        horizontal_space(),
                        text(format!("{} items · {}", t.message_count, format_bytes(t.vault_bytes)))
                            .size(13)
                            .color(p.accent),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([12, 18])
                .style(frosted_card(p)),
            );
        }

        column![
            text("My Files").size(26).color(p.text_primary),
            content,
            text("Space by Device").size(15).color(p.text_primary),
            scrollable(breakdown).height(Length::Fill),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings(&self, p: Palette) -> Element<'_, Message> {
        let appearance_card = container(
            row![
                column![
                    text("Appearance").size(15).color(p.text_primary),
                    text(if self.config.is_dark { "Bottle Green Dark Glass" } else { "Misty Sage Light Glass" })
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                button(text(if self.config.is_dark { "Switch to Light" } else { "Switch to Dark" }).size(12))
                    .padding([8, 16])
                    .style(chip_button(p, false))
                    .on_press(Message::ToggleTheme),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(18)
        .style(frosted_card(p));

        let storage_card = container(
            row![
                column![
                    text("Storage Folder").size(15).color(p.text_primary),
                    text(self.engine.as_ref().map(|e| e.vault.root().display().to_string()).unwrap_or_else(|| "Not configured".into()))
                        .size(12)
                        .color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                button(text("Change…").size(12)).padding([8, 16]).style(chip_button(p, false)).on_press(Message::PickCustomVaultFolder),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(18)
        .style(frosted_card(p));

        let mut adv_col = Column::new().spacing(10).push(
            row![
                column![
                    text("Troubleshoot Connection").size(15).color(p.text_primary),
                    text("Only needed if devices can't find each other on Wi-Fi.").size(12).color(p.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                button(text(if self.show_diagnostics { "Hide" } else { "Run Check" }).size(12))
                    .padding([8, 16])
                    .style(chip_button(p, self.show_diagnostics))
                    .on_press(Message::ToggleDiagnostics),
            ]
            .align_y(Alignment::Center),
        );

        if self.show_diagnostics {
            if let Some(report) = &self.doctor_report {
                for c in &report.checks {
                    let (tag, col) = match c.status {
                        CheckStatus::Pass => ("OK", p.success),
                        CheckStatus::Warn => ("CHECK", p.warning),
                        CheckStatus::Fail => ("ISSUE", p.danger),
                    };
                    adv_col = adv_col.push(
                        row![
                            container(text(tag).size(10).color(col))
                                .padding([2, 8])
                                .style(badge_style(iced::Color::from_rgba(col.r, col.g, col.b, 0.16), col)),
                            text(c.name.clone()).size(13).color(p.text_primary),
                            horizontal_space(),
                            text(c.detail.clone()).size(12).color(p.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    );
                }
                adv_col = adv_col.push(
                    row![
                        text(format!("Firewall: {}", report.firewall_command)).size(11).color(p.accent),
                        horizontal_space(),
                        button(text("Copy").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::CopyFirewallCmd),
                        button(text("Refresh").size(11)).padding([5, 11]).style(chip_button(p, false)).on_press(Message::RunDoctor),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            if let Some(engine) = &self.engine {
                adv_col = adv_col.push(
                    text(format!(
                        "Device ID: {} · Cert: {}",
                        &engine.identity.device_id[..8.min(engine.identity.device_id.len())],
                        short_fingerprint(&engine.identity.cert_sha256)
                    ))
                    .size(11)
                    .color(p.text_muted),
                );
            }
        }

        column![
            text("Settings").size(26).color(p.text_primary),
            appearance_card,
            storage_card,
            container(adv_col).width(Length::Fill).padding(18).style(frosted_card(p)),
        ]
        .spacing(12)
        .into()
    }
}
