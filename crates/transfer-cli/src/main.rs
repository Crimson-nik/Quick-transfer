//! QuickTransfer headless CLI (`quicktransfer`).

use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    pair_with_peer, send_clipboard, send_directory, send_file, short_fingerprint, CheckStatus,
    EngineConfig, EngineEvent, QuickTransferEngine, SendOptions, Vault,
};
use transfer_discovery::{
    list_lan_ipv4_strings, parse_manual_addr, scan_local_subnets_for_port,
    should_show_ap_isolation_hint,
};
use transfer_protocol::{
    ClipboardKind, ClipboardPayload, ConflictPolicy, QrPairingPayload, DEFAULT_PORT,
};
use transfer_storage::{ExportMode, Storage, TransferDirection, TrustedPeer};

#[derive(Debug, Parser)]
#[command(
    name = "quicktransfer",
    version,
    about = "Fast, encrypted, resumable LAN file transfer with dedicated Vault & device chat."
)]
struct Cli {
    /// Custom Vault directory (defaults to OS app-data QuickTransfer/vault).
    #[arg(long, global = true)]
    vault: Option<PathBuf>,

    /// Local display name shown to nearby peers.
    #[arg(long, global = true, default_value = "QuickTransfer-PC")]
    name: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Start receiving files, chat messages, and clipboard pushes over TLS 1.3.
    Recv {
        /// Port to bind (falls back to an ephemeral port if busy).
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
    },
    /// Pair with another device using its IP:PORT + 6-digit PIN, or a pairing URI.
    Pair {
        /// Peer address (IP:PORT or IP).
        addr: Option<String>,
        /// 6-digit one-time pairing PIN shown on the receiver.
        #[arg(long)]
        pin: Option<String>,
        /// Shareable `quicktransfer://pair?data=...` URI or JSON payload.
        #[arg(long)]
        uri: Option<String>,
    },
    /// Send a file to a paired peer (auto-resumes interrupted transfers!).
    Send {
        /// Paired device name/ID, or explicit IP:PORT.
        peer: String,
        /// Path to the local file to send.
        file: PathBuf,
        /// Optional bandwidth cap in MiB/s.
        #[arg(long)]
        cap_mbps: Option<f64>,
    },
    /// Send an entire folder (small files bundled automatically; large files resumable!).
    SendDir {
        /// Paired device name/ID, or explicit IP:PORT.
        peer: String,
        /// Folder path to send recursively.
        dir: PathBuf,
        /// Optional bandwidth cap in MiB/s for large files.
        #[arg(long)]
        cap_mbps: Option<f64>,
    },
    /// Discover QuickTransfer devices on the LAN (with optional subnet scan fallback).
    Discover {
        /// Wait time in seconds for mDNS/UDP discovery.
        #[arg(long, default_value_t = 4)]
        wait_secs: u64,
        /// Also perform a bounded `/24` TCP port sweep (helps bypass blocked multicast).
        #[arg(long, default_value_t = false)]
        scan_subnet: bool,
        /// Target port for subnet scanning.
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
    },
    /// Re-link a chat message to an externally moved/renamed file.
    Relocate {
        /// Chat message ID.
        msg_id: String,
        /// New existing file path on disk.
        new_path: PathBuf,
    },
    /// Send an encrypted chat message (or URL) to a paired peer.
    Msg {
        /// Paired device name/ID, or explicit IP:PORT.
        peer: String,
        /// Message text or URL.
        text: Vec<String>,
    },
    /// View chat threads or messages with a specific peer.
    Chat {
        /// Optional peer ID or display name to open its thread.
        peer: Option<String>,
        /// Maximum messages to display.
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
    /// Smart "Save As" export from a chat message's Vault file (stays accessible in chat!).
    SaveAs {
        /// Chat message ID (shown in `quicktransfer chat <peer>`).
        msg_id: String,
        /// Destination file path.
        dest: PathBuf,
        /// Move the file out of the Vault instead of keeping a Vault copy.
        #[arg(long, default_value_t = false)]
        r#move: bool,
    },
    /// Push text or a URL to a paired peer's clipboard.
    Clipboard {
        /// Paired device name/ID, or explicit IP:PORT.
        peer: String,
        /// Text or URL to push.
        text: Vec<String>,
    },
    /// List paired trusted devices.
    Devices,
    /// Show recent transfer jobs (including paused/resumable jobs).
    Status {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Show dedicated QuickTransfer Vault path, free space, per-peer usage, and maintenance.
    Vault {
        /// Delete orphaned `.part` staging files older than 7 days.
        #[arg(long, default_value_t = false)]
        cleanup: bool,
        /// Free Vault space for files that already have a live external "Save As" export.
        #[arg(long, default_value_t = false)]
        reclaim_exported: bool,
    },
    /// Run network, port, multicast, firewall, and Vault diagnostics.
    Doctor {
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    if let Err(err) = run().await {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let cli = Cli::parse();
    let vault_root = cli.vault.unwrap_or_else(Vault::default_root);

    match cli.command {
        Commands::Recv { port } => {
            let engine = QuickTransferEngine::start(EngineConfig {
                display_name: cli.name,
                vault_root,
                listen_port: port,
                default_auto_accept: true,
                enable_discovery: true,
            })
            .await
            .map_err(|e| e.to_string())?;

            let qr = engine.generate_pairing_qr();
            let uri = qr.to_uri().unwrap_or_default();
            let ips = list_lan_ipv4_strings();

            println!("QuickTransfer Receiver Ready");
            println!("  Device      : {} ({})", engine.identity.display_name, short_fingerprint(&engine.identity.cert_sha256));
            println!("  Vault       : {}", engine.vault.root().display());
            println!("  Listen Port : {}", engine.bound_addr.port());
            if !ips.is_empty() {
                println!("  LAN IP(s)   : {}", ips.join(", "));
            }
            println!("  Pairing PIN : {}", qr.one_time_pin);
            println!("  Pairing URI : {uri}");
            println!("\nWaiting for incoming chats, clipboard pushes, and files (Ctrl+C to stop)...");

            let mut rx = engine.subscribe();
            let ctrl_c = tokio::signal::ctrl_c();
            tokio::pin!(ctrl_c);

            loop {
                tokio::select! {
                    _ = &mut ctrl_c => {
                        println!("\nShutting down cleanly...");
                        break;
                    }
                    evt = rx.recv() => {
                        match evt {
                            Ok(EngineEvent::PeerPaired { peer }) => {
                                println!("[PAIRED] {} ({})", peer.display_name, short_fingerprint(&peer.cert_sha256));
                            }
                            Ok(EngineEvent::ChatMessageReceived { message }) => {
                                println!("[CHAT] {}: {}  (id: {})", message.peer_name, message.body, &message.msg_id[..8.min(message.msg_id.len())]);
                            }
                            Ok(EngineEvent::ClipboardReceived { peer_name, preview, .. }) => {
                                println!("[CLIPBOARD] {peer_name}: {preview}");
                            }
                            Ok(EngineEvent::TransferCompleted { rel_path, total_bytes, vault_path, msg_id, .. }) => {
                                println!(
                                    "[RECEIVED] {rel_path} ({}) -> {vault_path}  (msg_id: {})",
                                    format_bytes(total_bytes),
                                    msg_id.unwrap_or_else(|| "-".into())
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }
            engine.shutdown().await;
        }

        Commands::Pair { addr, pin, uri } => {
            let engine = QuickTransferEngine::start(EngineConfig {
                display_name: cli.name,
                vault_root,
                listen_port: 0,
                default_auto_accept: true,
                enable_discovery: false,
            })
            .await
            .map_err(|e| e.to_string())?;

            let (target_addr, pin_val, expected_fp) = if let Some(u) = uri {
                let payload = QrPairingPayload::parse(&u).map_err(|e| e.to_string())?;
                let first_ip = payload
                    .ip_list
                    .first()
                    .ok_or_else(|| "Pairing URI contains no IP addresses.".to_owned())?;
                let target: SocketAddr = format!("{first_ip}:{}", payload.port)
                    .parse()
                    .map_err(|e| format!("Invalid address in URI: {e}"))?;
                (target, payload.one_time_pin, Some(payload.cert_sha256))
            } else {
                let addr_str = addr.ok_or_else(|| "Provide <ADDR> and --pin <PIN>, or --uri <URI>.".to_owned())?;
                let pin_val = pin.ok_or_else(|| "Provide --pin <6-digit PIN>.".to_owned())?;
                let target = parse_manual_addr(&addr_str, DEFAULT_PORT).map_err(|e| e.to_string())?;
                (target, pin_val, None)
            };

            let peer = pair_with_peer(
                &engine.identity,
                &engine.storage,
                target_addr,
                &pin_val,
                expected_fp.as_deref(),
            )
            .await
            .map_err(|e| e.to_string())?;

            println!(
                "Paired with '{}' ({}) — pinned {}",
                peer.display_name,
                peer.device_id,
                short_fingerprint(&peer.cert_sha256)
            );
            engine.shutdown().await;
        }

        Commands::Send { peer, file, cap_mbps } => {
            let engine = start_client_engine(&cli.name, vault_root).await?;
            let (trusted, addr) = resolve_peer_and_addr(&engine, &peer)?;
            let cap_bps = cap_mbps.map(|m| (m * 1024.0 * 1024.0) as u64);

            let res = send_file(
                &engine.identity,
                &engine.storage,
                &trusted,
                addr,
                &file,
                None,
                SendOptions {
                    conflict_policy: ConflictPolicy::AutoRename,
                    bandwidth_cap_bps: cap_bps,
                    ..Default::default()
                },
                CancellationToken::new(),
                |p| {
                    let pct = if p.total_bytes == 0 {
                        100.0
                    } else {
                        (p.bytes_sent as f64 / p.total_bytes as f64) * 100.0
                    };
                    let mbps = p.bytes_per_sec / (1024.0 * 1024.0);
                    eprint!("\r  Sending {}  {:5.1}%  ({}/{})  {:5.1} MiB/s", p.rel_path, pct, format_bytes(p.bytes_sent), format_bytes(p.total_bytes), mbps);
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            eprintln!();

            if res.skipped_duplicate {
                println!("Skipped duplicate '{}' (already verified in receiver's Vault).", res.rel_path);
            } else if res.resumed_bytes > 0 {
                println!(
                    "Done '{}' — resumed {} and verified BLAKE3.",
                    res.rel_path,
                    format_bytes(res.resumed_bytes)
                );
            } else {
                println!("Done '{}' ({}) — verified BLAKE3.", res.rel_path, format_bytes(res.total_bytes));
            }
            engine.shutdown().await;
        }

        Commands::SendDir {
            peer,
            dir,
            cap_mbps,
        } => {
            let engine = start_client_engine(&cli.name, vault_root).await?;
            let (trusted, addr) = resolve_peer_and_addr(&engine, &peer)?;
            let cap_bps = cap_mbps.map(|m| (m * 1024.0 * 1024.0) as u64);
            let summary = send_directory(
                &engine.identity,
                &engine.storage,
                &trusted,
                addr,
                &dir,
                SendOptions {
                    conflict_policy: ConflictPolicy::AutoRename,
                    bandwidth_cap_bps: cap_bps,
                    ..Default::default()
                },
                CancellationToken::new(),
                |p| {
                    let pct = if p.total_bytes == 0 {
                        100.0
                    } else {
                        (p.bytes_sent as f64 / p.total_bytes as f64) * 100.0
                    };
                    eprint!("\r  Streaming {} {:5.1}%", p.rel_path, pct);
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            eprintln!();
            println!(
                "Folder done ({} total): bundled={} (skipped={}), large={} (skipped={}), failed={}",
                summary.total_files,
                summary.bundled_received,
                summary.bundled_skipped,
                summary.large_files_sent,
                summary.large_files_skipped,
                summary.failed_files
            );
            engine.shutdown().await;
        }

        Commands::Discover {
            wait_secs,
            scan_subnet,
            port,
        } => {
            let engine = QuickTransferEngine::start(EngineConfig {
                display_name: cli.name,
                vault_root,
                listen_port: 0,
                default_auto_accept: true,
                enable_discovery: true,
            })
            .await
            .map_err(|e| e.to_string())?;

            println!("Scanning LAN for QuickTransfer peers ({wait_secs}s)...");
            tokio::time::sleep(std::time::Duration::from_secs(wait_secs)).await;
            let peers = engine.discovered_peers();
            if peers.is_empty() {
                if should_show_ap_isolation_hint(wait_secs, 0) {
                    println!("No peers found via mDNS/UDP (router AP isolation may be active).");
                    println!("Tip: try `--scan-subnet`, use Phone Hotspot, or pair via QR/URI.");
                } else {
                    println!("No peers discovered yet.");
                }
            } else {
                for p in &peers {
                    println!(
                        "  {} [{}] {}:{} (via {}, fp={})",
                        p.display_name,
                        p.platform.as_str(),
                        p.ip,
                        p.port,
                        p.source,
                        short_fingerprint(&p.cert_sha256)
                    );
                }
            }

            if scan_subnet {
                println!("Sweeping local /24 subnet(s) on TCP port {port}...");
                let open = scan_local_subnets_for_port(port, std::time::Duration::from_millis(250)).await;
                if open.is_empty() {
                    println!("  No hosts listening on port {port}.");
                } else {
                    for addr in open {
                        println!("  Reachable candidate: {addr}");
                    }
                }
            }
            engine.shutdown().await;
        }

        Commands::Relocate { msg_id, new_path } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;
            vault
                .relocate_external_file(&storage, &msg_id, &new_path)
                .map_err(|e| e.to_string())?;
            println!("Re-linked chat message '{msg_id}' to '{}'.", new_path.display());
        }

        Commands::Msg { peer, text } => {
            let body = text.join(" ");
            if body.trim().is_empty() {
                return Err("Message text cannot be empty.".into());
            }
            let engine = start_client_engine(&cli.name, vault_root).await?;
            let (trusted, addr) = resolve_peer_and_addr(&engine, &peer)?;
            let sent = engine
                .send_message(&trusted, addr, &body)
                .await
                .map_err(|e| e.to_string())?;
            println!("Message ({:?}) -> {}: {}", sent.delivery_status, trusted.display_name, sent.body);
            engine.shutdown().await;
        }

        Commands::Chat { peer, limit } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;

            if let Some(query) = peer {
                let target = find_trusted_peer(&storage, &query)?;
                let messages = storage
                    .list_chat_messages(&target.device_id, limit)
                    .map_err(|e| e.to_string())?;
                println!("Chat with {} ({} message(s)):", target.display_name, messages.len());
                for m in messages {
                    let arrow = match m.direction {
                        TransferDirection::Send => "You ->",
                        TransferDirection::Recv => "<- Peer",
                    };
                    let loc = storage
                        .resolve_accessible_path(&m.msg_id)
                        .ok()
                        .flatten()
                        .map(|p| format!(" [file: {p}]"))
                        .unwrap_or_default();
                    println!("  {arrow} [{}] {} {}{loc}", &m.msg_id[..8.min(m.msg_id.len())], m.kind.as_str(), m.body);
                }
            } else {
                let threads = storage.list_chat_threads().map_err(|e| e.to_string())?;
                if threads.is_empty() {
                    println!("No chat threads yet. Pair a device and send a message or file!");
                } else {
                    for t in threads {
                        println!(
                            "  {} ({} msgs, Vault {}) — {}",
                            t.peer_name,
                            t.message_count,
                            format_bytes(t.vault_bytes),
                            t.last_message_preview
                        );
                    }
                }
            }
        }

        Commands::SaveAs {
            msg_id,
            dest,
            r#move,
        } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;
            let mode = if r#move {
                ExportMode::Move
            } else {
                ExportMode::Copy
            };
            let res = vault
                .export_save_as(&storage, &msg_id, &dest, mode)
                .map_err(|e| e.to_string())?;
            println!(
                "Saved ({:?}) to '{}' (Vault copy retained: {}). Still accessible from chat!",
                res.mode,
                res.saved_path.display(),
                res.vault_copy_retained
            );
        }

        Commands::Clipboard { peer, text } => {
            let body = text.join(" ");
            let engine = start_client_engine(&cli.name, vault_root).await?;
            let (trusted, addr) = resolve_peer_and_addr(&engine, &peer)?;
            let kind = if body.trim_start().starts_with("http://")
                || body.trim_start().starts_with("https://")
            {
                ClipboardKind::Url
            } else {
                ClipboardKind::Text
            };
            send_clipboard(
                &engine.identity,
                &engine.storage,
                &trusted,
                addr,
                &ClipboardPayload {
                    kind,
                    text: Some(body),
                    image_base64: None,
                    mime_type: None,
                    auto_open_url: false,
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            println!("Clipboard pushed to {}.", trusted.display_name);
            engine.shutdown().await;
        }

        Commands::Devices => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;
            let peers = storage.list_peers().map_err(|e| e.to_string())?;
            if peers.is_empty() {
                println!("No paired devices yet. Run `quicktransfer recv` or `quicktransfer pair`.");
            } else {
                for p in peers {
                    println!(
                        "  {} [{}] fp={} last={}:{} auto_accept={}",
                        p.display_name,
                        p.platform.as_str(),
                        short_fingerprint(&p.cert_sha256),
                        p.last_ip.as_deref().unwrap_or("-"),
                        p.last_port.map(|x| x.to_string()).unwrap_or_else(|| "-".into()),
                        p.auto_accept
                    );
                }
            }
        }

        Commands::Status { limit } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;
            let jobs = storage.list_jobs(limit).map_err(|e| e.to_string())?;
            if jobs.is_empty() {
                println!("No transfer history yet.");
            } else {
                for j in jobs {
                    println!(
                        "  [{}] {:?} {:?} {} ({}/{})",
                        &j.job_id[..8.min(j.job_id.len())],
                        j.direction,
                        j.status,
                        j.rel_path,
                        format_bytes(j.bytes_verified),
                        format_bytes(j.total_bytes),
                    );
                }
            }
        }

        Commands::Vault {
            cleanup,
            reclaim_exported,
        } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let storage = Storage::open(vault.db_path()).map_err(|e| e.to_string())?;
            if cleanup {
                let active = storage.active_resumable_job_ids().map_err(|e| e.to_string())?;
                let removed = vault.cleanup_default_stale(&active).map_err(|e| e.to_string())?;
                println!("Cleaned up {removed} orphaned stale `.part` file(s).");
            }
            if reclaim_exported {
                let (files, bytes) = vault
                    .reclaim_exported_vault_copies(&storage)
                    .map_err(|e| e.to_string())?;
                println!(
                    "Reclaimed {files} Vault copy/copies ({}) — external exported files remain linked in chat!",
                    format_bytes(bytes)
                );
            }
            let free = vault.available_space_bytes().unwrap_or(0);
            println!("QuickTransfer Vault: {}", vault.root().display());
            println!("  Free Disk Space  : {}", format_bytes(free));
            println!("  Staging Dir      : {}", vault.staging_dir().display());
            println!("  Media Dir        : {}", vault.media_dir().display());
            for t in storage.list_chat_threads().unwrap_or_default() {
                println!(
                    "  Peer {:<18} : {} ({} msgs)",
                    t.peer_name,
                    format_bytes(t.vault_bytes),
                    t.message_count
                );
            }
        }

        Commands::Doctor { port } => {
            let vault = Vault::open(&vault_root).map_err(|e| e.to_string())?;
            let report = transfer_core::run_doctor(&vault, port);
            println!("QuickTransfer Network Diagnostics (Port {port})");
            for c in report.checks {
                let tag = match c.status {
                    CheckStatus::Pass => "PASS",
                    CheckStatus::Warn => "WARN",
                    CheckStatus::Fail => "FAIL",
                };
                println!("  [{tag}] {:<26} {}", c.name, c.detail);
                if let Some(hint) = c.hint {
                    println!("         -> {hint}");
                }
            }
            println!("\nFirewall Command:");
            println!("  {}", report.firewall_command);
            println!("\nFallback Tips:");
            for tip in report.fallback_tips {
                println!("  - {tip}");
            }
        }
    }

    Ok(())
}

async fn start_client_engine(
    name: &str,
    vault_root: PathBuf,
) -> Result<QuickTransferEngine, String> {
    QuickTransferEngine::start(EngineConfig {
        display_name: name.into(),
        vault_root,
        listen_port: 0,
        default_auto_accept: true,
        enable_discovery: false,
    })
    .await
    .map_err(|e| e.to_string())
}

fn find_trusted_peer(storage: &Storage, query: &str) -> Result<TrustedPeer, String> {
    let q = query.trim().to_ascii_lowercase();
    let peers = storage.list_peers().map_err(|e| e.to_string())?;
    peers
        .into_iter()
        .find(|p| {
            p.device_id.eq_ignore_ascii_case(&q)
                || p.display_name.to_ascii_lowercase().contains(&q)
                || p.last_ip.as_deref() == Some(query.trim())
        })
        .ok_or_else(|| format!("No paired peer matching '{query}'. Run `quicktransfer devices` or pair first."))
}

fn resolve_peer_and_addr(
    engine: &QuickTransferEngine,
    peer_or_addr: &str,
) -> Result<(TrustedPeer, SocketAddr), String> {
    let store = engine
        .storage
        .lock()
        .map_err(|_| "Storage lock poisoned.".to_owned())?;
    let peer = find_trusted_peer(&store, peer_or_addr)?;
    let addr = if let Ok(manual) = parse_manual_addr(peer_or_addr, DEFAULT_PORT) {
        manual
    } else if let (Some(ip), Some(port)) = (&peer.last_ip, peer.last_port) {
        format!("{ip}:{port}")
            .parse::<SocketAddr>()
            .map_err(|e| format!("Invalid stored peer address: {e}"))?
    } else {
        return Err(format!(
            "No IP/port known for '{}'. Pass IP:PORT explicitly.",
            peer.display_name
        ));
    };
    Ok((peer, addr))
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}
