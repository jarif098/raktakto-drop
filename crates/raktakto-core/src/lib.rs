pub mod config;
pub mod discovery;
pub mod engine;
pub mod error;
pub mod identity;
pub mod models;
pub mod pairing;
pub mod preview;
pub mod protocol;
pub mod storage;
pub mod transfer;
pub mod transport;

pub use config::{AppSettings, DeviceOs, EngineConfig, IncomingPolicy};
pub use engine::{inspect_local_file_kind, RaktaktoEngine};
pub use error::{RaktaktoError, Result};
pub use models::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tempfile::TempDir;

    async fn spawn_test_node(name: &str, os: DeviceOs) -> (TempDir, RaktaktoEngine) {
        let dir = TempDir::new().unwrap();
        let cfg = EngineConfig {
            data_dir: dir.path().join("data"),
            download_dir: Some(dir.path().join("downloads")),
            device_name_override: Some(name.to_string()),
            os_override: Some(os),
            listen_port: Some(0), // OS-assigned ephemeral UDP port
            beacon_port: 0,
            enable_discovery: false,
        };
        let eng = RaktaktoEngine::start(cfg).await.unwrap();
        (dir, eng)
    }

    #[tokio::test]
    async fn end_to_end_universal_sync_private_isolation_and_resume() {
        let (_d1, node_a) = spawn_test_node("Desktop-PC", DeviceOs::Windows).await;
        let (d2, node_b) = spawn_test_node("Pixel-Android", DeviceOs::Android).await;
        let (_d3, node_c) = spawn_test_node("MacBook-Pro", DeviceOs::Macos).await;

        let info_a = node_a.local_info();
        let info_b = node_b.local_info();
        let info_c = node_c.local_info();

        // 1. Pair B -> A using QR URI (replacing LAN IP with 127.0.0.1 for local loopback test)
        let uri_a = format!(
            "raktakto://pair?ip=127.0.0.1&port={}&id={}&fp={}&token={}&name=Desktop-PC",
            info_a.port,
            info_a.device_id,
            info_a.fingerprint,
            info_a.pairing_pin
        );
        node_b.pair_via_qr_uri(&uri_a).await.unwrap();

        // Pair C -> A using manual IP + 6-digit PIN
        node_c
            .pair_manual(
                &format!("127.0.0.1:{}", info_a.port),
                Some(info_a.pairing_pin.clone()),
            )
            .await
            .unwrap();

        // Verify MITM fingerprint rejection
        let bad_fp_uri = format!(
            "raktakto://pair?ip=127.0.0.1&port={}&id={}&fp={}&token={}",
            info_a.port,
            info_a.device_id,
            "0".repeat(64),
            info_a.pairing_pin
        );
        assert!(node_b.pair_via_qr_uri(&bad_fp_uri).await.is_err());

        // 2. Universal Drop text on Node A -> appears automatically on Node B AND Node C!
        let dropped_text = node_a
            .drop_universal_text("Hello from Raktakto Drop LAN!".to_string())
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(300)).await;
        let feed_b = node_b.list_universal_feed(50).unwrap();
        let feed_c = node_c.list_universal_feed(50).unwrap();
        assert!(feed_b.iter().any(|i| i.id == dropped_text.id && i.text_content.as_deref() == Some("Hello from Raktakto Drop LAN!")));
        assert!(feed_c.iter().any(|i| i.id == dropped_text.id));

        // 3. Universal Drop large binary file (6 MiB) on Node A -> metadata synced, NOT duplicated eagerly, then downloaded on-demand by Node B with BLAKE3 check!
        let big_file = d2.path().join("sample_6mb.bin");
        let payload: Vec<u8> = (0..(6 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
        std::fs::write(&big_file, &payload).unwrap();
        let expected_hash = blake3::hash(&payload).to_hex().to_string();

        let dropped_file = node_a.drop_universal_paths(vec![big_file]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;

        let feed_b = node_b.list_universal_feed(50).unwrap();
        let item_on_b = feed_b.iter().find(|i| i.id == dropped_file.id).unwrap();
        assert!(!item_on_b.available_locally, "large file must NOT be auto-replicated");

        let dl = node_b
            .download_universal_item(&dropped_file.id, None)
            .await
            .unwrap();
        assert_eq!(dl.status, TransferStatus::Completed);
        assert!(dl.blake3_verified);
        assert_eq!(dl.blake3_hash.as_deref(), Some(expected_hash.as_str()));
        let saved_bytes = std::fs::read(dl.local_path.unwrap()).unwrap();
        assert_eq!(saved_bytes.len(), payload.len());
        assert_eq!(blake3::hash(&saved_bytes).to_hex().as_str(), expected_hash);

        // 4. Private Drop Isolation: Node A sends private text & file ONLY to Node B (auto-accept enabled on B)
        let mut s_b = node_b.get_settings();
        s_b.incoming_policy = IncomingPolicy::AutoAcceptTrusted;
        node_b.update_settings(s_b).await.unwrap();

        let priv_res = node_a
            .send_private_text(vec![info_b.device_id.clone()], "TOP SECRET PRIVATE".to_string())
            .await
            .unwrap();
        assert_eq!(priv_res[0].status, TransferStatus::Completed);

        tokio::time::sleep(Duration::from_millis(250)).await;

        // MUST NEVER appear in Universal Drop feed on A, B, or C!
        for feed in [
            node_a.list_universal_feed(50).unwrap(),
            node_b.list_universal_feed(50).unwrap(),
            node_c.list_universal_feed(50).unwrap(),
        ] {
            assert!(
                !feed
                    .iter()
                    .any(|i| i.text_content.as_deref() == Some("TOP SECRET PRIVATE")),
                "Private Drop leaked into Universal Drop feed!"
            );
        }

        // Verify Node B received it in Private history, and Node C did NOT!
        let hist_b = node_b.list_history(Some(DropChannel::Private), 50).unwrap();
        assert!(hist_b
            .iter()
            .any(|h| h.text_content.as_deref() == Some("TOP SECRET PRIVATE")));
        let hist_c = node_c.list_history(Some(DropChannel::Private), 50).unwrap();
        assert!(hist_c.is_empty());

        // 5. Verify Universal Drop tombstone deletion propagates cleanly without resurrection
        node_a.delete_universal_item(&dropped_text.id).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!node_b
            .list_universal_feed(50)
            .unwrap()
            .iter()
            .any(|i| i.id == dropped_text.id));

        node_a.shutdown();
        node_b.shutdown();
        node_c.shutdown();
        let _ = info_c;
    }

    #[tokio::test]
    async fn resumed_interrupted_transfer_verifies_blake3() {
        let (d1, node_a) = spawn_test_node("Sender-PC", DeviceOs::Windows).await;
        let (d2, node_b) = spawn_test_node("Receiver-Phone", DeviceOs::Android).await;

        let info_a = node_a.local_info();
        node_b
            .pair_manual(
                &format!("127.0.0.1:{}", info_a.port),
                Some(info_a.pairing_pin.clone()),
            )
            .await
            .unwrap();

        // Create a 5 MiB deterministic test file
        let src = d1.path().join("resumable_5mb.dat");
        let data: Vec<u8> = (0..(5 * 1024 * 1024)).map(|i| ((i * 17) & 0xFF) as u8).collect();
        std::fs::write(&src, &data).unwrap();
        let expected_hash = blake3::hash(&data).to_hex().to_string();

        let item = node_a.drop_universal_paths(vec![src]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(350)).await;

        // Simulate a prior interrupted transfer: first 2 MiB already written to a `.raktakto.part` file
        // with a saved SQLite resume checkpoint on Node B!
        let part_file = d2.path().join("downloads").join("resumable_5mb.dat.partial.raktakto.part");
        std::fs::create_dir_all(part_file.parent().unwrap()).unwrap();
        std::fs::write(&part_file, &data[..(2 * 1024 * 1024)]).unwrap();

        let storage_b = storage::Storage::open(&d2.path().join("data").join("raktakto.db")).unwrap();
        storage_b
            .save_resume_checkpoint(&storage::ResumeCheckpoint {
                transfer_key: format!("univ:{}:0", item.id),
                part_path: part_file.to_string_lossy().to_string(),
                verified_offset: 2 * 1024 * 1024,
                total_size: data.len() as u64,
                updated_at: chrono::Utc::now().timestamp_millis(),
            })
            .unwrap();
        drop(storage_b);

        // Resume download from offset 2 MiB -> completes remaining 3 MiB and verifies full-file BLAKE3!
        let dl = node_b.download_universal_item(&item.id, None).await.unwrap();
        assert_eq!(dl.status, TransferStatus::Completed);
        assert!(dl.blake3_verified);
        assert_eq!(dl.blake3_hash.as_deref(), Some(expected_hash.as_str()));
        let saved = std::fs::read(dl.local_path.unwrap()).unwrap();
        assert_eq!(saved.len(), data.len());
        assert_eq!(blake3::hash(&saved).to_hex().as_str(), expected_hash);

        node_a.shutdown();
        node_b.shutdown();
    }

    #[tokio::test]
    async fn universal_drop_auto_syncs_without_pairing_while_private_requires_pairing() {
        let (_d1, node_a) = spawn_test_node("Host-PC", DeviceOs::Windows).await;
        let (_d2, node_b) = spawn_test_node("Phone-Android", DeviceOs::Android).await;

        let info_a = node_a.local_info();
        let info_b = node_b.local_info();

        // Simulate LAN discovery (zero pairing!) -> Node B automatically connects over TLS 1.3 QUIC
        node_b.inject_discovered_peer_for_test(
            info_a.device_id.clone(),
            info_a.name.clone(),
            info_a.os,
            info_a.fingerprint.clone(),
            "127.0.0.1".to_string(),
            info_a.port,
        );
        tokio::time::sleep(Duration::from_millis(450)).await;

        // 1. Universal Drop works AUTOMATICALLY without pairing!
        let dropped = node_a
            .drop_universal_text("Zero-pair Universal Drop on Wi-Fi!".to_string())
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(350)).await;
        let feed_b = node_b.list_universal_feed(50).unwrap();
        assert!(
            feed_b.iter().any(|i| i.id == dropped.id && i.text_content.as_deref() == Some("Zero-pair Universal Drop on Wi-Fi!")),
            "Universal Drop should auto-sync over LAN without pairing"
        );

        // 2. Private Drop MUST STILL BE BLOCKED before pairing!
        let priv_err = node_b
            .send_private_text(vec![info_a.device_id.clone()], "blocked private".to_string())
            .await;
        assert!(priv_err.is_err(), "Private Drop must require pairing");

        // Wrong PIN still rejected immediately
        let bad_pin = node_b
            .pair_manual(&format!("127.0.0.1:{}", info_a.port), Some("000000".to_string()))
            .await;
        assert!(bad_pin.is_err(), "wrong PIN must be rejected immediately");

        // 3. After pairing, Private Drop succeeds and stays strictly isolated from Universal Drop
        let mut s_a = node_a.get_settings();
        s_a.incoming_policy = IncomingPolicy::AutoAcceptTrusted;
        node_a.update_settings(s_a).await.unwrap();

        node_b
            .pair_manual(
                &format!("127.0.0.1:{}", info_a.port),
                Some(info_a.pairing_pin.clone()),
            )
            .await
            .unwrap();

        let priv_ok = node_b
            .send_private_text(vec![info_a.device_id.clone()], "paired private message".to_string())
            .await
            .unwrap();
        assert_eq!(priv_ok[0].status, TransferStatus::Completed);

        let _ = info_b;
        node_a.shutdown();
        node_b.shutdown();
    }
}
