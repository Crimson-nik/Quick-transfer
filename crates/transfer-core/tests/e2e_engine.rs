//! End-to-end integration tests spinning up two isolated TLS 1.3 QuickTransferEngine instances.

use std::net::SocketAddr;
use std::path::Path;
use tempfile::tempdir;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    compute_file_blake3, flush_queued_messages, pair_with_peer, send_clipboard, send_file,
    EngineConfig, QuickTransferEngine, SendOptions,
};
use transfer_protocol::{ClipboardKind, ClipboardPayload};
use transfer_storage::{ExportMode, MessageDeliveryStatus};

async fn start_test_engine(name: &str, vault_dir: &Path) -> QuickTransferEngine {
    QuickTransferEngine::start(EngineConfig {
        display_name: name.into(),
        vault_root: vault_dir.to_path_buf(),
        listen_port: 0, // ephemeral port so tests run in parallel cleanly
        default_auto_accept: true,
        enable_discovery: false,
    })
    .await
    .expect("engine should start")
}

fn loopback(addr: SocketAddr) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], addr.port()))
}

#[tokio::test]
async fn pairing_rejects_wrong_and_reused_pins() {
    let recv_dir = tempdir().unwrap();
    let send_dir = tempdir().unwrap();
    let recv = start_test_engine("PC-Recv", recv_dir.path()).await;
    let send = start_test_engine("Phone-Send", send_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);

    let (pin, _) = recv.pairing.generate_pin();
    let wrong_pin = if pin == "123456" { "654321" } else { "123456" };
    assert!(
        pair_with_peer(&send.identity, &send.storage, recv_addr, wrong_pin, None)
            .await
            .is_err()
    );

    // Correct PIN succeeds.
    let paired = pair_with_peer(
        &send.identity,
        &send.storage,
        recv_addr,
        &pin,
        Some(&recv.identity.cert_sha256),
    )
    .await
    .expect("valid PIN pairing must succeed");
    assert_eq!(paired.device_id, recv.identity.device_id);

    // Reusing the same PIN fails.
    assert!(
        pair_with_peer(&send.identity, &send.storage, recv_addr, &pin, None)
            .await
            .is_err()
    );

    send.shutdown().await;
    recv.shutdown().await;
}

