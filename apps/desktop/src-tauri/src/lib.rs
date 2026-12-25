use base64::Engine;
use futures_util::StreamExt;
use raktakto_core::{
    AppSettings, DeviceInfo, DropChannel, EngineConfig, HistoryEntry, LocalNodeInfo,
    PairingRequestPrompt, PrivateOfferRequest, RaktaktoEngine, TransferProgress, UniversalDropItem,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const BZZHR_UPLOAD_BASE: &str = "https://w.bzzhr.co";
const BZZHR_PUBLIC_BASE: &str = "https://bzzhr.co";

struct BzzhrCancelMap(Mutex<HashMap<String, tokio::sync::watch::Sender<bool>>>);

#[derive(Debug, Clone, Serialize)]
struct BzzhrUploadProgress {
    upload_id: String,
    filename: String,
    uploaded: u64,
    total: u64,
    percent: f64,
    speed_bps: u64,
    status: String,
}

#[derive(Debug, Clone, Serialize)]
struct BzzhrUploadResult {
    upload_id: String,
    file_id: String,
    url: String,
    filename: String,
    size: u64,
    note: Option<String>,
    created_at: i64,
}

fn parse_bzzhr_id(body: &str) -> Option<String> {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(id) = val
            .get("data")
            .and_then(|d| d.get("id"))
            .and_then(|v| v.as_str())
        {
            if !id.trim().is_empty() {
                return Some(id.trim().to_string());
            }
        }
        if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
            if !id.trim().is_empty() {
                return Some(id.trim().to_string());
            }
        }
    }
    let trimmed = body.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        if let Some(last) = trimmed.rsplit('/').next() {
            if !last.is_empty() {
                return Some(last.to_string());
            }
        }
    }
    None
}

