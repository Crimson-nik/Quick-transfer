//! End-to-end integration tests spinning up two isolated TLS 1.3 QuickTransferEngine instances.

use std::net::SocketAddr;
use std::path::Path;
use tempfile::tempdir;
use tokio_util::sync::CancellationToken;
use transfer_core::{
    compute_file_blake3, flush_queued_messages, pair_with_peer, send_clipboard, send_directory,
    send_file, EngineConfig, QuickTransferEngine, SendOptions,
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
    let queued = send
        .send_message(&paired, dead_addr, "See you online!")
        .await
        .unwrap();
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

#[tokio::test]
async fn directory_bundle_streams_120_small_files_and_reclaim_keeps_chat_live() {
    let recv_dir = tempdir().unwrap();
    let send_dir = tempdir().unwrap();
    let folder = tempdir().unwrap();
    let export_dir = tempdir().unwrap();

    // Create 120 small files across nested subdirectories.
    let sub_a = folder.path().join("photos");
    let sub_b = folder.path().join("notes");
    std::fs::create_dir_all(&sub_a).unwrap();
    std::fs::create_dir_all(&sub_b).unwrap();
    for i in 0..60 {
        std::fs::write(sub_a.join(format!("img_{i:03}.jpg")), format!("jpeg-bytes-{i}")).unwrap();
        std::fs::write(sub_b.join(format!("note_{i:03}.txt")), format!("note-bytes-{i}")).unwrap();
    }

    let recv = start_test_engine("PC-Bundle-Recv", recv_dir.path()).await;
    let send = start_test_engine("Phone-Bundle-Send", send_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);

    let (pin, _) = recv.pairing.generate_pin();
    let paired = pair_with_peer(&send.identity, &send.storage, recv_addr, &pin, None)
        .await
        .unwrap();

    let summary = send_directory(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        folder.path(),
        SendOptions::default(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .expect("directory bundle transfer must succeed");

    assert_eq!(summary.total_files, 120);
    assert_eq!(summary.bundled_received, 120);
    assert_eq!(summary.failed_files, 0);

    // Re-sending the same folder skips all 120 duplicates cleanly!
    let summary2 = send_directory(
        &send.identity,
        &send.storage,
        &paired,
        recv_addr,
        folder.path(),
        SendOptions::default(),
        CancellationToken::new(),
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(summary2.bundled_skipped, 120);
    assert_eq!(summary2.bundled_received, 0);

    // Export one file via Copy, then reclaim Vault space -> chat STILL resolves export!
    let msg = recv
        .storage
        .lock()
        .unwrap()
        .list_chat_messages(&send.identity.device_id, 200)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let orig_vault = Path::new(msg.vault_path.as_deref().unwrap()).to_path_buf();
    let exported = export_dir.path().join("kept_copy.txt");
    recv.save_as(&msg.msg_id, &exported, ExportMode::Copy).unwrap();

    let (reclaimed_files, reclaimed_bytes) = recv
        .vault
        .reclaim_exported_vault_copies(&recv.storage.lock().unwrap())
        .unwrap();
    assert_eq!(reclaimed_files, 1);
    assert!(reclaimed_bytes > 0);
    assert!(!orig_vault.exists());
    assert!(exported.exists());
    assert_eq!(
        recv.storage
            .lock()
            .unwrap()
            .resolve_accessible_path(&msg.msg_id)
            .unwrap()
            .as_deref(),
        Some(exported.to_string_lossy().as_ref())
    );

    send.shutdown().await;
    recv.shutdown().await;
}

#[tokio::test]
async fn security_rejects_untrusted_peers_corrupt_chunks_and_path_traversal() {
    use transfer_core::identity::build_pinned_http_client;
    use transfer_protocol::constants::{
        HEADER_AUTH_TOKEN, HEADER_CHUNK_BLAKE3, HEADER_CHUNK_INDEX, HEADER_CHUNK_OFFSET,
        HEADER_DEVICE_ID,
    };
    use transfer_protocol::{
        ChatMessageKind, ChatMessageRequest, ConflictPolicy, FileInitStatus, TransferFileRequest,
        TransferInitRequest, TransferInitResponse,
    };

    let recv_dir = tempdir().unwrap();
    let send_dir = tempdir().unwrap();
    let recv = start_test_engine("Secure-Recv", recv_dir.path()).await;
    let send = start_test_engine("Secure-Send", send_dir.path()).await;
    let recv_addr = loopback(recv.bound_addr);

    let (client, _) = build_pinned_http_client(Some(recv.identity.cert_sha256.clone())).unwrap();

    // 1. Untrusted peer blocked on chat and clipboard!
    let chat_status = client
        .post(format!("https://{recv_addr}/v1/chat/message"))
        .header(HEADER_DEVICE_ID, "stranger-id")
        .json(&ChatMessageRequest {
            msg_id: "untrusted-1".into(),
            sender_device_id: "stranger-id".into(),
            sender_name: "Stranger".into(),
            kind: ChatMessageKind::Text,
            body: "spam".into(),
            sent_at: 1,
        })
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(chat_status, reqwest::StatusCode::FORBIDDEN);

    let clip_status = client
        .post(format!("https://{recv_addr}/v1/clipboard"))
        .header(HEADER_DEVICE_ID, "stranger-id")
        .json(&ClipboardPayload {
            kind: ClipboardKind::Text,
            text: Some("evil".into()),
            image_base64: None,
            mime_type: None,
            auto_open_url: false,
        })
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(clip_status, reqwest::StatusCode::FORBIDDEN);

    // 2. Pair legitimately, then test PUBLIC WI-FI SPOOFING (real device_id, wrong/missing token).
    let (pin, _) = recv.pairing.generate_pin();
    let paired = pair_with_peer(&send.identity, &send.storage, recv_addr, &pin, None)
        .await
        .unwrap();
    assert_eq!(paired.auth_token.len(), 64, "256-bit hex auth token must be issued");

    let spoof_status = client
        .post(format!("https://{recv_addr}/v1/chat/message"))
        .header(HEADER_DEVICE_ID, &send.identity.device_id)
        .header(HEADER_AUTH_TOKEN, "0000fake0000token")
        .json(&ChatMessageRequest {
            msg_id: "spoof-1".into(),
            sender_device_id: send.identity.device_id.clone(),
            sender_name: "Evil Spoofer".into(),
            kind: ChatMessageKind::Text,
            body: "spoofed message".into(),
            sent_at: 1,
        })
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(spoof_status, reqwest::StatusCode::FORBIDDEN);

    let traversal_resp: TransferInitResponse = client
        .post(format!("https://{recv_addr}/v1/transfer/init"))
        .header(HEADER_DEVICE_ID, &send.identity.device_id)
        .header(HEADER_AUTH_TOKEN, &paired.auth_token)
        .json(&TransferInitRequest {
            batch_id: "b-sec".into(),
            sender_device_id: send.identity.device_id.clone(),
            sender_name: send.identity.display_name.clone(),
            files: vec![TransferFileRequest {
                job_id: "j-evil".into(),
                rel_path: "../../windows/evil.exe".into(),
                total_bytes: 16,
                chunk_size: 1024,
                header_blake3: "abc".into(),
                file_blake3: None,
                modified_at: None,
                conflict_policy: ConflictPolicy::AutoRename,
            }],
        })
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(traversal_resp.decisions[0].status, FileInitStatus::Rejected);

    // 3. Valid init followed by a corrupted chunk -> MUST be rejected with 400!
    let ok_init: TransferInitResponse = client
        .post(format!("https://{recv_addr}/v1/transfer/init"))
        .header(HEADER_DEVICE_ID, &send.identity.device_id)
        .header(HEADER_AUTH_TOKEN, &paired.auth_token)
        .json(&TransferInitRequest {
            batch_id: "b-corrupt".into(),
            sender_device_id: send.identity.device_id.clone(),
            sender_name: send.identity.display_name.clone(),
            files: vec![TransferFileRequest {
                job_id: "j-corrupt".into(),
                rel_path: "CON.txt".into(), // Windows reserved name safely sanitized!
                total_bytes: 11,
                chunk_size: 1024,
                header_blake3: "hdr".into(),
                file_blake3: None,
                modified_at: None,
                conflict_policy: ConflictPolicy::AutoRename,
            }],
        })
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ok_init.decisions[0].status, FileInitStatus::Accepted);

    let bad_chunk_status = client
        .put(format!("https://{recv_addr}/v1/transfer/j-corrupt/chunk"))
        .header(HEADER_DEVICE_ID, &send.identity.device_id)
        .header(HEADER_AUTH_TOKEN, &paired.auth_token)
        .header(HEADER_CHUNK_INDEX, "0")
        .header(HEADER_CHUNK_OFFSET, "0")
        .header(HEADER_CHUNK_BLAKE3, "0000000000000000")
        .body("hello world")
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(bad_chunk_status, reqwest::StatusCode::BAD_REQUEST);

    // Retry with correct hash succeeds!
    let good_hash = blake3::hash(b"hello world").to_hex().to_string();
    let good_chunk_status = client
        .put(format!("https://{recv_addr}/v1/transfer/j-corrupt/chunk"))
        .header(HEADER_DEVICE_ID, &send.identity.device_id)
        .header(HEADER_AUTH_TOKEN, &paired.auth_token)
        .header(HEADER_CHUNK_INDEX, "0")
        .header(HEADER_CHUNK_OFFSET, "0")
        .header(HEADER_CHUNK_BLAKE3, good_hash)
        .body("hello world")
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(good_chunk_status, reqwest::StatusCode::OK);

    send.shutdown().await;
    recv.shutdown().await;
}