#[tokio::test]
async fn full_resume_after_receiver_restart_duplicate_skip_and_save_as_flow() {
    let recv_dir = tempdir().unwrap();
    let send_dir = tempdir().unwrap();
    let src_dir = tempdir().unwrap();
    let export_dir = tempdir().unwrap();

    // Create a deterministic 5.25 MiB test file (6 chunks at 1 MiB each).
    let file_path = src_dir.path().join("vacation_clip 🏖️.mp4");
    let total_size: usize = 5 * 1024 * 1024 + 256 * 1024;
    let mut data = vec![0u8; total_size];
    for (i, b) in data.iter_mut().enumerate() {
        *b = ((i * 31 + 7) % 251) as u8;
    }
    std::fs::write(&file_path, &data).unwrap();
    let expected_hash = compute_file_blake3(&file_path).unwrap();

    let recv = start_test_engine("Desktop-Vault", recv_dir.path()).await;
    let send = start_test_engine("Phone-Sender", send_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);

    let (pin, _) = recv.pairing.generate_pin();
    let paired = pair_with_peer(&send.identity, &send.storage, recv_addr, &pin, None)
        .await
        .unwrap();

    // 1. Simulate interrupted upload stopping after exactly 2 chunks (2 MiB).
    let err = send_file(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        &file_path,
        None,
        SendOptions {
            chunk_size_override: Some(1024 * 1024),
            stop_after_chunks: Some(2),
            ..Default::default()
        },
        CancellationToken::new(),
        |_| {},
    )
    .await;
    assert!(err.is_err(), "simulated drop should interrupt transfer");

    // 2. COMPLETELY SHUT DOWN & RESTART receiver engine on the same Vault directory!
    recv.shutdown().await;
    let recv = start_test_engine("Desktop-Vault", recv_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);

    // 3. Resume the transfer — receiver MUST skip the 2 MiB already verified!
    let resumed = send_file(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        &file_path,
        None,
        SendOptions {
            chunk_size_override: Some(1024 * 1024),
            ..Default::default()
        },
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("resumed transfer must succeed");

    assert!(!resumed.skipped_duplicate);
    assert_eq!(resumed.resumed_bytes, 2 * 1024 * 1024);
    assert_eq!(resumed.file_blake3.as_deref(), Some(expected_hash.as_str()));

    // 4. Verify received file lives inside the dedicated Vault AND chat message links to it.
    let recv_msgs = recv
        .storage
        .lock()
        .unwrap()
        .list_chat_messages(&send.identity.device_id, 20)
        .unwrap();
    let attachment = recv_msgs.last().expect("chat attachment should exist");
    let vault_path_str = attachment
        .vault_path
        .clone()
        .expect("vault_path must be populated");
    assert!(Path::new(&vault_path_str).exists());
    assert_eq!(
        compute_file_blake3(Path::new(&vault_path_str)).unwrap(),
        expected_hash
    );

    // 5. Smart "Save As" COPY keeps Vault copy safe AND creates external copy.
    let copy_dest = export_dir.path().join("saved_copy.mp4");
    let copy_res = recv
        .save_as(&attachment.msg_id, &copy_dest, ExportMode::Copy)
        .unwrap();
    assert!(copy_res.vault_copy_retained);
    assert!(copy_dest.exists());
    assert!(Path::new(&vault_path_str).exists());

    // 6. Smart "Save As" MOVE moves file out of Vault, and chat STILL accesses it!
    let move_dest = export_dir.path().join("moved_final.mp4");
    let move_res = recv
        .save_as(&attachment.msg_id, &move_dest, ExportMode::Move)
        .unwrap();
    assert!(!move_res.vault_copy_retained);
    assert!(!Path::new(&vault_path_str).exists());
    assert!(move_dest.exists());
    assert_eq!(
        recv.storage
            .lock()
            .unwrap()
            .resolve_accessible_path(&attachment.msg_id)
            .unwrap()
            .as_deref(),
        Some(move_dest.to_string_lossy().as_ref())
    );
    assert_eq!(compute_file_blake3(&move_dest).unwrap(), expected_hash);

    // 7. Zero-byte file transfers cleanly without divide-by-zero.
    let zero_path = src_dir.path().join("empty.txt");
    std::fs::write(&zero_path, b"").unwrap();
    let zero_res = send_file(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        &zero_path,
        None,
        SendOptions::default(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("0-byte file should succeed");
    assert_eq!(zero_res.total_bytes, 0);

    // 8. Sending the exact same 0-byte file again triggers duplicate skip!
    let dup_res = send_file(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        &zero_path,
        None,
        SendOptions::default(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("duplicate send should skip cleanly");
    assert!(dup_res.skipped_duplicate);

    // 9. Chat text + URL + clipboard push work end-to-end.
    let msg = send
        .send_message(&paired, recv_addr, "Check this out: https://rust-lang.org")
        .await
        .unwrap();
    assert_eq!(msg.delivery_status, MessageDeliveryStatus::Delivered);
    send_clipboard(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        &ClipboardPayload {
            kind: ClipboardKind::Text,
            text: Some("OTP 482910".into()),
            image_base64: None,
            mime_type: None,
            auto_open_url: false,
        },
    )
    .await
    .unwrap();

    // 10. Offline queued message delivers on reconnect!
    recv.shutdown().await;
    let dead_addr = SocketAddr::from(([127, 0, 0, 1], 1));
    let queued = send.send_message(&paired, dead_addr, "See you online!").await.unwrap();
    assert_eq!(queued.delivery_status, MessageDeliveryStatus::Queued);

    let recv = start_test_engine("Desktop-Vault", recv_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);
    let flushed = flush_queued_messages(&send.identity, &send.storage, &paired, recv_addr).await;
    assert_eq!(flushed, 1);

    let final_msgs = recv
        .storage
        .lock()
        .unwrap()
        .list_chat_messages(&send.identity.device_id, 50)
        .unwrap();
    assert!(final_msgs.iter().any(|m| m.body == "See you online!"));

    send.shutdown().await;
    recv.shutdown().await;
}