#[tauri::command]
async fn cmd_upload_bzzhr(
    app: tauri::AppHandle,
    cancels: State<'_, BzzhrCancelMap>,
    upload_id: String,
    path: String,
    note: Option<String>,
    account_id: Option<String>,
) -> Result<BzzhrUploadResult, String> {
    let file_path = PathBuf::from(&path);
    let meta = tokio::fs::metadata(&file_path)
        .await
        .map_err(|e| format!("Cannot read file: {e}"))?;
    if !meta.is_file() {
        return Err("Only individual files can be uploaded to bzzhr (zip folders first).".to_string());
    }
    let total = meta.len();
    let filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file.bin")
        .to_string();

    let encoded_name = urlencoding::encode(&filename);
    let mut target_url = format!("{BZZHR_UPLOAD_BASE}/{encoded_name}");
    let clean_note = note
        .map(|n| n.trim().chars().take(500).collect::<String>())
        .filter(|n| !n.is_empty());
    if let Some(ref n) = clean_note {
        let encoded_note = base64::engine::general_purpose::STANDARD.encode(n.as_bytes());
        target_url.push_str(&format!("?note={}", urlencoding::encode(&encoded_note)));
    }

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    cancels.0.lock().unwrap().insert(upload_id.clone(), cancel_tx);

    let file = tokio::fs::File::open(&file_path)
        .await
        .map_err(|e| {
            cancels.0.lock().unwrap().remove(&upload_id);
            format!("Cannot open file: {e}")
        })?;

    let app_stream = app.clone();
    let uid_stream = upload_id.clone();
    let fname_stream = filename.clone();
    let started = std::time::Instant::now();
    let last_emit = std::sync::Arc::new(std::sync::Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1)));

    let _ = app.emit(
        "raktakto://bzzhr-progress",
        BzzhrUploadProgress {
            upload_id: upload_id.clone(),
            filename: filename.clone(),
            uploaded: 0,
            total,
            percent: 0.0,
            speed_bps: 0,
            status: "uploading".to_string(),
        },
    );

    let stream = futures_util::stream::unfold(
        (file, 0u64, cancel_rx, last_emit),
        move |(mut f, mut sent, rx, emit_gate)| {
            let app_c = app_stream.clone();
            let uid_c = uid_stream.clone();
            let fname_c = fname_stream.clone();
            async move {
                if *rx.borrow() {
                    return Some((Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "Upload cancelled")), (f, sent, rx, emit_gate)));
                }
                let mut buf = vec![0u8; 256 * 1024];
                match f.read(&mut buf).await {
                    Ok(0) => None,
                    Ok(n) => {
                        buf.truncate(n);
                        sent += n as u64;
                        let should_emit = {
                            let mut gate = emit_gate.lock().unwrap();
                            if gate.elapsed().as_millis() >= 90 || (total > 0 && sent >= total) {
                                *gate = std::time::Instant::now();
                                true
                            } else {
                                false
                            }
                        };
                        if should_emit {
                            let elapsed = started.elapsed().as_secs_f64().max(0.001);
                            let speed_bps = (sent as f64 / elapsed) as u64;
                            let percent = if total > 0 {
                                (sent as f64 / total as f64) * 100.0
                            } else {
                                0.0
                            };
                            let _ = app_c.emit(
                                "raktakto://bzzhr-progress",
                                BzzhrUploadProgress {
                                    upload_id: uid_c,
                                    filename: fname_c,
                                    uploaded: sent,
                                    total,
                                    percent,
                                    speed_bps,
                                    status: "uploading".to_string(),
                                },
                            );
                        }
                        Some((Ok::<bytes::Bytes, std::io::Error>(bytes::Bytes::from(buf)), (f, sent, rx, emit_gate)))
                    }
                    Err(e) => Some((Err(e), (f, sent, rx, emit_gate))),
                }
            }
        },
    );

    let client = reqwest::Client::builder()
        .user_agent(format!("raktakto-drop/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| {
            cancels.0.lock().unwrap().remove(&upload_id);
            e.to_string()
        })?;

    let mut req = client
        .put(&target_url)
        .header("Content-Length", total.to_string())
        .body(reqwest::Body::wrap_stream(stream));

    if let Some(tok) = account_id.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        req = req.header("Authorization", format!("Bearer {tok}"));
    }

    let resp_res = req.send().await;
    cancels.0.lock().unwrap().remove(&upload_id);

    let resp = resp_res.map_err(|e| {
        let msg = e.to_string();
        if msg.to_lowercase().contains("cancel") || msg.to_lowercase().contains("interrupted") {
            "Upload cancelled".to_string()
        } else {
            format!("bzzhr upload failed: {msg}")
        }
    })?;

    let status_code = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !status_code.is_success() {
        return Err(format!("bzzhr returned HTTP {status_code}: {}", body.chars().take(240).collect::<String>()));
    }

    let file_id = parse_bzzhr_id(&body)
        .ok_or_else(|| format!("Unexpected bzzhr response: {}", body.chars().take(240).collect::<String>()))?;
    let public_url = format!("{BZZHR_PUBLIC_BASE}/{file_id}");

    let _ = app.emit(
        "raktakto://bzzhr-progress",
        BzzhrUploadProgress {
            upload_id: upload_id.clone(),
            filename: filename.clone(),
            uploaded: total,
            total,
            percent: 100.0,
            speed_bps: 0,
            status: "completed".to_string(),
        },
    );

    Ok(BzzhrUploadResult {
        upload_id,
        file_id,
        url: public_url,
        filename,
        size: total,
        note: clean_note,
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0),
    })
}

#[tauri::command]
fn cmd_cancel_bzzhr(cancels: State<'_, BzzhrCancelMap>, upload_id: String) {
    if let Some(tx) = cancels.0.lock().unwrap().remove(&upload_id) {
        let _ = tx.send(true);
    }
}

const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/jarif098/raktakto-drop/releases/latest";

#[derive(Debug, Clone, Serialize)]
struct UpdateCheckResult {
    update_available: bool,
    current_version: String,
    latest_version: String,
    release_url: String,
    release_notes: String,
    download_url: Option<String>,
    asset_name: Option<String>,
    asset_size: u64,
}

