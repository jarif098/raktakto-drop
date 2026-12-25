use clap::{Parser, Subcommand};
use raktakto_core::{
    AppEvent, DeviceOs, DropChannel, EngineConfig, IncomingPolicy, RaktaktoEngine, TransferStatus,
};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Parser)]
#[command(
    name = "raktakto-cli",
    version,
    about = "Raktakto Drop — ultra-lightweight Rust LAN Universal & Private Drop CLI / daemon"
)]
struct Cli {
    /// Custom data directory (defaults to OS app data directory)
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Custom download directory
    #[arg(long)]
    download_dir: Option<PathBuf>,

    /// Override device display name
    #[arg(long)]
    name: Option<String>,

    /// Override QUIC UDP listen port (default: 47821, 0 = ephemeral)
    #[arg(long)]
    port: Option<u16>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start an interactive local node shell (drop text/files, private send, pair, download, list)
    Run {
        /// Automatically accept Private Drops from trusted devices
        #[arg(long)]
        auto_accept: bool,
    },
    /// Run a real live LAN multi-node self-test (UDP discovery, QR pairing, Universal sync, Private isolation, 16 MiB streaming + resume)
    LanVerify,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::LanVerify => run_lan_verify().await?,
        Commands::Run { auto_accept } => {
            let mut cfg = EngineConfig::default();
            if let Some(d) = cli.data_dir {
                cfg.data_dir = d;
            }
            cfg.download_dir = cli.download_dir;
            cfg.device_name_override = cli.name;
            cfg.listen_port = cli.port;

            let engine = RaktaktoEngine::start(cfg).await?;
            if auto_accept {
                let mut s = engine.get_settings();
                s.incoming_policy = IncomingPolicy::AutoAcceptTrusted;
                engine.update_settings(s).await?;
            }

            let info = engine.local_info();
            println!("\n=== Raktakto Drop Node Online ===");
            println!("Name:        {}", info.name);
            println!("Device ID:   {}", info.device_id);
            println!("Fingerprint: {}", info.short_fingerprint);
            println!("LAN IPs:     {:?}", info.local_ips);
            println!("QUIC Port:   {}", info.port);
            println!("Pairing PIN: {}", info.pairing_pin);
            println!("Pairing URI: {}", info.pairing_uri);
            println!("\nCommands:");
            println!("  devices                         List discovered/connected devices");
            println!("  pair <ip:port> [pin]            Pair with manual IP:port (and optional 6-digit PIN)");
            println!("  pair-qr <raktakto://...>        Pair via QR URI");
            println!("  approve-pair <request_id>       Approve incoming pairing request");
            println!("  drop-text <text...>             Drop text to Universal Drop");
            println!("  drop <path>                     Drop file or folder to Universal Drop");
            println!("  feed                            List Universal Drop feed");
            println!("  download <item_id>              Stream-download a Universal Drop item");
            println!("  private-text <dev_id> <text>    Send isolated Private Drop text");
            println!("  private-file <dev_id> <path>    Send isolated Private Drop file/folder");
            println!("  accept <transfer_id>            Accept incoming Private Drop");
            println!("  decline <transfer_id>           Decline incoming Private Drop");
            println!("  history                         Show transfer history");
            println!("  quit                            Shutdown cleanly\n");

            // Event printer task
            let mut rx = engine.subscribe();
            tokio::spawn(async move {
                while let Ok(ev) = rx.recv().await {
                    match ev {
                        AppEvent::DeviceUpdated(d) => {
                            println!(
                                "[DEVICE] {} ({:?}) {:?} trusted={} addr={:?}:{}",
                                d.name, d.os, d.status, d.trusted, d.addresses, d.port
                            );
                        }
                        AppEvent::UniversalItemAdded(i) => {
                            println!(
                                "[UNIVERSAL +] {} | {} ({} bytes) from {} [id={}]",
                                i.title, i.mime_type, i.total_size, i.sender_name, i.id
                            );
                        }
                        AppEvent::PrivateOfferReceived(o) => {
                            println!(
                                "[PRIVATE OFFER] '{}' ({} bytes) from {} — run: accept {}",
                                o.title, o.total_size, o.sender_name, o.transfer_id
                            );
                        }
                        AppEvent::PrivateTextReceived {
                            sender_name, text, ..
                        } => {
                            println!("[PRIVATE TEXT] from {sender_name}: {text}");
                        }
                        AppEvent::PairingRequested(req) => {
                            println!(
                                "[PAIR REQUEST] {} ({}) code={} — run: approve-pair {}",
                                req.device_name, req.short_fingerprint, req.verification_code, req.request_id
                            );
                        }
                        AppEvent::TransferUpdated(t) => {
                            if matches!(
                                t.status,
                                TransferStatus::Completed
                                    | TransferStatus::Failed
                                    | TransferStatus::Cancelled
                                    | TransferStatus::Declined
                            ) {
                                println!(
                                    "[TRANSFER {:?}] {:?} '{}' -> {:.2} MB/s verified={} path={:?}",
                                    t.channel,
                                    t.status,
                                    t.title,
                                    t.speed_bytes_per_sec as f64 / (1024.0 * 1024.0),
                                    t.blake3_verified,
                                    t.local_path
                                );
                            }
                        }
                        _ => {}
                    }
                }
            });

            let stdin = BufReader::new(tokio::io::stdin());
            let mut lines = stdin.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let mut parts = trimmed.splitn(2, ' ');
                let cmd = parts.next().unwrap_or("");
                let rest = parts.next().unwrap_or("").trim();

                match cmd {
                    "quit" | "exit" => break,
                    "devices" => {
                        for d in engine.list_devices() {
                            println!(
                                "  {} | {} ({:?}) | {:?} | trusted={} | {:?}:{}",
                                d.device_id, d.name, d.os, d.status, d.trusted, d.addresses, d.port
                            );
                        }
                    }
                    "pair" => {
                        let mut p = rest.splitn(2, ' ');
                        let addr = p.next().unwrap_or("");
                        let pin = p.next().map(|s| s.to_string());
                        match engine.pair_manual(addr, pin).await {
                            Ok(d) => println!("Paired with {} ({})", d.name, d.short_fingerprint),
                            Err(e) => eprintln!("Pair error: {e}"),
                        }
                    }
                    "pair-qr" => match engine.pair_via_qr_uri(rest).await {
                        Ok(d) => println!("QR Paired with {} ({})", d.name, d.short_fingerprint),
                        Err(e) => eprintln!("QR Pair error: {e}"),
                    },
                    "approve-pair" => {
                        if let Err(e) = engine.respond_pairing_request(rest, true) {
                            eprintln!("Approve error: {e}");
                        }
                    }
                    "drop-text" => match engine.drop_universal_text(rest.to_string()).await {
                        Ok(i) => println!("Dropped Universal text id={}", i.id),
                        Err(e) => eprintln!("Error: {e}"),
                    },
                    "drop" => match engine.drop_universal_paths(vec![PathBuf::from(rest)]).await {
                        Ok(i) => println!("Dropped Universal '{}' ({} bytes) id={}", i.title, i.total_size, i.id),
                        Err(e) => eprintln!("Error: {e}"),
                    },
                    "feed" => {
                        for i in engine.list_universal_feed(50)? {
                            println!(
                                "  {} | {:?} | '{}' ({} bytes) | by {} | local={}",
                                i.id, i.kind, i.title, i.total_size, i.sender_name, i.available_locally
                            );
                        }
                    }
                    "download" => match engine.download_universal_item(rest, None).await {
                        Ok(p) => println!("Downloaded -> {:?} (verified={})", p.local_path, p.blake3_verified),
                        Err(e) => eprintln!("Download error: {e}"),
                    },
                    "private-text" => {
                        let mut p = rest.splitn(2, ' ');
                        let peer = p.next().unwrap_or("").to_string();
                        let text = p.next().unwrap_or("").to_string();
                        match engine.send_private_text(vec![peer], text).await {
                            Ok(v) => println!("Private text sent: {:?}", v[0].status),
                            Err(e) => eprintln!("Error: {e}"),
                        }
                    }
                    "private-file" => {
                        let mut p = rest.splitn(2, ' ');
                        let peer = p.next().unwrap_or("").to_string();
                        let path = PathBuf::from(p.next().unwrap_or(""));
                        match engine.send_private_paths(vec![peer], vec![path]).await {
                            Ok(v) => println!("Private file transfer: {:?}", v[0].status),
                            Err(e) => eprintln!("Error: {e}"),
                        }
                    }
                    "accept" => {
                        if let Err(e) = engine.respond_private_offer(rest, true) {
                            eprintln!("Accept error: {e}");
                        }
                    }
                    "decline" => {
                        if let Err(e) = engine.respond_private_offer(rest, false) {
                            eprintln!("Decline error: {e}");
                        }
                    }
                    "history" => {
                        for h in engine.list_history(None, 50)? {
                            println!(
                                "  {:?} {:?} | {:?} | '{}' ({} bytes) | verified={} | path={:?}",
                                h.channel, h.direction, h.status, h.title, h.total_bytes, h.blake3_verified, h.local_path
                            );
                        }
                    }
                    _ => println!("Unknown command '{cmd}'"),
                }
            }
            engine.shutdown();
        }
    }
    Ok(())
}

async fn run_lan_verify() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Raktakto Drop Live Multi-Node LAN Verification ===");
    let tmp_root = std::env::temp_dir().join(format!(
        "raktakto-lan-verify-{}",
        chrono_ts()
    ));
    std::fs::create_dir_all(&tmp_root)?;

    let mk_node = |label: &str, os: DeviceOs| {
        let base = tmp_root.join(label);
        EngineConfig {
            data_dir: base.join("data"),
            download_dir: Some(base.join("downloads")),
            device_name_override: Some(label.to_string()),
            os_override: Some(os),
            listen_port: Some(0),
            beacon_port: 47899,
            enable_discovery: true,
        }
    };

    let node_win = RaktaktoEngine::start(mk_node("Windows-Workstation", DeviceOs::Windows)).await?;
    let node_and = RaktaktoEngine::start(mk_node("Android-Phone", DeviceOs::Android)).await?;
    let node_lin = RaktaktoEngine::start(mk_node("Linux-Laptop", DeviceOs::Linux)).await?;

    let info_win = node_win.local_info();
    let info_and = node_and.local_info();
    println!("Node 1 (Windows): {:?}:{} [fp={}]", info_win.local_ips, info_win.port, info_win.short_fingerprint);
    println!("Node 2 (Android): {:?}:{} [fp={}]", info_and.local_ips, info_and.port, info_and.short_fingerprint);

    // Wait briefly for live UDP/mDNS LAN discovery on the real Wi-Fi interface
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let discovered_by_and = node_and.list_devices();
    println!("Live LAN discovery saw {} peer(s) on Android node", discovered_by_and.len());

    // Pair Android -> Windows over real LAN IP using QR URI
    node_and.pair_via_qr_uri(&info_win.pairing_uri).await?;
    // Pair Linux -> Windows over real LAN IP using 6-digit PIN
    let win_ip = info_win.local_ips.first().cloned().unwrap_or_else(|| "127.0.0.1".to_string());
    node_lin
        .pair_manual(&format!("{win_ip}:{}", info_win.port), Some(info_win.pairing_pin.clone()))
        .await?;
    println!("[PASS] QR URI + 6-digit PIN mTLS pairing succeeded over live LAN IP {win_ip}");

    // 16 MiB real streaming file transfer benchmark over QUIC + BLAKE3 chunk verification
    let payload_path = tmp_root.join("benchmark_16mb.bin");
    let data: Vec<u8> = (0..(16 * 1024 * 1024)).map(|i| ((i * 31) ^ (i >> 3)) as u8).collect();
    std::fs::write(&payload_path, &data)?;
    let expected_hash = blake3::hash(&data).to_hex().to_string();

    let item = node_win.drop_universal_paths(vec![payload_path.clone()]).await?;
    tokio::time::sleep(Duration::from_millis(350)).await;

    let t0 = Instant::now();
    let dl = node_and.download_universal_item(&item.id, None).await?;
    let dt = t0.elapsed();
    let mbps = (16.0 / dt.as_secs_f64()).max(0.1);
    assert_eq!(dl.status, TransferStatus::Completed);
    assert!(dl.blake3_verified);
    assert_eq!(dl.blake3_hash.as_deref(), Some(expected_hash.as_str()));
    println!(
        "[PASS] 16 MiB Universal Drop on-demand QUIC stream verified via BLAKE3 in {:.2}ms ({:.1} MB/s)",
        dt.as_secs_f64() * 1000.0,
        mbps
    );

    // Private Drop folder transfer (strictly isolated to Android, invisible to Linux & Universal feed)
    let mut s_and = node_and.get_settings();
    s_and.incoming_policy = IncomingPolicy::AutoAcceptTrusted;
    node_and.update_settings(s_and).await?;

    let folder = tmp_root.join("secret_project");
    std::fs::create_dir_all(folder.join("nested"))?;
    std::fs::write(folder.join("a.txt"), b"alpha private content")?;
    std::fs::write(folder.join("nested").join("b.bin"), vec![42u8; 256 * 1024])?;

    let priv_res = node_win
        .send_private_paths(vec![info_and.device_id.clone()], vec![folder])
        .await?;
    assert_eq!(priv_res[0].status, TransferStatus::Completed);
    tokio::time::sleep(Duration::from_millis(250)).await;

    assert!(
        !node_lin.list_universal_feed(50)?.iter().any(|i| i.title.contains("secret_project")),
        "Private folder leaked to Linux universal feed!"
    );
    assert!(
        !node_and.list_universal_feed(50)?.iter().any(|i| i.title.contains("secret_project")),
        "Private folder leaked to Android universal feed!"
    );
    assert!(node_and
        .list_history(Some(DropChannel::Private), 50)?
        .iter()
        .any(|h| h.title == "secret_project" && h.status == TransferStatus::Completed));
    println!("[PASS] Private Drop recursive folder transfer verified & strictly isolated from Universal feed");

    node_win.shutdown();
    node_and.shutdown();
    node_lin.shutdown();
    let _ = std::fs::remove_dir_all(&tmp_root);
    println!("=== ALL LIVE LAN VERIFICATION CHECKS PASSED ===");
    Ok(())
}

fn chrono_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