#[derive(Debug, Clone, Serialize)]
struct UpdateDownloadProgress {
    downloaded: u64,
    total: u64,
    percent: f64,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let trimmed = v.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
async fn cmd_check_update() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .user_agent(format!("raktakto-drop/{current}"))
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let rel: GithubRelease = client
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("GitHub API error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid release JSON: {e}"))?;

    let latest_clean = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    let update_available = parse_semver(&latest_clean) > parse_semver(&current);

    let asset = rel.assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        if cfg!(target_os = "windows") {
            lower.ends_with(".exe") || lower.ends_with(".msi")
        } else if cfg!(target_os = "macos") {
            lower.ends_with(".dmg")
        } else {
            lower.ends_with(".appimage") || lower.ends_with(".deb")
        }
    });

    Ok(UpdateCheckResult {
        update_available,
        current_version: current,
        latest_version: latest_clean,
        release_url: rel.html_url,
        release_notes: rel.body,
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
        asset_size: asset.map(|a| a.size).unwrap_or(0),
    })
}

#[tauri::command]
async fn cmd_install_update(
    app: tauri::AppHandle,
    download_url: String,
    asset_name: String,
) -> Result<(), String> {
    let current = env!("CARGO_PKG_VERSION");
    let client = reqwest::Client::builder()
        .user_agent(format!("raktakto-drop/{current}"))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download error: {e}"))?;

    let total = resp.content_length().unwrap_or(0);
    let safe_name: String = asset_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let dest = std::env::temp_dir().join(format!("raktakto-update-{safe_name}"));

    let mut file = tokio::fs::File::create(&dest)
        .await
        .map_err(|e| format!("Cannot create installer file: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Download interrupted: {e}"))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Write error: {e}"))?;
        downloaded += chunk.len() as u64;
        if last_emit.elapsed().as_millis() >= 80 || (total > 0 && downloaded >= total) {
            last_emit = std::time::Instant::now();
            let percent = if total > 0 {
                (downloaded as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            let _ = app.emit(
                "raktakto://update-progress",
                UpdateDownloadProgress {
                    downloaded,
                    total,
                    percent,
                },
            );
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(&dest)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
        if let Some(state) = app.try_state::<AppState>() {
            state.engine.shutdown();
        }
        app.exit(0);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = tauri_plugin_opener::open_path(&dest, None::<&str>);
    }

    Ok(())
}

struct AppState {
    engine: RaktaktoEngine,
}

fn map_err(e: raktakto_core::RaktaktoError) -> String {
    e.to_string()
}

#[tauri::command]
fn cmd_local_info(state: State<'_, AppState>) -> LocalNodeInfo {
    state.engine.local_info()
}

#[tauri::command]
fn cmd_rotate_pin(state: State<'_, AppState>) -> LocalNodeInfo {
    state.engine.rotate_pairing_pin()
}

#[tauri::command]
fn cmd_list_devices(state: State<'_, AppState>) -> Vec<DeviceInfo> {
    state.engine.list_devices()
}

#[tauri::command]
fn cmd_list_universal_feed(state: State<'_, AppState>) -> Result<Vec<UniversalDropItem>, String> {
    state.engine.list_universal_feed(300).map_err(map_err)
}

#[tauri::command]
fn cmd_list_history(
    state: State<'_, AppState>,
    channel: Option<DropChannel>,
) -> Result<Vec<HistoryEntry>, String> {
    state.engine.list_history(channel, 300).map_err(map_err)
}

#[tauri::command]
fn cmd_list_active_transfers(state: State<'_, AppState>) -> Vec<TransferProgress> {
    state.engine.list_active_transfers()
}

#[tauri::command]
fn cmd_list_pending_offers(state: State<'_, AppState>) -> Vec<PrivateOfferRequest> {
    state.engine.list_pending_private_offers()
}

#[tauri::command]
fn cmd_list_pending_pairs(state: State<'_, AppState>) -> Vec<PairingRequestPrompt> {
    state.engine.list_pending_pair_requests()
}

#[tauri::command]
fn cmd_get_settings(state: State<'_, AppState>) -> AppSettings {
    state.engine.get_settings()
}

#[tauri::command]
async fn cmd_update_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.engine.update_settings(settings).await.map_err(map_err)
}

#[tauri::command]
async fn cmd_pair_qr(state: State<'_, AppState>, uri: String) -> Result<DeviceInfo, String> {
    state.engine.pair_via_qr_uri(&uri).await.map_err(map_err)
}

#[tauri::command]
async fn cmd_pair_manual(
    state: State<'_, AppState>,
    address: String,
    pin: Option<String>,
) -> Result<DeviceInfo, String> {
    state
        .engine
        .pair_manual(&address, pin)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_pair_device(
    state: State<'_, AppState>,
    device_id: String,
    pin: Option<String>,
) -> Result<DeviceInfo, String> {
    state
        .engine
        .pair_discovered_device(&device_id, pin)
        .await
        .map_err(map_err)
}

#[tauri::command]
fn cmd_respond_pair(
    state: State<'_, AppState>,
    request_id: String,
    accept: bool,
) -> Result<(), String> {
    state
        .engine
        .respond_pairing_request(&request_id, accept)
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_revoke_device(state: State<'_, AppState>, device_id: String) -> Result<(), String> {
    state.engine.revoke_device(&device_id).await.map_err(map_err)
}

#[tauri::command]
async fn cmd_drop_universal_text(
    state: State<'_, AppState>,
    text: String,
) -> Result<UniversalDropItem, String> {
    state.engine.drop_universal_text(text).await.map_err(map_err)
}

#[tauri::command]
async fn cmd_drop_universal_paths(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<UniversalDropItem, String> {
    let pbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    state
        .engine
        .drop_universal_paths(pbufs)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_drop_universal_bytes(
    state: State<'_, AppState>,
    filename: String,
    bytes_base64: String,
) -> Result<UniversalDropItem, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bytes_base64)
        .map_err(|e| format!("base64 decode error: {e}"))?;
    state
        .engine
        .drop_universal_bytes(filename, bytes)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_delete_universal_item(
    state: State<'_, AppState>,
    item_id: String,
) -> Result<(), String> {
    state
        .engine
        .delete_universal_item(&item_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_download_universal_item(
    state: State<'_, AppState>,
    item_id: String,
    dest_dir: Option<String>,
) -> Result<TransferProgress, String> {
    state
        .engine
        .download_universal_item(&item_id, dest_dir.map(PathBuf::from))
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_send_private_paths(
    state: State<'_, AppState>,
    peer_ids: Vec<String>,
    paths: Vec<String>,
) -> Result<Vec<TransferProgress>, String> {
    let pbufs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    state
        .engine
        .send_private_paths(peer_ids, pbufs)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_send_private_text(
    state: State<'_, AppState>,
    peer_ids: Vec<String>,
    text: String,
) -> Result<Vec<TransferProgress>, String> {
    state
        .engine
        .send_private_text(peer_ids, text)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_send_private_bytes(
    state: State<'_, AppState>,
    peer_ids: Vec<String>,
    filename: String,
    bytes_base64: String,
) -> Result<Vec<TransferProgress>, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bytes_base64)
        .map_err(|e| format!("base64 decode error: {e}"))?;
    state
        .engine
        .send_private_bytes(peer_ids, filename, bytes)
        .await
        .map_err(map_err)
}

#[tauri::command]
fn cmd_respond_private_offer(
    state: State<'_, AppState>,
    transfer_id: String,
    accept: bool,
) -> Result<(), String> {
    state
        .engine
        .respond_private_offer(&transfer_id, accept)
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_cancel_transfer(
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<(), String> {
    state
        .engine
        .cancel_transfer(&transfer_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
async fn cmd_retry_private_transfer(
    state: State<'_, AppState>,
    transfer_id: String,
) -> Result<TransferProgress, String> {
    state
        .engine
        .retry_private_transfer(&transfer_id)
        .await
        .map_err(map_err)
}

#[tauri::command]
fn cmd_read_text_preview(path: String) -> Result<String, String> {
    let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&buf[..n]).to_string())
}

#[tauri::command]
fn cmd_clear_universal_feed(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.clear_universal_feed().map_err(map_err)
}

#[tauri::command]
fn cmd_clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.engine.clear_history().map_err(map_err)
}

/// Custom zero-bloat streaming media protocol (`raktakto://localhost/<encoded_path>`)
/// with HTTP Range support so huge videos/audio/PDFs preview instantaneously without loading into RAM.
fn handle_media_protocol(
    req: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let raw_path = req.uri().path();
    let trimmed = raw_path.trim_start_matches('/');
    let decoded_raw = urlencoding::decode(trimmed).unwrap_or_default().into_owned();
    let decoded = if cfg!(unix) && !decoded_raw.starts_with('/') {
        format!("/{decoded_raw}")
    } else {
        decoded_raw
    };
    let path = Path::new(&decoded);

    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => {
            return tauri::http::Response::builder()
                .status(404)
                .body(Vec::new())
                .unwrap();
        }
    };

    let total_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();

    if let Some(range_val) = req.headers().get("range").and_then(|v| v.to_str().ok()) {
        if let Some(spec) = range_val.strip_prefix("bytes=") {
            let mut parts = spec.split('-');
            let start: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let max_chunk: u64 = 2 * 1024 * 1024;
            let requested_end = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_else(|| (start + max_chunk - 1).min(total_len.saturating_sub(1)));
            let end = requested_end
                .min(start + max_chunk - 1)
                .min(total_len.saturating_sub(1));

            if start <= end && total_len > 0 {
                let len = (end - start + 1) as usize;
                let mut buf = vec![0u8; len];
                if file.seek(SeekFrom::Start(start)).is_ok() && file.read_exact(&mut buf).is_ok() {
                    return tauri::http::Response::builder()
                        .status(206)
                        .header("Content-Type", mime)
                        .header("Accept-Ranges", "bytes")
                        .header("Content-Length", len.to_string())
                        .header("Content-Range", format!("bytes {start}-{end}/{total_len}"))
                        .body(buf)
                        .unwrap();
                }
            }
        }
    }

    // Non-range request (e.g. image/PDF): cap to 32 MiB to preserve ultra-low RAM
    let read_len = total_len.min(32 * 1024 * 1024) as usize;
    let mut buf = vec![0u8; read_len];
    let _ = file.read_exact(&mut buf);
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", buf.len().to_string())
        .body(buf)
        .unwrap()
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("raktakto", |_ctx, req| handle_media_protocol(req))
        .setup(|app| {
            let app_handle = app.handle().clone();
            let engine = tauri::async_runtime::block_on(async {
                RaktaktoEngine::start(EngineConfig::default()).await
            })?;

            // Forward real-time Rust core events to WebView UI
            let mut rx = engine.subscribe();
            let emitter_handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = rx.recv().await {
                    let _ = emitter_handle.emit("raktakto://event", &ev);
                }
            });

            app.manage(AppState { engine });
            app.manage(BzzhrCancelMap(Mutex::new(HashMap::new())));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    state.engine.shutdown();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            cmd_local_info,
            cmd_rotate_pin,
            cmd_list_devices,
            cmd_list_universal_feed,
            cmd_list_history,
            cmd_list_active_transfers,
            cmd_list_pending_offers,
            cmd_list_pending_pairs,
            cmd_get_settings,
            cmd_update_settings,
            cmd_pair_qr,
            cmd_pair_manual,
            cmd_pair_device,
            cmd_respond_pair,
            cmd_revoke_device,
            cmd_drop_universal_text,
            cmd_drop_universal_paths,
            cmd_drop_universal_bytes,
            cmd_delete_universal_item,
            cmd_download_universal_item,
            cmd_send_private_paths,
            cmd_send_private_text,
            cmd_send_private_bytes,
            cmd_respond_private_offer,
            cmd_cancel_transfer,
            cmd_retry_private_transfer,
            cmd_read_text_preview,
            cmd_clear_universal_feed,
            cmd_clear_history,
            cmd_check_update,
            cmd_install_update,
            cmd_upload_bzzhr,
            cmd_cancel_bzzhr,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Raktakto Drop");
}
