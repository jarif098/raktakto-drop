use crate::config::{AppSettings, DeviceOs, EngineConfig, MAX_INLINE_TEXT_BYTES};
use crate::discovery::{DiscoveredPeer, DiscoveryService};
use crate::error::{RaktaktoError, Result};
use crate::identity::{extract_peer_fingerprint, format_short_fingerprint, DeviceIdentity};
use crate::models::{
    AppEvent, ConnectionStatus, DeviceInfo, DropChannel, DropContentKind, HistoryEntry,
    LocalNodeInfo, ManifestFileEntry, PairingRequestPrompt, PrivateOfferRequest, TransferDirection,
    TransferProgress, TransferStatus, UniversalDropItem, UniversalTombstone,
};
use crate::pairing::{derive_verification_code, parse_pairing_uri, PairingManager};
use crate::preview::{
    build_manifest_for_paths, classify_path, classify_text, generate_image_thumbnail,
    get_local_lan_ips, hash_file_streaming, sanitize_rel_path,
};
use crate::protocol::{
    read_json_frame, write_json_frame, ControlMessage, PrivateControlMessage, PrivateDataAck,
    PrivateDataFooter, PrivateDataHeader, StreamChannel, UniversalPullRequest,
    UniversalPullResponse, UniversalSyncMessage,
};
use crate::storage::Storage;
use crate::transfer::{
    prepare_resume_offset, receive_file_from_reader, stream_file_to_writer,
};
use crate::transport::{connect_peer, create_quic_endpoint};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

const PROTOCOL_VERSION: u16 = 1;

#[derive(Clone)]
struct PeerRecord {
    info: DeviceInfo,
    conn: Option<quinn::Connection>,
}

struct ActiveTransferHandle {
    progress: TransferProgress,
    cancel: CancellationToken,
}

struct PendingPairEntry {
    prompt: PairingRequestPrompt,
    tx: oneshot::Sender<bool>,
}

struct PendingPrivateOfferEntry {
    offer: PrivateOfferRequest,
    tx: oneshot::Sender<bool>,
}

struct AcceptedIncomingPrivate {
    sender_id: String,
    _sender_name: String,
    title: String,
    kind: DropContentKind,
    total_size: u64,
    files: Vec<ManifestFileEntry>,
    bytes_completed_prior_files: u64,
    files_completed: u32,
    first_saved_path: Option<PathBuf>,
    cancel: CancellationToken,
    created_at: i64,
}

#[derive(Clone)]
struct RetryPrivateSpec {
    peer_id: String,
    paths: Option<Vec<PathBuf>>,
    text: Option<String>,
    inline_file: Option<(String, Vec<u8>)>,
}

struct EngineInner {
    identity: DeviceIdentity,
    local_os: DeviceOs,
    data_dir: PathBuf,
    storage: Arc<Storage>,
    settings: RwLock<AppSettings>,
    shared_device_name: Arc<RwLock<String>>,
    pairing: PairingManager,
    endpoint: quinn::Endpoint,
    listen_port: u16,
    peers: RwLock<HashMap<String, PeerRecord>>,
    /// Locally originated Universal Drop source paths (`item_id` -> ordered file paths matching `item.files`).
    local_item_sources: RwLock<HashMap<String, Vec<PathBuf>>>,
    active_transfers: RwLock<HashMap<String, ActiveTransferHandle>>,
    pending_pair_requests: Mutex<HashMap<String, PendingPairEntry>>,
    pending_private_offers: Mutex<HashMap<String, PendingPrivateOfferEntry>>,
    accepted_incoming_private: Mutex<HashMap<String, AcceptedIncomingPrivate>>,
    retry_private_specs: Mutex<HashMap<String, RetryPrivateSpec>>,
    discovery: Mutex<Option<DiscoveryService>>,
    events_tx: broadcast::Sender<AppEvent>,
    shutdown: CancellationToken,
}

/// Primary entry point shared by Desktop (Tauri v2), Android (JNI), iOS (Swift FFI), and CLI.
#[derive(Clone)]
pub struct RaktaktoEngine {
    inner: Arc<EngineInner>,
}

impl RaktaktoEngine {
    pub async fn start(config: EngineConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.data_dir)?;
        let identity = DeviceIdentity::load_or_create(&config.data_dir)?;
        let storage = Arc::new(Storage::open(&config.data_dir.join("raktakto.db"))?);

        let default_settings =
            AppSettings::default_with_paths(&config.data_dir, config.download_dir.clone());
        let mut settings = storage.load_settings(&default_settings)?;
        if let Some(name) = config.device_name_override {
            settings.device_name = name;
        }
        if let Some(dl) = config.download_dir {
            settings.download_dir = dl;
        }
        if let Some(port) = config.listen_port {
            settings.listen_port = port;
        }
        std::fs::create_dir_all(&settings.download_dir)?;
        storage.save_settings(&settings)?;

        let local_os = config.os_override.unwrap_or_else(DeviceOs::current);

        // Bind QUIC endpoint (fall back to ephemeral port 0 if default port is busy on same host).
        let (endpoint, actual_port) = match create_quic_endpoint(&identity, settings.listen_port) {
            Ok(pair) => pair,
            Err(e) if settings.listen_port != 0 => {
                warn!(
                    "QUIC port {} unavailable ({e}); falling back to OS-assigned port",
                    settings.listen_port
                );
                create_quic_endpoint(&identity, 0)?
            }
            Err(e) => return Err(e),
        };

        let shared_device_name = Arc::new(RwLock::new(settings.device_name.clone()));
        let (events_tx, _) = broadcast::channel(512);
        let shutdown = CancellationToken::new();

        // Hydrate known trusted devices from SQLite as Offline until discovered/connected.
        let mut initial_peers = HashMap::new();
        for dev in storage.list_trusted_devices()? {
            initial_peers.insert(
                dev.device_id.clone(),
                PeerRecord {
                    info: dev,
                    conn: None,
                },
            );
        }

        // Hydrate local_item_sources for locally originated items still present on disk.
        let mut initial_sources = HashMap::new();
        for item in storage.list_universal_items(500)? {
            if item.available_locally {
                if let Some(ref lp) = item.local_path {
                    let p = PathBuf::from(lp);
                    if p.exists() {
                        if item.file_count == 1 && p.is_file() {
                            initial_sources.insert(item.id.clone(), vec![p]);
                        } else if p.is_dir() {
                            let resolved: Vec<PathBuf> = item
                                .files
                                .iter()
                                .map(|f| {
                                    // If p is the folder itself, strip leading folder name if needed
                                    let rel = Path::new(&f.rel_path);
                                    let direct = p.join(rel);
                                    if direct.exists() {
                                        direct
                                    } else if let Some(parent) = p.parent() {
                                        parent.join(rel)
                                    } else {
                                        direct
                                    }
                                })
                                .collect();
                            initial_sources.insert(item.id.clone(), resolved);
                        }
                    }
                }
            }
        }

        let inner = Arc::new(EngineInner {
            identity,
            local_os,
            data_dir: config.data_dir.clone(),
            storage,
            settings: RwLock::new(settings.clone()),
            shared_device_name: shared_device_name.clone(),
            pairing: PairingManager::new(),
            endpoint,
            listen_port: actual_port,
            peers: RwLock::new(initial_peers),
            local_item_sources: RwLock::new(initial_sources),
            active_transfers: RwLock::new(HashMap::new()),
            pending_pair_requests: Mutex::new(HashMap::new()),
            pending_private_offers: Mutex::new(HashMap::new()),
            accepted_incoming_private: Mutex::new(HashMap::new()),
            retry_private_specs: Mutex::new(HashMap::new()),
            discovery: Mutex::new(None),
            events_tx,
            shutdown: shutdown.clone(),
        });

        let engine = Self {
            inner: inner.clone(),
        };

        // Start QUIC accept loop
        engine.spawn_accept_loop();

        // Start LAN Discovery (mDNS + UDP broadcast fallback)
        if config.enable_discovery && (settings.enable_mdns || settings.enable_udp_beacon) {
            let (disc_tx, disc_rx) = mpsc::unbounded_channel();
            match DiscoveryService::start(
                inner.identity.device_id.clone(),
                shared_device_name,
                local_os,
                inner.identity.fingerprint.clone(),
                actual_port,
                config.beacon_port,
                settings.enable_mdns,
                settings.enable_udp_beacon,
                disc_tx,
                shutdown.clone(),
            ) {
                Ok(svc) => {
                    *inner.discovery.lock().unwrap() = Some(svc);
                    engine.spawn_discovery_consumer(disc_rx);
                }
                Err(e) => warn!("Discovery failed to start: {e}"),
            }
        }

        // Start periodic auto-reconnector for trusted peers
        engine.spawn_reconnector_loop();

        let node_info = engine.local_info();
        engine.emit(AppEvent::NodeReady(node_info.clone()));
        info!(
            "Raktakto Drop node '{}' ({}) listening on UDP/QUIC port {} [fp={}]",
            node_info.name, node_info.device_id, node_info.port, node_info.short_fingerprint
        );

        Ok(engine)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.inner.events_tx.subscribe()
    }

    pub fn shutdown(&self) {
        self.inner.shutdown.cancel();
        if let Some(svc) = self.inner.discovery.lock().unwrap().take() {
            svc.shutdown();
        }
        self.inner.endpoint.close(0u32.into(), b"shutdown");
    }

    fn emit(&self, ev: AppEvent) {
        let _ = self.inner.events_tx.send(ev);
    }

    // =========================================================================
    // Public Read / Settings / Identity APIs
    // =========================================================================

    pub fn local_info(&self) -> LocalNodeInfo {
        let settings = self.inner.settings.read().unwrap().clone();
        let ips = get_local_lan_ips();
        let primary_ip = ips.first().cloned().unwrap_or_else(|| "127.0.0.1".to_string());
        let pin = self.inner.pairing.current_pin();
        let uri = self.inner.pairing.build_pairing_uri(
            &primary_ip,
            self.inner.listen_port,
            &self.inner.identity.device_id,
            &self.inner.identity.fingerprint,
            &settings.device_name,
        );
        let qr_svg = PairingManager::render_qr_svg(&uri);
        LocalNodeInfo {
            device_id: self.inner.identity.device_id.clone(),
            name: settings.device_name,
            os: self.inner.local_os,
            fingerprint: self.inner.identity.fingerprint.clone(),
            short_fingerprint: self.inner.identity.short_fingerprint.clone(),
            local_ips: ips,
            port: self.inner.listen_port,
            pairing_pin: pin,
            pairing_uri: uri,
            qr_svg,
        }
    }

    pub fn rotate_pairing_pin(&self) -> LocalNodeInfo {
        self.inner.pairing.rotate();
        let info = self.local_info();
        self.emit(AppEvent::NodeReady(info.clone()));
        info
    }

    pub fn get_settings(&self) -> AppSettings {
        self.inner.settings.read().unwrap().clone()
    }

    pub async fn update_settings(&self, mut new_settings: AppSettings) -> Result<AppSettings> {
        if new_settings.device_name.trim().is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "device name cannot be empty".to_string(),
            ));
        }
        new_settings.device_name = new_settings.device_name.trim().to_string();
        std::fs::create_dir_all(&new_settings.download_dir)?;
        self.inner.storage.save_settings(&new_settings)?;

        let old_name = {
            let mut s = self.inner.settings.write().unwrap();
            let prev = s.device_name.clone();
            *s = new_settings.clone();
            prev
        };
        *self.inner.shared_device_name.write().unwrap() = new_settings.device_name.clone();

        if old_name != new_settings.device_name {
            // Notify all connected LAN peers of rename
            let conns = self.connected_all_connections();
            let device_id = self.inner.identity.device_id.clone();
            let new_name = new_settings.device_name.clone();
            for (_pid, conn) in conns {
                let msg = ControlMessage::DeviceRenamed {
                    device_id: device_id.clone(),
                    new_name: new_name.clone(),
                };
                tokio::spawn(async move {
                    if let Ok((mut send, _recv)) = conn.open_bi().await {
                        let _ = send.write_u8(StreamChannel::Control as u8).await;
                        let _ = write_json_frame(&mut send, &msg).await;
                        let _ = send.finish();
                    }
                });
            }
        }

        self.emit(AppEvent::SettingsUpdated(new_settings.clone()));
        self.emit(AppEvent::NodeReady(self.local_info()));
        Ok(new_settings)
    }

    pub fn list_devices(&self) -> Vec<DeviceInfo> {
        let mut list: Vec<DeviceInfo> = self
            .inner
            .peers
            .read()
            .unwrap()
            .values()
            .map(|p| {
                let mut info = p.info.clone();
                if let Some(ref conn) = p.conn {
                    if conn.close_reason().is_none() {
                        info.status = ConnectionStatus::Connected;
                        info.rtt_ms = Some(conn.rtt().as_millis() as u32);
                    }
                }
                info
            })
            .collect();
        list.sort_by(|a, b| {
            let score = |d: &DeviceInfo| match (d.status, d.trusted) {
                (ConnectionStatus::Connected, true) => 0,
                (ConnectionStatus::Connected, false) => 1,
                (ConnectionStatus::Connecting, _) => 2,
                (ConnectionStatus::Discovered, _) => 3,
                (ConnectionStatus::Offline, _) => 4,
            };
            score(a)
                .cmp(&score(b))
                .then_with(|| b.last_seen.cmp(&a.last_seen))
        });
        list
    }

    pub fn list_universal_feed(&self, limit: usize) -> Result<Vec<UniversalDropItem>> {
        self.inner.storage.list_universal_items(limit)
    }

    pub fn list_history(
        &self,
        channel: Option<DropChannel>,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>> {
        self.inner.storage.list_history(channel, limit)
    }

    pub fn list_active_transfers(&self) -> Vec<TransferProgress> {
        let mut items: Vec<TransferProgress> = self
            .inner
            .active_transfers
            .read()
            .unwrap()
            .values()
            .map(|h| h.progress.clone())
            .collect();
        items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        items
    }

    pub fn list_pending_private_offers(&self) -> Vec<PrivateOfferRequest> {
        self.inner
            .pending_private_offers
            .lock()
            .unwrap()
            .values()
            .map(|e| e.offer.clone())
            .collect()
    }

    pub fn list_pending_pair_requests(&self) -> Vec<PairingRequestPrompt> {
        self.inner
            .pending_pair_requests
            .lock()
            .unwrap()
            .values()
            .map(|e| e.prompt.clone())
            .collect()
    }

    pub fn clear_universal_feed(&self) -> Result<()> {
        self.inner.storage.clear_universal_feed()?;
        self.emit(AppEvent::UniversalFeedSynced { count: 0 });
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        self.inner.storage.clear_history()
    }

    // =========================================================================
    // Pairing & Device Trust APIs
    // =========================================================================

    /// Pair via scanned/pasted QR URI (`raktakto://pair?...`).
    /// Cryptographically pins and verifies the remote peer's TLS certificate fingerprint against the QR code.
    pub async fn pair_via_qr_uri(&self, uri: &str) -> Result<DeviceInfo> {
        let parsed = parse_pairing_uri(uri)?;
        let addr_str = format!("{}:{}", parsed.ip, parsed.port);
        let addr: SocketAddr = addr_str.parse().map_err(|_| {
            RaktaktoError::Pairing(format!("invalid IP:port in QR URI: {addr_str}"))
        })?;
        self.pair_with_address(
            addr,
            Some(parsed.token),
            Some(parsed.fingerprint),
        )
        .await
    }

    /// Connect manually by IP:Port (or discovered device IP) with an optional 6-digit PIN.
    /// If PIN is omitted, the remote device displays an interactive Approve/Deny prompt with matching verification code.
    pub async fn pair_manual(&self, address: &str, pin: Option<String>) -> Result<DeviceInfo> {
        let addr: SocketAddr = if address.contains(':') {
            address.trim().parse().map_err(|_| {
                RaktaktoError::InvalidInput(format!("invalid socket address: {address}"))
            })?
        } else {
            let ip: IpAddr = address.trim().parse().map_err(|_| {
                RaktaktoError::InvalidInput(format!("invalid IP address: {address}"))
            })?;
            SocketAddr::new(ip, crate::config::DEFAULT_QUIC_PORT)
        };
        let cleaned_pin = pin.and_then(|p| {
            let t = p.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        });
        self.pair_with_address(addr, cleaned_pin, None).await
    }

    /// Pair with an already-discovered LAN device by its `device_id`.
    pub async fn pair_discovered_device(
        &self,
        device_id: &str,
        pin: Option<String>,
    ) -> Result<DeviceInfo> {
        let (addr_str, port) = {
            let peers = self.inner.peers.read().unwrap();
            let rec = peers
                .get(device_id)
                .ok_or_else(|| RaktaktoError::PeerNotConnected(device_id.to_string()))?;
            let ip = rec
                .info
                .addresses
                .iter()
                .find(|a| {
                    a.parse::<IpAddr>()
                        .map(|ip| !ip.is_loopback() && !ip.is_unspecified())
                        .unwrap_or(false)
                })
                .or_else(|| rec.info.addresses.first())
                .cloned()
                .ok_or_else(|| RaktaktoError::PeerNotConnected(device_id.to_string()))?;
            (ip, rec.info.port)
        };
        let sa: SocketAddr = format!("{addr_str}:{port}")
            .parse()
            .map_err(|_| RaktaktoError::InvalidInput(format!("bad peer address {addr_str}:{port}")))?;
        self.pair_with_address(sa, pin, None).await
    }

    async fn pair_with_address(
        &self,
        addr: SocketAddr,
        pin_or_token: Option<String>,
        expected_fingerprint: Option<String>,
    ) -> Result<DeviceInfo> {
        let conn = connect_peer(&self.inner.endpoint, addr).await?;
        let peer_fp = extract_peer_fingerprint(&conn)?;

        if let Some(ref expected) = expected_fingerprint {
            if !peer_fp.eq_ignore_ascii_case(expected) {
                conn.close(1u32.into(), b"fingerprint mismatch");
                return Err(RaktaktoError::Pairing(format!(
                    "TLS certificate fingerprint mismatch (possible MITM): expected {}, got {}",
                    format_short_fingerprint(expected),
                    format_short_fingerprint(&peer_fp)
                )));
            }
        }

        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| RaktaktoError::Transport(format!("open control stream: {e}")))?;

        send.write_u8(StreamChannel::Control as u8).await?;
        let req = ControlMessage::PairRequest {
            device_id: self.inner.identity.device_id.clone(),
            device_name: self.inner.settings.read().unwrap().device_name.clone(),
            os: self.inner.local_os,
            listen_port: self.inner.listen_port,
            pin_or_token,
        };
        write_json_frame(&mut send, &req).await?;
        let _ = send.finish();

        let resp: ControlMessage = tokio::time::timeout(
            Duration::from_secs(60),
            read_json_frame(&mut recv),
        )
        .await
        .map_err(|_| RaktaktoError::Pairing("pairing approval timed out".to_string()))??;

        match resp {
            ControlMessage::PairResponse {
                accepted: true,
                device_id,
                device_name,
                os,
                listen_port,
                ..
            } => {
                let ip_str = addr.ip().to_string();
                self.inner.storage.upsert_trusted_device(
                    &device_id,
                    &device_name,
                    os,
                    &peer_fp,
                    Some(&ip_str),
                    listen_port,
                )?;
                let dev_info = self.register_live_connection(
                    device_id.clone(),
                    device_name.clone(),
                    os,
                    peer_fp,
                    ip_str,
                    listen_port,
                    true,
                    conn.clone(),
                );
                self.spawn_connection_dispatcher(conn, device_id.clone(), true);
                self.trigger_universal_sync(&device_id);
                self.emit(AppEvent::PairingCompleted {
                    device_id,
                    device_name,
                    accepted: true,
                    reason: None,
                });
                Ok(dev_info)
            }
            ControlMessage::PairResponse {
                accepted: false,
                reason,
                ..
            } => {
                conn.close(2u32.into(), b"pairing rejected");
                Err(RaktaktoError::Pairing(
                    reason.unwrap_or_else(|| "remote device declined pairing".to_string()),
                ))
            }
            other => {
                conn.close(2u32.into(), b"unexpected response");
                Err(RaktaktoError::Pairing(format!(
                    "unexpected pairing response: {other:?}"
                )))
            }
        }
    }

    /// User approves or denies an incoming interactive pairing prompt.
    pub fn respond_pairing_request(&self, request_id: &str, accept: bool) -> Result<()> {
        let entry = self
            .inner
            .pending_pair_requests
            .lock()
            .unwrap()
            .remove(request_id)
            .ok_or_else(|| RaktaktoError::ItemNotFound(request_id.to_string()))?;
        let _ = entry.tx.send(accept);
        Ok(())
    }

    /// Revoke trust for a device and terminate its active QUIC connection immediately.
    pub async fn revoke_device(&self, device_id: &str) -> Result<()> {
        self.inner.storage.remove_trusted_device(device_id)?;
        let maybe_conn = {
            let mut peers = self.inner.peers.write().unwrap();
            if let Some(rec) = peers.get_mut(device_id) {
                rec.info.trusted = false;
                rec.info.status = ConnectionStatus::Offline;
                rec.conn.take()
            } else {
                None
            }
        };

        if let Some(conn) = maybe_conn {
            if let Ok((mut send, _recv)) = conn.open_bi().await {
                let _ = send.write_u8(StreamChannel::Control as u8).await;
                let _ = write_json_frame(
                    &mut send,
                    &ControlMessage::Unpair {
                        device_id: self.inner.identity.device_id.clone(),
                    },
                )
                .await;
                let _ = send.finish();
            }
            conn.close(3u32.into(), b"unpaired");
        }

        self.emit(AppEvent::DeviceRemoved {
            device_id: device_id.to_string(),
        });
        Ok(())
    }

    // =========================================================================
    // Universal Drop APIs (Shared Metadata Feed + On-Demand Streaming)
    // =========================================================================

    /// Drop plain text, URL, or clipboard snippet into the Universal Drop shared feed.
    pub async fn drop_universal_text(&self, text: String) -> Result<UniversalDropItem> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "text content cannot be empty".to_string(),
            ));
        }

        let (kind, mime) = classify_text(trimmed);
        let now = chrono::Utc::now().timestamp_millis();
        let id = Uuid::now_v7().to_string();
        let bytes_len = text.len() as u64;
        let hash = blake3::hash(text.as_bytes()).to_hex().to_string();

        // If text exceeds inline limit, store it as a local UTF-8 file and stream on demand.
        let (inline_text, local_path, files) = if text.len() <= MAX_INLINE_TEXT_BYTES {
            (Some(text.clone()), None, Vec::new())
        } else {
            let blob_dir = self.inner.data_dir.join("dropped_blobs");
            std::fs::create_dir_all(&blob_dir)?;
            let filename = format!("snippet-{}.txt", &id[..8]);
            let blob_path = blob_dir.join(&filename);
            tokio::fs::write(&blob_path, text.as_bytes()).await?;
            let preview_snip: String = text.chars().take(500).collect();
            self.inner
                .local_item_sources
                .write()
                .unwrap()
                .insert(id.clone(), vec![blob_path.clone()]);
            (
                Some(preview_snip),
                Some(blob_path.to_string_lossy().to_string()),
                vec![ManifestFileEntry {
                    rel_path: filename,
                    size: bytes_len,
                    mime_type: mime.clone(),
                    blake3: Some(hash.clone()),
                }],
            )
        };

        let title = first_line_preview(trimmed, 80);
        let item = UniversalDropItem {
            id: id.clone(),
            sender_id: self.inner.identity.device_id.clone(),
            sender_name: self.inner.settings.read().unwrap().device_name.clone(),
            sender_os: self.inner.local_os,
            kind,
            title,
            mime_type: mime,
            total_size: bytes_len,
            file_count: files.len() as u32,
            files,
            text_content: inline_text,
            thumbnail_data_uri: None,
            blake3: Some(hash),
            created_at: now,
            local_path,
            available_locally: true,
            is_local_origin: true,
        };

        self.inner.storage.insert_universal_item(&item)?;
        self.emit(AppEvent::UniversalItemAdded(item.clone()));
        self.broadcast_universal_msg(UniversalSyncMessage::ItemAdded {
            item: item.wire_clone(),
        });
        Ok(item)
    }

    /// Drop one or more files and/or folders into Universal Drop.
    /// Zero file duplication: only metadata (and a tiny thumbnail if it's an image) is synced immediately;
    /// full file bytes stream on demand directly from this device when any peer downloads or previews it.
    pub async fn drop_universal_paths(&self, paths: Vec<PathBuf>) -> Result<UniversalDropItem> {
        let (title, kind, mime_type, files, source_paths, total_size) =
            tokio::task::spawn_blocking(move || build_manifest_for_paths(&paths))
                .await
                .map_err(|e| RaktaktoError::Transfer(format!("manifest build failed: {e}")))??;

        let now = chrono::Utc::now().timestamp_millis();
        let id = Uuid::now_v7().to_string();

        // Generate instant lightweight thumbnail if single image
        let thumbnail_data_uri = if kind == DropContentKind::Image {
            if let Some(first_src) = source_paths.first().cloned() {
                tokio::task::spawn_blocking(move || generate_image_thumbnail(&first_src))
                    .await
                    .ok()
                    .flatten()
            } else {
                None
            }
        } else {
            None
        };

        let primary_local_path = if source_paths.len() == 1 {
            Some(source_paths[0].to_string_lossy().to_string())
        } else {
            source_paths
                .first()
                .and_then(|p| p.parent())
                .map(|p| p.to_string_lossy().to_string())
        };

        self.inner
            .local_item_sources
            .write()
            .unwrap()
            .insert(id.clone(), source_paths.clone());

        let item = UniversalDropItem {
            id: id.clone(),
            sender_id: self.inner.identity.device_id.clone(),
            sender_name: self.inner.settings.read().unwrap().device_name.clone(),
            sender_os: self.inner.local_os,
            kind,
            title,
            mime_type,
            total_size,
            file_count: files.len() as u32,
            files,
            text_content: None,
            thumbnail_data_uri,
            blake3: None,
            created_at: now,
            local_path: primary_local_path,
            available_locally: true,
            is_local_origin: true,
        };

        self.inner.storage.insert_universal_item(&item)?;
        self.emit(AppEvent::UniversalItemAdded(item.clone()));
        self.broadcast_universal_msg(UniversalSyncMessage::ItemAdded {
            item: item.wire_clone(),
        });

        // Compute streaming BLAKE3 digest in background for single files <= 512 MiB
        // (Giant files > 512 MiB are verified per 1 MiB chunk during transfer so drop latency stays 0ms!)
        if source_paths.len() == 1 && total_size <= 512 * 1024 * 1024 {
            let engine = self.clone();
            let item_id = id.clone();
            let src = source_paths[0].clone();
            tokio::spawn(async move {
                if let Ok(digest) = hash_file_streaming(src).await {
                    let _ = engine
                        .inner
                        .storage
                        .update_universal_item_blake3(&item_id, &digest);
                    if let Ok(Some(updated)) = engine.inner.storage.get_universal_item(&item_id) {
                        engine.emit(AppEvent::UniversalItemUpdated(updated));
                    }
                    engine.broadcast_universal_msg(UniversalSyncMessage::ItemHashUpdated {
                        item_id,
                        blake3: digest,
                    });
                }
            });
        }

        Ok(item)
    }

    /// Drop raw bytes (e.g., pasted clipboard screenshot or mobile content URI stream) into Universal Drop.
    pub async fn drop_universal_bytes(
        &self,
        filename: String,
        bytes: Vec<u8>,
    ) -> Result<UniversalDropItem> {
        let safe_name = sanitize_rel_path(&filename)?;
        let blob_dir = self.inner.data_dir.join("dropped_blobs");
        tokio::fs::create_dir_all(&blob_dir).await?;
        let unique = format!("{}-{}", &Uuid::new_v4().to_string()[..8], safe_name.replace('/', "_"));
        let path = blob_dir.join(unique);
        tokio::fs::write(&path, &bytes).await?;
        self.drop_universal_paths(vec![path]).await
    }

    /// Delete an item from the Universal Drop feed and propagate a tombstone across all connected peers.
    pub async fn delete_universal_item(&self, item_id: &str) -> Result<()> {
        let tombstone = UniversalTombstone {
            item_id: item_id.to_string(),
            deleted_by: self.inner.identity.device_id.clone(),
            deleted_at: chrono::Utc::now().timestamp_millis(),
        };
        self.inner.storage.delete_universal_item(&tombstone)?;
        self.inner.local_item_sources.write().unwrap().remove(item_id);
        self.emit(AppEvent::UniversalItemRemoved {
            item_id: item_id.to_string(),
        });
        self.broadcast_universal_msg(UniversalSyncMessage::ItemDeleted { tombstone });
        Ok(())
    }

    /// Download (stream on demand) a Universal Drop item from its originating device with chunked BLAKE3 verification & resume.
    pub async fn download_universal_item(
        &self,
        item_id: &str,
        custom_dest_dir: Option<PathBuf>,
    ) -> Result<TransferProgress> {
        let item = self
            .inner
            .storage
            .get_universal_item(item_id)?
            .ok_or_else(|| RaktaktoError::ItemNotFound(item_id.to_string()))?;

        if item.files.is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "text-only universal item has no downloadable files".to_string(),
            ));
        }

        let conn = match self.get_any_connection(&item.sender_id) {
            Some(c) => c,
            None => {
                // Try an immediate on-demand reconnect if we know this peer's LAN address
                let target = {
                    let peers = self.inner.peers.read().unwrap();
                    peers.get(&item.sender_id).and_then(|p| {
                        let ip = p.info.addresses.iter().find(|a| {
                            a.parse::<IpAddr>()
                                .map(|ip| !ip.is_loopback() && !ip.is_unspecified())
                                .unwrap_or(false)
                        })?;
                        format!("{ip}:{}", p.info.port).parse::<SocketAddr>().ok()
                    })
                };
                if let Some(sa) = target {
                    let _ = self.connect_lan_peer(&item.sender_id, sa).await;
                }
                self.get_any_connection(&item.sender_id)
                    .ok_or_else(|| RaktaktoError::PeerNotConnected(item.sender_name.clone()))?
            }
        };

        let download_dir = custom_dest_dir
            .unwrap_or_else(|| self.inner.settings.read().unwrap().download_dir.clone());
        let transfer_id = Uuid::now_v7().to_string();
        let now = chrono::Utc::now().timestamp_millis();
        let cancel = CancellationToken::new();

        let initial_progress = TransferProgress {
            transfer_id: transfer_id.clone(),
            channel: DropChannel::Universal,
            direction: TransferDirection::Receive,
            item_id: Some(item.id.clone()),
            peer_id: item.sender_id.clone(),
            peer_name: item.sender_name.clone(),
            title: item.title.clone(),
            kind: item.kind,
            status: TransferStatus::Transferring,
            bytes_transferred: 0,
            total_bytes: item.total_size,
            files_completed: 0,
            total_files: item.files.len() as u32,
            speed_bytes_per_sec: 0,
            eta_seconds: None,
            blake3_verified: false,
            blake3_hash: item.blake3.clone(),
            local_path: None,
            error: None,
            created_at: now,
            updated_at: now,
        };

        self.register_active_transfer(initial_progress.clone(), cancel.clone());

        let mut cumulative_prior_bytes: u64 = 0;
        let mut first_saved_path: Option<PathBuf> = None;
        let mut last_blake3: Option<String> = None;
        let mut total_avg_speed: u64 = 0;
        let overall_start = Instant::now();

        for (file_idx, f_entry) in item.files.iter().enumerate() {
            if cancel.is_cancelled() {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Cancelled,
                    "download cancelled".to_string(),
                );
            }

            let resume_key = format!("univ:{}:{file_idx}", item.id);
            let (resume_offset, part_path) =
                prepare_resume_offset(&self.inner.storage, &resume_key, f_entry.size);

            let (mut send, mut recv) = match conn.open_bi().await {
                Ok(pair) => pair,
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        format!("QUIC stream error: {e}"),
                    );
                }
            };

            if let Err(e) = async {
                send.write_u8(StreamChannel::UniversalPull as u8).await?;
                write_json_frame(
                    &mut send,
                    &UniversalPullRequest {
                        item_id: item.id.clone(),
                        file_index: file_idx,
                        offset: resume_offset,
                    },
                )
                .await?;
                let _ = send.finish();
                Ok::<(), RaktaktoError>(())
            }
            .await
            {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    e.to_string(),
                );
            }

            let resp: UniversalPullResponse = match read_json_frame(&mut recv).await {
                Ok(r) => r,
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        e.to_string(),
                    );
                }
            };

            if !resp.ok {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    resp.error
                        .unwrap_or_else(|| "remote peer could not serve file".to_string()),
                );
            }

            let expected_hash = resp.file_blake3.as_deref().or(f_entry.blake3.as_deref()).or(
                if item.files.len() == 1 {
                    item.blake3.as_deref()
                } else {
                    None
                },
            );

            let tid_for_cb = transfer_id.clone();
            let engine_for_cb = self.clone();
            let prior_bytes = cumulative_prior_bytes;
            let total_item_bytes = item.total_size;
            let completed_so_far = file_idx as u32;

            let outcome = receive_file_from_reader(
                &mut recv,
                &self.inner.storage,
                &resume_key,
                &download_dir,
                &resp.rel_path,
                resp.total_size,
                resp.start_offset,
                part_path,
                expected_hash,
                &cancel,
                move |file_pos, speed| {
                    let total_done = (prior_bytes + file_pos).min(total_item_bytes);
                    let eta = if speed > 0 && total_item_bytes > total_done {
                        Some((total_item_bytes - total_done) / speed)
                    } else {
                        Some(0)
                    };
                    engine_for_cb.update_transfer_progress(
                        &tid_for_cb,
                        total_done,
                        completed_so_far,
                        speed,
                        eta,
                    );
                },
            )
            .await;

            match outcome {
                Ok(out) => {
                    cumulative_prior_bytes += resp.total_size;
                    if first_saved_path.is_none() {
                        first_saved_path = Some(out.final_path.clone());
                    }
                    last_blake3 = out.blake3_hash;
                    total_avg_speed = out.avg_speed_bps;
                }
                Err(RaktaktoError::Cancelled(msg)) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Cancelled,
                        msg,
                    );
                }
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        e.to_string(),
                    );
                }
            }
        }

        let elapsed = overall_start.elapsed().as_secs_f64().max(0.001);
        let avg_speed = ((item.total_size as f64) / elapsed) as u64;
        let final_speed = if avg_speed > 0 { avg_speed } else { total_avg_speed };

        let saved_display_path = if item.kind == DropContentKind::Folder {
            Some(download_dir.join(&item.title).to_string_lossy().to_string())
        } else {
            first_saved_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
        };

        if let Some(ref saved) = saved_display_path {
            let _ = self.inner.storage.mark_universal_item_downloaded(
                &item.id,
                saved,
                last_blake3.as_deref(),
            );
            if let Ok(Some(updated_item)) = self.inner.storage.get_universal_item(&item.id) {
                self.emit(AppEvent::UniversalItemUpdated(updated_item));
            }
        }

        let completed = self.finish_transfer_success(
            &transfer_id,
            item.total_size,
            item.files.len() as u32,
            final_speed,
            last_blake3,
            saved_display_path,
            None,
        )?;
        Ok(completed)
    }

    // =========================================================================
    // Private Drop APIs (Strictly Isolated Channel — NEVER in Universal Feed)
    // =========================================================================

    /// Send files and/or folders exclusively to one or more selected trusted devices.
    pub async fn send_private_paths(
        &self,
        peer_ids: Vec<String>,
        paths: Vec<PathBuf>,
    ) -> Result<Vec<TransferProgress>> {
        if peer_ids.is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "select at least one destination device".to_string(),
            ));
        }
        let paths_clone = paths.clone();
        let (title, kind, mime_type, files, source_paths, total_size) =
            tokio::task::spawn_blocking(move || build_manifest_for_paths(&paths_clone))
                .await
                .map_err(|e| RaktaktoError::Transfer(format!("manifest build failed: {e}")))??;

        let mut results = Vec::new();
        for peer_id in peer_ids {
            let tid = Uuid::now_v7().to_string();
            self.inner.retry_private_specs.lock().unwrap().insert(
                tid.clone(),
                RetryPrivateSpec {
                    peer_id: peer_id.clone(),
                    paths: Some(paths.clone()),
                    text: None,
                    inline_file: None,
                },
            );

            let res = self
                .execute_private_send(
                    tid,
                    peer_id,
                    title.clone(),
                    kind,
                    mime_type.clone(),
                    files.clone(),
                    source_paths.clone(),
                    total_size,
                    None,
                )
                .await?;
            results.push(res);
        }
        Ok(results)
    }

    /// Send text / clipboard content exclusively to one or more selected trusted devices.
    pub async fn send_private_text(
        &self,
        peer_ids: Vec<String>,
        text: String,
    ) -> Result<Vec<TransferProgress>> {
        if peer_ids.is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "select at least one destination device".to_string(),
            ));
        }
        if text.trim().is_empty() {
            return Err(RaktaktoError::InvalidInput(
                "private text cannot be empty".to_string(),
            ));
        }

        let (kind, mime_type) = classify_text(text.trim());
        let title = first_line_preview(text.trim(), 72);
        let total_size = text.len() as u64;

        let mut results = Vec::new();
        for peer_id in peer_ids {
            let tid = Uuid::now_v7().to_string();
            self.inner.retry_private_specs.lock().unwrap().insert(
                tid.clone(),
                RetryPrivateSpec {
                    peer_id: peer_id.clone(),
                    paths: None,
                    text: Some(text.clone()),
                    inline_file: None,
                },
            );
            let res = self
                .execute_private_send(
                    tid,
                    peer_id,
                    title.clone(),
                    kind,
                    mime_type.clone(),
                    Vec::new(),
                    Vec::new(),
                    total_size,
                    Some(text.clone()),
                )
                .await?;
            results.push(res);
        }
        Ok(results)
    }

    /// Send raw bytes (e.g. pasted clipboard screenshot) exclusively to selected devices.
    pub async fn send_private_bytes(
        &self,
        peer_ids: Vec<String>,
        filename: String,
        bytes: Vec<u8>,
    ) -> Result<Vec<TransferProgress>> {
        let safe_name = sanitize_rel_path(&filename)?;
        let blob_dir = self.inner.data_dir.join("private_staging");
        tokio::fs::create_dir_all(&blob_dir).await?;
        let unique = format!(
            "{}-{}",
            &Uuid::new_v4().to_string()[..8],
            safe_name.replace('/', "_")
        );
        let path = blob_dir.join(unique);
        tokio::fs::write(&path, &bytes).await?;
        self.send_private_paths(peer_ids, vec![path]).await
    }

    /// Retry a previously failed or cancelled Private Drop transfer.
    pub async fn retry_private_transfer(&self, transfer_id: &str) -> Result<TransferProgress> {
        let spec = self
            .inner
            .retry_private_specs
            .lock()
            .unwrap()
            .get(transfer_id)
            .cloned()
            .ok_or_else(|| {
                RaktaktoError::ItemNotFound(format!(
                    "no retry metadata available for transfer {transfer_id}"
                ))
            })?;

        if let Some(paths) = spec.paths {
            let mut v = self.send_private_paths(vec![spec.peer_id], paths).await?;
            return Ok(v.remove(0));
        }
        if let Some(text) = spec.text {
            let mut v = self.send_private_text(vec![spec.peer_id], text).await?;
            return Ok(v.remove(0));
        }
        if let Some((name, bytes)) = spec.inline_file {
            let mut v = self
                .send_private_bytes(vec![spec.peer_id], name, bytes)
                .await?;
            return Ok(v.remove(0));
        }
        Err(RaktaktoError::InvalidInput("empty retry spec".to_string()))
    }

    /// Accept or decline an incoming Private Drop offer.
    pub fn respond_private_offer(&self, transfer_id: &str, accept: bool) -> Result<()> {
        let entry = self
            .inner
            .pending_private_offers
            .lock()
            .unwrap()
            .remove(transfer_id)
            .ok_or_else(|| RaktaktoError::ItemNotFound(transfer_id.to_string()))?;
        let _ = entry.tx.send(accept);
        Ok(())
    }

    /// Cancel an active transfer (Universal download or Private send/receive) and notify remote peer.
    pub async fn cancel_transfer(&self, transfer_id: &str) -> Result<()> {
        let (peer_id, channel) = {
            let map = self.inner.active_transfers.read().unwrap();
            let handle = map
                .get(transfer_id)
                .ok_or_else(|| RaktaktoError::ItemNotFound(transfer_id.to_string()))?;
            handle.cancel.cancel();
            (handle.progress.peer_id.clone(), handle.progress.channel)
        };

        if let Some(incoming) = self
            .inner
            .accepted_incoming_private
            .lock()
            .unwrap()
            .get(transfer_id)
        {
            incoming.cancel.cancel();
        }

        if channel == DropChannel::Private {
            if let Some(conn) = self.get_trusted_connection(&peer_id) {
                let tid = transfer_id.to_string();
                tokio::spawn(async move {
                    if let Ok((mut send, _recv)) = conn.open_bi().await {
                        let _ = send.write_u8(StreamChannel::PrivateControl as u8).await;
                        let _ = write_json_frame(
                            &mut send,
                            &PrivateControlMessage::Cancel {
                                transfer_id: tid,
                                reason: "cancelled by peer".to_string(),
                            },
                        )
                        .await;
                        let _ = send.finish();
                    }
                });
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_private_send(
        &self,
        transfer_id: String,
        peer_id: String,
        title: String,
        kind: DropContentKind,
        mime_type: String,
        files: Vec<ManifestFileEntry>,
        source_paths: Vec<PathBuf>,
        total_size: u64,
        text_content: Option<String>,
    ) -> Result<TransferProgress> {
        let (conn, peer_name) = {
            let peers = self.inner.peers.read().unwrap();
            let rec = peers
                .get(&peer_id)
                .ok_or_else(|| RaktaktoError::PeerNotConnected(peer_id.clone()))?;
            if !rec.info.trusted {
                return Err(RaktaktoError::UntrustedPeer(rec.info.name.clone()));
            }
            let conn = rec
                .conn
                .clone()
                .filter(|c| c.close_reason().is_none())
                .ok_or_else(|| RaktaktoError::PeerNotConnected(rec.info.name.clone()))?;
            (conn, rec.info.name.clone())
        };

        let now = chrono::Utc::now().timestamp_millis();
        let cancel = CancellationToken::new();

        let progress = TransferProgress {
            transfer_id: transfer_id.clone(),
            channel: DropChannel::Private,
            direction: TransferDirection::Send,
            item_id: None,
            peer_id: peer_id.clone(),
            peer_name: peer_name.clone(),
            title: title.clone(),
            kind,
            status: TransferStatus::PendingApproval,
            bytes_transferred: 0,
            total_bytes: total_size,
            files_completed: 0,
            total_files: files.len() as u32,
            speed_bytes_per_sec: 0,
            eta_seconds: None,
            blake3_verified: false,
            blake3_hash: None,
            local_path: source_paths
                .first()
                .map(|p| p.to_string_lossy().to_string()),
            error: None,
            created_at: now,
            updated_at: now,
        };
        self.register_active_transfer(progress.clone(), cancel.clone());

        // 1. Send isolated PrivateControl::Offer and await OfferResponse
        let (mut ctrl_send, mut ctrl_recv) = conn
            .open_bi()
            .await
            .map_err(|e| RaktaktoError::Transport(format!("open private control stream: {e}")))?;

        let offer_msg = PrivateControlMessage::Offer {
            transfer_id: transfer_id.clone(),
            sender_id: self.inner.identity.device_id.clone(),
            sender_name: self.inner.settings.read().unwrap().device_name.clone(),
            sender_os: self.inner.local_os,
            kind,
            title: title.clone(),
            mime_type,
            total_size,
            file_count: files.len() as u32,
            files: files.clone(),
            text_content: text_content.clone(),
            created_at: now,
        };

        ctrl_send
            .write_u8(StreamChannel::PrivateControl as u8)
            .await?;
        write_json_frame(&mut ctrl_send, &offer_msg).await?;
        let _ = ctrl_send.finish();

        let resp_fut = read_json_frame::<_, PrivateControlMessage>(&mut ctrl_recv);
        let resp = tokio::select! {
            _ = cancel.cancelled() => {
                return self.finish_transfer_error(&transfer_id, TransferStatus::Cancelled, "cancelled before acceptance".to_string());
            }
            r = tokio::time::timeout(Duration::from_secs(120), resp_fut) => {
                match r {
                    Ok(Ok(msg)) => msg,
                    Ok(Err(e)) => return self.finish_transfer_error(&transfer_id, TransferStatus::Failed, e.to_string()),
                    Err(_) => return self.finish_transfer_error(&transfer_id, TransferStatus::Failed, "recipient did not respond in time".to_string()),
                }
            }
        };

        let resume_offsets = match resp {
            PrivateControlMessage::OfferResponse {
                accepted: true,
                resume_offsets,
                ..
            } => resume_offsets,
            PrivateControlMessage::OfferResponse {
                accepted: false,
                reason,
                ..
            } => {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Declined,
                    reason.unwrap_or_else(|| "recipient declined transfer".to_string()),
                );
            }
            other => {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    format!("unexpected private offer response: {other:?}"),
                );
            }
        };

        // If pure text Private Drop, it was delivered cleanly inside the encrypted Offer!
        if text_content.is_some() && source_paths.is_empty() {
            let hash = text_content
                .as_ref()
                .map(|t| blake3::hash(t.as_bytes()).to_hex().to_string());
            return self.finish_transfer_success(
                &transfer_id,
                total_size,
                0,
                total_size,
                hash,
                None,
                text_content,
            );
        }

        // Transition sender status to Transferring
        self.set_transfer_status(&transfer_id, TransferStatus::Transferring);

        let overall_start = Instant::now();
        let mut cumulative_prior: u64 = 0;
        let mut last_blake3: Option<String> = None;

        for (idx, (entry, src_path)) in files.iter().zip(source_paths.iter()).enumerate() {
            if cancel.is_cancelled() {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Cancelled,
                    "transfer cancelled".to_string(),
                );
            }

            let start_offset = resume_offsets.get(idx).copied().unwrap_or(0).min(entry.size);
            let (mut data_send, mut data_recv) = match conn.open_bi().await {
                Ok(p) => p,
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        format!("open private data stream: {e}"),
                    );
                }
            };

            if let Err(e) = async {
                data_send.write_u8(StreamChannel::PrivateData as u8).await?;
                write_json_frame(
                    &mut data_send,
                    &PrivateDataHeader {
                        transfer_id: transfer_id.clone(),
                        file_index: idx,
                        rel_path: entry.rel_path.clone(),
                        total_size: entry.size,
                        start_offset,
                    },
                )
                .await?;
                Ok::<(), RaktaktoError>(())
            }
            .await
            {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    e.to_string(),
                );
            }

            let tid_cb = transfer_id.clone();
            let engine_cb = self.clone();
            let prior = cumulative_prior;
            let completed_files = idx as u32;

            let send_outcome = stream_file_to_writer(
                src_path,
                start_offset,
                &mut data_send,
                &cancel,
                move |file_pos, speed| {
                    let done = (prior + file_pos).min(total_size);
                    let eta = if speed > 0 && total_size > done {
                        Some((total_size - done) / speed)
                    } else {
                        Some(0)
                    };
                    engine_cb.update_transfer_progress(
                        &tid_cb,
                        done,
                        completed_files,
                        speed,
                        eta,
                    );
                },
            )
            .await;

            let send_out = match send_outcome {
                Ok(o) => o,
                Err(RaktaktoError::Cancelled(msg)) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Cancelled,
                        msg,
                    );
                }
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        e.to_string(),
                    );
                }
            };

            // Send footer with computed file BLAKE3 (when started from 0) and wait for receiver verification ACK
            if let Err(e) = write_json_frame(
                &mut data_send,
                &PrivateDataFooter {
                    transfer_id: transfer_id.clone(),
                    file_index: idx,
                    bytes_sent: send_out.bytes_sent,
                    file_blake3: send_out.blake3_hash.clone(),
                },
            )
            .await
            {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    e.to_string(),
                );
            }
            let _ = data_send.finish();

            let ack: PrivateDataAck = match read_json_frame(&mut data_recv).await {
                Ok(a) => a,
                Err(e) => {
                    return self.finish_transfer_error(
                        &transfer_id,
                        TransferStatus::Failed,
                        format!("receiver ack error: {e}"),
                    );
                }
            };

            if !ack.ok {
                return self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    ack.error
                        .unwrap_or_else(|| "receiver verification failed".to_string()),
                );
            }

            cumulative_prior += entry.size;
            last_blake3 = send_out.blake3_hash;
        }

        let elapsed = overall_start.elapsed().as_secs_f64().max(0.001);
        let avg_speed = ((total_size as f64) / elapsed) as u64;
        self.finish_transfer_success(
            &transfer_id,
            total_size,
            files.len() as u32,
            avg_speed,
            last_blake3,
            source_paths
                .first()
                .map(|p| p.to_string_lossy().to_string()),
            None,
        )
    }

    // =========================================================================
    // Internal Networking, Connection Dispatch, & Synchronization Loops
    // =========================================================================

    fn spawn_accept_loop(&self) {
        let engine = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = engine.inner.shutdown.cancelled() => break,
                    incoming = engine.inner.endpoint.accept() => {
                        let Some(inc) = incoming else { break };
                        let eng = engine.clone();
                        tokio::spawn(async move {
                            match inc.await {
                                Ok(conn) => eng.handle_incoming_connection(conn).await,
                                Err(e) => debug!("incoming QUIC handshake failed: {e}"),
                            }
                        });
                    }
                }
            }
        });
    }

    async fn handle_incoming_connection(&self, conn: quinn::Connection) {
        let peer_fp = match extract_peer_fingerprint(&conn) {
            Ok(fp) => fp,
            Err(e) => {
                warn!("closing connection without valid peer cert: {e}");
                conn.close(1u32.into(), b"missing cert");
                return;
            }
        };

        let remote_ip = conn.remote_address().ip().to_string();
        let trusted_rec = self
            .inner
            .storage
            .is_fingerprint_trusted(&peer_fp)
            .ok()
            .flatten();

        // First stream MUST be Control (Hello or PairRequest)
        let (mut send, mut recv) = match tokio::time::timeout(
            Duration::from_secs(10),
            conn.accept_bi(),
        )
        .await
        {
            Ok(Ok(pair)) => pair,
            _ => {
                conn.close(1u32.into(), b"missing control stream");
                return;
            }
        };

        let ch_byte = match tokio::io::AsyncReadExt::read_u8(&mut recv).await {
            Ok(b) => b,
            Err(_) => return,
        };
        if ch_byte != StreamChannel::Control as u8 {
            conn.close(1u32.into(), b"expected control channel first");
            return;
        }

        let first_msg: ControlMessage = match read_json_frame(&mut recv).await {
            Ok(m) => m,
            Err(e) => {
                debug!("bad initial control frame: {e}");
                return;
            }
        };

        match first_msg {
            ControlMessage::Hello {
                device_id,
                device_name,
                os,
                listen_port,
                ..
            } => {
                let is_trusted = trusted_rec.is_some();
                let local_name = self.inner.settings.read().unwrap().device_name.clone();
                let ack = ControlMessage::HelloAck {
                    protocol_version: PROTOCOL_VERSION,
                    device_id: self.inner.identity.device_id.clone(),
                    device_name: local_name,
                    os: self.inner.local_os,
                    listen_port: self.inner.listen_port,
                    trusted: is_trusted,
                };
                let _ = write_json_frame(&mut send, &ack).await;
                let _ = send.finish();

                if is_trusted {
                    let _ = self.inner.storage.upsert_trusted_device(
                        &device_id,
                        &device_name,
                        os,
                        &peer_fp,
                        Some(&remote_ip),
                        listen_port,
                    );
                }
                self.register_live_connection(
                    device_id.clone(),
                    device_name,
                    os,
                    peer_fp,
                    remote_ip,
                    listen_port,
                    is_trusted,
                    conn.clone(),
                );
                self.spawn_connection_dispatcher(conn, device_id.clone(), is_trusted);
                self.trigger_universal_sync(&device_id);
            }
            ControlMessage::PairRequest {
                device_id,
                device_name,
                os,
                listen_port,
                pin_or_token,
            } => {
                let accepted = if trusted_rec.is_some() {
                    true
                } else if let Some(ref secret) = pin_or_token {
                    // Explicit PIN / QR token provided: verify directly, never spam prompt on wrong PIN
                    self.inner.pairing.verify_secret(secret)
                } else {
                    // Interactive pairing request: prompt local user with symmetric 6-digit verification code!
                    let request_id = Uuid::new_v4().to_string();
                    let verification_code =
                        derive_verification_code(&self.inner.identity.fingerprint, &peer_fp);
                    let prompt = PairingRequestPrompt {
                        request_id: request_id.clone(),
                        device_id: device_id.clone(),
                        device_name: device_name.clone(),
                        os,
                        fingerprint: peer_fp.clone(),
                        short_fingerprint: format_short_fingerprint(&peer_fp),
                        verification_code,
                        remote_addr: conn.remote_address().to_string(),
                    };
                    let (tx, rx) = oneshot::channel();
                    self.inner.pending_pair_requests.lock().unwrap().insert(
                        request_id.clone(),
                        PendingPairEntry {
                            prompt: prompt.clone(),
                            tx,
                        },
                    );
                    self.emit(AppEvent::PairingRequested(prompt));

                    match tokio::time::timeout(Duration::from_secs(55), rx).await {
                        Ok(Ok(choice)) => choice,
                        _ => {
                            self.inner
                                .pending_pair_requests
                                .lock()
                                .unwrap()
                                .remove(&request_id);
                            false
                        }
                    }
                };

                let resp = ControlMessage::PairResponse {
                    accepted,
                    device_id: self.inner.identity.device_id.clone(),
                    device_name: self.inner.settings.read().unwrap().device_name.clone(),
                    os: self.inner.local_os,
                    listen_port: self.inner.listen_port,
                    reason: if accepted {
                        None
                    } else {
                        Some("pairing declined or invalid PIN".to_string())
                    },
                };
                let _ = write_json_frame(&mut send, &resp).await;
                let _ = send.finish();

                if accepted {
                    let _ = self.inner.storage.upsert_trusted_device(
                        &device_id,
                        &device_name,
                        os,
                        &peer_fp,
                        Some(&remote_ip),
                        listen_port,
                    );
                    self.register_live_connection(
                        device_id.clone(),
                        device_name.clone(),
                        os,
                        peer_fp,
                        remote_ip,
                        listen_port,
                        true,
                        conn.clone(),
                    );
                    self.spawn_connection_dispatcher(conn, device_id.clone(), true);
                    self.trigger_universal_sync(&device_id);
                    self.emit(AppEvent::PairingCompleted {
                        device_id,
                        device_name,
                        accepted: true,
                        reason: None,
                    });
                } else {
                    conn.close(2u32.into(), b"pairing declined");
                }
            }
            _ => {
                conn.close(1u32.into(), b"invalid handshake");
            }
        }
    }

    fn spawn_connection_dispatcher(
        &self,
        conn: quinn::Connection,
        peer_id: String,
        is_trusted: bool,
    ) {
        let engine = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = engine.inner.shutdown.cancelled() => break,
                    stream_res = conn.accept_bi() => {
                        match stream_res {
                            Ok((send, recv)) => {
                                let eng = engine.clone();
                                let pid = peer_id.clone();
                                let c = conn.clone();
                                tokio::spawn(async move {
                                    eng.dispatch_bidi_stream(c, pid, is_trusted, send, recv).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }

            // Mark offline if this connection is still the active connection for `peer_id`.
            let maybe_updated = {
                let mut peers = engine.inner.peers.write().unwrap();
                if let Some(rec) = peers.get_mut(&peer_id) {
                    let same_conn = rec
                        .conn
                        .as_ref()
                        .map(|c| c.stable_id() == conn.stable_id())
                        .unwrap_or(false);
                    if same_conn {
                        rec.conn = None;
                        rec.info.status = ConnectionStatus::Offline;
                        rec.info.rtt_ms = None;
                        Some(rec.info.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(info) = maybe_updated {
                engine.emit(AppEvent::DeviceUpdated(info));
            }
        });
    }

    async fn dispatch_bidi_stream(
        &self,
        conn: quinn::Connection,
        peer_id: String,
        is_trusted: bool,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
    ) {
        let tag = match tokio::io::AsyncReadExt::read_u8(&mut recv).await {
            Ok(b) => b,
            Err(_) => return,
        };
        let channel = match StreamChannel::from_byte(tag) {
            Ok(ch) => ch,
            Err(e) => {
                debug!("bad stream channel from {peer_id}: {e}");
                return;
            }
        };

        // Re-check dynamic trust in case device was paired or revoked while connected!
        let still_trusted = self
            .inner
            .peers
            .read()
            .unwrap()
            .get(&peer_id)
            .map(|p| p.info.trusted)
            .unwrap_or(is_trusted);

        // Universal Drop (0x02, 0x03) works automatically across all connected LAN peers.
        // Private Drop (0x04, 0x05) strictly requires explicit device pairing/trust.
        if matches!(
            channel,
            StreamChannel::PrivateControl | StreamChannel::PrivateData
        ) && !still_trusted
        {
            warn!("blocked Private Drop {:?} stream from unpaired peer {peer_id}", channel);
            let _ = send.finish();
            return;
        }

        match channel {
            StreamChannel::Control => {
                if let Ok(msg) = read_json_frame::<_, ControlMessage>(&mut recv).await {
                    match msg {
                        ControlMessage::Ping { nonce } => {
                            let _ = write_json_frame(&mut send, &ControlMessage::Pong { nonce }).await;
                            let _ = send.finish();
                        }
                        ControlMessage::DeviceRenamed {
                            device_id,
                            new_name,
                        } => {
                            let updated = {
                                let mut peers = self.inner.peers.write().unwrap();
                                if let Some(rec) = peers.get_mut(&device_id) {
                                    rec.info.name = new_name.clone();
                                    let _ = self.inner.storage.upsert_trusted_device(
                                        &rec.info.device_id,
                                        &new_name,
                                        rec.info.os,
                                        &rec.info.fingerprint,
                                        rec.info.addresses.first().map(|s| s.as_str()),
                                        rec.info.port,
                                    );
                                    Some(rec.info.clone())
                                } else {
                                    None
                                }
                            };
                            if let Some(info) = updated {
                                self.emit(AppEvent::DeviceUpdated(info));
                            }
                        }
                        ControlMessage::Unpair { device_id } => {
                            let _ = self.inner.storage.remove_trusted_device(&device_id);
                            self.inner.peers.write().unwrap().remove(&device_id);
                            conn.close(3u32.into(), b"unpaired by peer");
                            self.emit(AppEvent::DeviceRemoved { device_id });
                        }
                        _ => {}
                    }
                }
            }
            StreamChannel::UniversalSync => {
                self.handle_universal_sync_stream(&peer_id, send, recv).await;
            }
            StreamChannel::UniversalPull => {
                self.handle_universal_pull_stream(&peer_id, send, recv).await;
            }
            StreamChannel::PrivateControl => {
                self.handle_private_control_stream(&peer_id, send, recv).await;
            }
            StreamChannel::PrivateData => {
                self.handle_private_data_stream(&peer_id, send, recv).await;
            }
        }
    }

    // ---- Universal Sync Handlers ----

    async fn handle_universal_sync_stream(
        &self,
        _peer_id: &str,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
    ) {
        let msg: UniversalSyncMessage = match read_json_frame(&mut recv).await {
            Ok(m) => m,
            Err(_) => return,
        };

        match msg {
            UniversalSyncMessage::SyncRequest {
                known_item_ids,
                known_tombstone_ids,
            } => {
                let known_items: HashSet<String> = known_item_ids.into_iter().collect();
                let known_tombs: HashSet<String> = known_tombstone_ids.into_iter().collect();

                let all_items = self.inner.storage.list_universal_items(500).unwrap_or_default();
                let missing_items: Vec<UniversalDropItem> = all_items
                    .into_iter()
                    .filter(|i| !known_items.contains(&i.id))
                    .map(|i| i.wire_clone())
                    .collect();

                let all_tombs = self.inner.storage.list_universal_tombstones().unwrap_or_default();
                let missing_tombs: Vec<UniversalTombstone> = all_tombs
                    .into_iter()
                    .filter(|t| !known_tombs.contains(&t.item_id))
                    .collect();

                let _ = write_json_frame(
                    &mut send,
                    &UniversalSyncMessage::SyncSnapshot {
                        items: missing_items,
                        tombstones: missing_tombs,
                    },
                )
                .await;
                let _ = send.finish();
            }
            UniversalSyncMessage::SyncSnapshot { items, tombstones } => {
                self.apply_universal_snapshot(items, tombstones);
            }
            UniversalSyncMessage::ItemAdded { mut item } => {
                item.local_path = None;
                item.is_local_origin = false;
                // Text-only items are immediately available locally!
                item.available_locally = item.files.is_empty() && item.text_content.is_some();
                if let Ok(true) = self.inner.storage.insert_universal_item(&item) {
                    self.emit(AppEvent::UniversalItemAdded(item));
                }
            }
            UniversalSyncMessage::ItemHashUpdated { item_id, blake3 } => {
                if self
                    .inner
                    .storage
                    .update_universal_item_blake3(&item_id, &blake3)
                    .is_ok()
                {
                    if let Ok(Some(updated)) = self.inner.storage.get_universal_item(&item_id) {
                        self.emit(AppEvent::UniversalItemUpdated(updated));
                    }
                }
            }
            UniversalSyncMessage::ItemDeleted { tombstone } => {
                if let Ok(true) = self.inner.storage.delete_universal_item(&tombstone) {
                    self.emit(AppEvent::UniversalItemRemoved {
                        item_id: tombstone.item_id,
                    });
                }
            }
        }
    }

    fn apply_universal_snapshot(
        &self,
        items: Vec<UniversalDropItem>,
        tombstones: Vec<UniversalTombstone>,
    ) {
        let mut changed = 0usize;
        for tomb in tombstones {
            if let Ok(true) = self.inner.storage.delete_universal_item(&tomb) {
                self.emit(AppEvent::UniversalItemRemoved {
                    item_id: tomb.item_id,
                });
                changed += 1;
            }
        }
        for mut item in items {
            item.local_path = None;
            item.is_local_origin = false;
            item.available_locally = item.files.is_empty() && item.text_content.is_some();
            if let Ok(true) = self.inner.storage.insert_universal_item(&item) {
                self.emit(AppEvent::UniversalItemAdded(item));
                changed += 1;
            }
        }
        if changed > 0 {
            if let Ok(all) = self.inner.storage.list_universal_items(500) {
                self.emit(AppEvent::UniversalFeedSynced { count: all.len() });
            }
        }
    }

    fn trigger_universal_sync(&self, peer_id: &str) {
        let Some(conn) = self.get_any_connection(peer_id) else {
            return;
        };
        let engine = self.clone();
        tokio::spawn(async move {
            let known_item_ids = engine
                .inner
                .storage
                .list_universal_item_ids()
                .unwrap_or_default();
            let known_tombstone_ids: Vec<String> = engine
                .inner
                .storage
                .list_universal_tombstones()
                .unwrap_or_default()
                .into_iter()
                .map(|t| t.item_id)
                .collect();

            if let Ok((mut send, mut recv)) = conn.open_bi().await {
                if send.write_u8(StreamChannel::UniversalSync as u8).await.is_ok()
                    && write_json_frame(
                        &mut send,
                        &UniversalSyncMessage::SyncRequest {
                            known_item_ids,
                            known_tombstone_ids,
                        },
                    )
                    .await
                    .is_ok()
                {
                    let _ = send.finish();
                    if let Ok(UniversalSyncMessage::SyncSnapshot { items, tombstones }) =
                        read_json_frame::<_, UniversalSyncMessage>(&mut recv).await
                    {
                        engine.apply_universal_snapshot(items, tombstones);
                    }
                }
            }
        });
    }

    fn broadcast_universal_msg(&self, msg: UniversalSyncMessage) {
        let conns = self.connected_all_connections();
        let connected_ids: HashSet<String> = conns.iter().map(|(id, _)| id.clone()).collect();
        for (_pid, conn) in conns {
            let payload = msg.clone();
            tokio::spawn(async move {
                if let Ok((mut send, _recv)) = conn.open_bi().await {
                    if send.write_u8(StreamChannel::UniversalSync as u8).await.is_ok() {
                        let _ = write_json_frame(&mut send, &payload).await;
                    }
                    let _ = send.finish();
                }
            });
        }

        // Proactively connect to any discovered/trusted LAN peers that are currently offline
        let offline_peers: Vec<(String, SocketAddr)> = {
            let peers = self.inner.peers.read().unwrap();
            peers
                .values()
                .filter(|p| !connected_ids.contains(&p.info.device_id))
                .filter_map(|p| {
                    let ip = p.info.addresses.iter().find(|a| {
                        a.parse::<IpAddr>()
                            .map(|ip| !ip.is_loopback() && !ip.is_unspecified())
                            .unwrap_or(false)
                    })?;
                    let sa: SocketAddr = format!("{ip}:{}", p.info.port).parse().ok()?;
                    Some((p.info.device_id.clone(), sa))
                })
                .collect()
        };
        for (pid, sa) in offline_peers {
            let eng = self.clone();
            tokio::spawn(async move {
                let _ = eng.connect_lan_peer(&pid, sa).await;
            });
        }
    }

    // ---- Universal On-Demand File Pull Server ----

    async fn handle_universal_pull_stream(
        &self,
        peer_id: &str,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
    ) {
        let req: UniversalPullRequest = match read_json_frame(&mut recv).await {
            Ok(r) => r,
            Err(_) => return,
        };

        let item = match self.inner.storage.get_universal_item(&req.item_id) {
            Ok(Some(i)) => i,
            _ => {
                let _ = write_json_frame(
                    &mut send,
                    &UniversalPullResponse {
                        ok: false,
                        error: Some("universal item not found".to_string()),
                        rel_path: String::new(),
                        total_size: 0,
                        start_offset: 0,
                        file_blake3: None,
                    },
                )
                .await;
                let _ = send.finish();
                return;
            }
        };

        let entry = match item.files.get(req.file_index) {
            Some(f) => f.clone(),
            None => {
                let _ = write_json_frame(
                    &mut send,
                    &UniversalPullResponse {
                        ok: false,
                        error: Some("invalid file_index".to_string()),
                        rel_path: String::new(),
                        total_size: 0,
                        start_offset: 0,
                        file_blake3: None,
                    },
                )
                .await;
                let _ = send.finish();
                return;
            }
        };

        let src_path = self
            .inner
            .local_item_sources
            .read()
            .unwrap()
            .get(&req.item_id)
            .and_then(|list| list.get(req.file_index).cloned())
            .or_else(|| {
                if item.files.len() == 1 {
                    item.local_path.as_ref().map(PathBuf::from)
                } else {
                    None
                }
            });

        let Some(path) = src_path.filter(|p| p.exists() && p.is_file()) else {
            let _ = write_json_frame(
                &mut send,
                &UniversalPullResponse {
                    ok: false,
                    error: Some("source file is no longer available on originating device".to_string()),
                    rel_path: entry.rel_path,
                    total_size: entry.size,
                    start_offset: 0,
                    file_blake3: None,
                },
            )
            .await;
            let _ = send.finish();
            return;
        };

        let actual_size = match tokio::fs::metadata(&path).await {
            Ok(m) => m.len(),
            Err(e) => {
                let _ = write_json_frame(
                    &mut send,
                    &UniversalPullResponse {
                        ok: false,
                        error: Some(format!("cannot read file metadata: {e}")),
                        rel_path: entry.rel_path,
                        total_size: entry.size,
                        start_offset: 0,
                        file_blake3: None,
                    },
                )
                .await;
                let _ = send.finish();
                return;
            }
        };

        let start_offset = req.offset.min(actual_size);
        let file_blake3 = entry.blake3.clone().or_else(|| {
            if item.files.len() == 1 {
                item.blake3.clone()
            } else {
                None
            }
        });

        let resp = UniversalPullResponse {
            ok: true,
            error: None,
            rel_path: entry.rel_path,
            total_size: actual_size,
            start_offset,
            file_blake3,
        };
        if write_json_frame(&mut send, &resp).await.is_err() {
            return;
        }

        let transfer_id = Uuid::now_v7().to_string();
        let peer_name = self
            .inner
            .peers
            .read()
            .unwrap()
            .get(peer_id)
            .map(|p| p.info.name.clone())
            .unwrap_or_else(|| "LAN Device".to_string());
        let now = chrono::Utc::now().timestamp_millis();
        let cancel = self.inner.shutdown.child_token();

        self.register_active_transfer(
            TransferProgress {
                transfer_id: transfer_id.clone(),
                channel: DropChannel::Universal,
                direction: TransferDirection::Send,
                item_id: Some(req.item_id.clone()),
                peer_id: peer_id.to_string(),
                peer_name,
                title: item.title.clone(),
                kind: item.kind,
                status: TransferStatus::Transferring,
                bytes_transferred: start_offset,
                total_bytes: actual_size,
                files_completed: 0,
                total_files: item.file_count,
                speed_bytes_per_sec: 0,
                eta_seconds: None,
                blake3_verified: false,
                blake3_hash: None,
                local_path: Some(path.to_string_lossy().to_string()),
                error: None,
                created_at: now,
                updated_at: now,
            },
            cancel.clone(),
        );

        let started = std::time::Instant::now();
        let mut last_emit = std::time::Instant::now();
        let res = stream_file_to_writer(&path, start_offset, &mut send, &cancel, |sent_total, _| {
            if last_emit.elapsed().as_millis() >= 100 || sent_total >= actual_size {
                last_emit = std::time::Instant::now();
                let elapsed = started.elapsed().as_secs_f64().max(0.001);
                let delta = sent_total.saturating_sub(start_offset);
                let speed = (delta as f64 / elapsed) as u64;
                let eta = if speed > 0 && actual_size > sent_total {
                    Some((actual_size - sent_total) / speed)
                } else {
                    Some(0)
                };
                self.update_transfer_progress(&transfer_id, sent_total, 0, speed, eta);
            }
        })
        .await;

        let _ = send.finish();
        match res {
            Ok(outcome) => {
                let _ = self.finish_transfer_success(
                    &transfer_id,
                    actual_size,
                    1,
                    outcome.avg_speed_bps,
                    outcome.blake3_hash,
                    Some(path.to_string_lossy().to_string()),
                    None,
                );
            }
            Err(RaktaktoError::Cancelled(_)) => {
                let _ = self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Cancelled,
                    "Upload cancelled".to_string(),
                );
            }
            Err(e) => {
                let _ = self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Failed,
                    e.to_string(),
                );
            }
        }
    }

    // ---- Isolated Private Drop Receiver Handlers ----

    async fn handle_private_control_stream(
        &self,
        peer_id: &str,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
    ) {
        let msg: PrivateControlMessage = match read_json_frame(&mut recv).await {
            Ok(m) => m,
            Err(_) => return,
        };

        match msg {
            PrivateControlMessage::Offer {
                transfer_id,
                sender_id,
                sender_name,
                sender_os,
                kind,
                title,
                mime_type,
                total_size,
                file_count,
                files,
                text_content,
                created_at,
            } => {
                // Enforce identity match with authenticated QUIC peer
                if sender_id != peer_id {
                    let _ = write_json_frame(
                        &mut send,
                        &PrivateControlMessage::OfferResponse {
                            transfer_id,
                            accepted: false,
                            reason: Some("sender ID mismatch".to_string()),
                            resume_offsets: Vec::new(),
                        },
                    )
                    .await;
                    let _ = send.finish();
                    return;
                }

                let policy = self.inner.settings.read().unwrap().incoming_policy;
                let threshold_bytes =
                    self.inner.settings.read().unwrap().auto_accept_threshold_mb * 1024 * 1024;

                let accepted = match policy {
                    crate::config::IncomingPolicy::RejectAll => false,
                    crate::config::IncomingPolicy::AutoAcceptTrusted => true,
                    crate::config::IncomingPolicy::AutoAcceptBelowThreshold
                        if total_size <= threshold_bytes =>
                    {
                        true
                    }
                    crate::config::IncomingPolicy::AlwaysAsk
                    | crate::config::IncomingPolicy::AutoAcceptBelowThreshold => {
                        let offer = PrivateOfferRequest {
                            transfer_id: transfer_id.clone(),
                            sender_id: sender_id.clone(),
                            sender_name: sender_name.clone(),
                            sender_os,
                            kind,
                            title: title.clone(),
                            mime_type,
                            total_size,
                            file_count,
                            files: files.clone(),
                            text_preview: text_content
                                .as_ref()
                                .map(|t| first_line_preview(t, 160)),
                            created_at,
                        };
                        let (tx, rx) = oneshot::channel();
                        self.inner.pending_private_offers.lock().unwrap().insert(
                            transfer_id.clone(),
                            PendingPrivateOfferEntry {
                                offer: offer.clone(),
                                tx,
                            },
                        );
                        self.emit(AppEvent::PrivateOfferReceived(offer));

                        match tokio::time::timeout(Duration::from_secs(115), rx).await {
                            Ok(Ok(choice)) => choice,
                            _ => {
                                self.inner
                                    .pending_private_offers
                                    .lock()
                                    .unwrap()
                                    .remove(&transfer_id);
                                false
                            }
                        }
                    }
                };

                if !accepted {
                    let _ = write_json_frame(
                        &mut send,
                        &PrivateControlMessage::OfferResponse {
                            transfer_id: transfer_id.clone(),
                            accepted: false,
                            reason: Some("declined by recipient".to_string()),
                            resume_offsets: Vec::new(),
                        },
                    )
                    .await;
                    let _ = send.finish();

                    let _ = self.inner.storage.upsert_history(&HistoryEntry {
                        id: transfer_id,
                        channel: DropChannel::Private,
                        direction: TransferDirection::Receive,
                        peer_id: sender_id,
                        peer_name: sender_name,
                        title,
                        kind,
                        total_bytes: total_size,
                        status: TransferStatus::Declined,
                        blake3_hash: None,
                        blake3_verified: false,
                        local_path: None,
                        text_content: None,
                        error: Some("declined".to_string()),
                        avg_speed_bps: 0,
                        created_at,
                        completed_at: Some(chrono::Utc::now().timestamp_millis()),
                    });
                    return;
                }

                // Pure private text transfer (isolated — NEVER inserted into universal_items!)
                if let Some(txt) = text_content {
                    if files.is_empty() {
                        let _ = write_json_frame(
                            &mut send,
                            &PrivateControlMessage::OfferResponse {
                                transfer_id: transfer_id.clone(),
                                accepted: true,
                                reason: None,
                                resume_offsets: Vec::new(),
                            },
                        )
                        .await;
                        let _ = send.finish();

                        let hash = blake3::hash(txt.as_bytes()).to_hex().to_string();
                        let _ = self.inner.storage.upsert_history(&HistoryEntry {
                            id: transfer_id.clone(),
                            channel: DropChannel::Private,
                            direction: TransferDirection::Receive,
                            peer_id: sender_id.clone(),
                            peer_name: sender_name.clone(),
                            title,
                            kind,
                            total_bytes: total_size,
                            status: TransferStatus::Completed,
                            blake3_hash: Some(hash),
                            blake3_verified: true,
                            local_path: None,
                            text_content: Some(txt.clone()),
                            error: None,
                            avg_speed_bps: total_size,
                            created_at,
                            completed_at: Some(chrono::Utc::now().timestamp_millis()),
                        });

                        self.emit(AppEvent::PrivateTextReceived {
                            transfer_id,
                            sender_id,
                            sender_name,
                            text: txt,
                            created_at,
                        });
                        return;
                    }
                }

                // File/folder Private Drop: compute resume offsets per file and prepare receiver state
                let mut resume_offsets = Vec::with_capacity(files.len());
                for (idx, f) in files.iter().enumerate() {
                    let key = format!("priv:{sender_id}:{title}:{idx}:{}", f.rel_path);
                    let (offset, _) = prepare_resume_offset(&self.inner.storage, &key, f.size);
                    resume_offsets.push(offset);
                }

                let cancel = CancellationToken::new();
                let now = chrono::Utc::now().timestamp_millis();
                self.register_active_transfer(
                    TransferProgress {
                        transfer_id: transfer_id.clone(),
                        channel: DropChannel::Private,
                        direction: TransferDirection::Receive,
                        item_id: None,
                        peer_id: sender_id.clone(),
                        peer_name: sender_name.clone(),
                        title: title.clone(),
                        kind,
                        status: TransferStatus::Transferring,
                        bytes_transferred: 0,
                        total_bytes: total_size,
                        files_completed: 0,
                        total_files: files.len() as u32,
                        speed_bytes_per_sec: 0,
                        eta_seconds: None,
                        blake3_verified: false,
                        blake3_hash: None,
                        local_path: None,
                        error: None,
                        created_at,
                        updated_at: now,
                    },
                    cancel.clone(),
                );

                self.inner.accepted_incoming_private.lock().unwrap().insert(
                    transfer_id.clone(),
                    AcceptedIncomingPrivate {
                        sender_id,
                        _sender_name: sender_name,
                        title,
                        kind,
                        total_size,
                        files,
                        bytes_completed_prior_files: 0,
                        files_completed: 0,
                        first_saved_path: None,
                        cancel,
                        created_at,
                    },
                );

                let _ = write_json_frame(
                    &mut send,
                    &PrivateControlMessage::OfferResponse {
                        transfer_id,
                        accepted: true,
                        reason: None,
                        resume_offsets,
                    },
                )
                .await;
                let _ = send.finish();
            }
            PrivateControlMessage::Cancel {
                transfer_id,
                reason,
            } => {
                if let Some(handle) = self
                    .inner
                    .active_transfers
                    .read()
                    .unwrap()
                    .get(&transfer_id)
                {
                    handle.cancel.cancel();
                }
                if let Some(inc) = self
                    .inner
                    .accepted_incoming_private
                    .lock()
                    .unwrap()
                    .remove(&transfer_id)
                {
                    inc.cancel.cancel();
                }
                let _ = self.finish_transfer_error(
                    &transfer_id,
                    TransferStatus::Cancelled,
                    reason,
                );
            }
            _ => {}
        }
    }

    async fn handle_private_data_stream(
        &self,
        peer_id: &str,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
    ) {
        let header: PrivateDataHeader = match read_json_frame(&mut recv).await {
            Ok(h) => h,
            Err(_) => return,
        };

        let accepted_meta = {
            let map = self.inner.accepted_incoming_private.lock().unwrap();
            map.get(&header.transfer_id).map(|inc| {
                let f_size = inc
                    .files
                    .get(header.file_index)
                    .map(|f| f.size)
                    .unwrap_or(header.total_size);
                (
                    inc.sender_id.clone(),
                    inc.title.clone(),
                    inc.total_size,
                    inc.bytes_completed_prior_files,
                    inc.files.len() as u32,
                    inc.cancel.clone(),
                    f_size,
                )
            })
        };

        let Some((
            sender_id,
            title,
            total_size,
            prior_bytes,
            total_files,
            cancel,
            expected_file_size,
        )) = accepted_meta
        else {
            let _ = write_json_frame(
                &mut send,
                &PrivateDataAck {
                    ok: false,
                    verified: false,
                    bytes_received: 0,
                    error: Some("transfer was not accepted".to_string()),
                },
            )
            .await;
            let _ = send.finish();
            return;
        };

        if sender_id != peer_id {
            return;
        }

        let download_dir = self.inner.settings.read().unwrap().download_dir.clone();
        let resume_key = format!(
            "priv:{sender_id}:{title}:{}:{}",
            header.file_index, header.rel_path
        );
        let (_, part_path) =
            prepare_resume_offset(&self.inner.storage, &resume_key, expected_file_size);

        let tid_cb = header.transfer_id.clone();
        let engine_cb = self.clone();
        let completed_before = header.file_index as u32;

        let outcome = receive_file_from_reader(
            &mut recv,
            &self.inner.storage,
            &resume_key,
            &download_dir,
            &header.rel_path,
            header.total_size,
            header.start_offset,
            part_path,
            None,
            &cancel,
            move |file_pos, speed| {
                let done = (prior_bytes + file_pos).min(total_size);
                let eta = if speed > 0 && total_size > done {
                    Some((total_size - done) / speed)
                } else {
                    Some(0)
                };
                engine_cb.update_transfer_progress(
                    &tid_cb,
                    done,
                    completed_before,
                    speed,
                    eta,
                );
            },
        )
        .await;

        let out = match outcome {
            Ok(o) => o,
            Err(RaktaktoError::Cancelled(msg)) => {
                let _ = write_json_frame(
                    &mut send,
                    &PrivateDataAck {
                        ok: false,
                        verified: false,
                        bytes_received: 0,
                        error: Some(msg.clone()),
                    },
                )
                .await;
                let _ = send.finish();
                let _ = self.finish_transfer_error(
                    &header.transfer_id,
                    TransferStatus::Cancelled,
                    msg,
                );
                return;
            }
            Err(e) => {
                let msg = e.to_string();
                let _ = write_json_frame(
                    &mut send,
                    &PrivateDataAck {
                        ok: false,
                        verified: false,
                        bytes_received: 0,
                        error: Some(msg.clone()),
                    },
                )
                .await;
                let _ = send.finish();
                let _ = self.finish_transfer_error(
                    &header.transfer_id,
                    TransferStatus::Failed,
                    msg,
                );
                return;
            }
        };

        // Read sender's footer containing full BLAKE3 hash and verify if present
        let verified = out.blake3_verified;
        if let Ok(footer) = read_json_frame::<_, PrivateDataFooter>(&mut recv).await {
            if let (Some(expected), Some(actual)) =
                (footer.file_blake3.as_deref(), out.blake3_hash.as_deref())
            {
                if !expected.eq_ignore_ascii_case(actual) {
                    let _ = tokio::fs::remove_file(&out.final_path).await;
                    let err_msg = format!(
                        "BLAKE3 integrity mismatch: expected {expected}, got {actual}"
                    );
                    let _ = write_json_frame(
                        &mut send,
                        &PrivateDataAck {
                            ok: false,
                            verified: false,
                            bytes_received: out.bytes_transferred,
                            error: Some(err_msg.clone()),
                        },
                    )
                    .await;
                    let _ = send.finish();
                    let _ = self.finish_transfer_error(
                        &header.transfer_id,
                        TransferStatus::Failed,
                        err_msg,
                    );
                    return;
                }
            }
        }

        let _ = write_json_frame(
            &mut send,
            &PrivateDataAck {
                ok: true,
                verified,
                bytes_received: out.bytes_transferred,
                error: None,
            },
        )
        .await;
        let _ = send.finish();

        // Update incoming multi-file completion progress
        let all_done = {
            let mut map = self.inner.accepted_incoming_private.lock().unwrap();
            if let Some(inc) = map.get_mut(&header.transfer_id) {
                inc.bytes_completed_prior_files += header.total_size;
                inc.files_completed += 1;
                if inc.first_saved_path.is_none() {
                    inc.first_saved_path = Some(out.final_path.clone());
                }
                if inc.files_completed >= total_files {
                    let saved = if inc.kind == DropContentKind::Folder {
                        Some(download_dir.join(&inc.title).to_string_lossy().to_string())
                    } else {
                        inc.first_saved_path
                            .as_ref()
                            .map(|p| p.to_string_lossy().to_string())
                    };
                    let _ = inc.created_at;
                    map.remove(&header.transfer_id);
                    Some(saved)
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(saved_path) = all_done {
            let _ = self.finish_transfer_success(
                &header.transfer_id,
                total_size,
                total_files,
                out.avg_speed_bps,
                out.blake3_hash,
                saved_path,
                None,
            );
        }
    }

    // ---- Discovery & Auto-Reconnect Loops ----

    fn spawn_discovery_consumer(&self, mut rx: mpsc::UnboundedReceiver<DiscoveredPeer>) {
        let engine = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = engine.inner.shutdown.cancelled() => break,
                    maybe = rx.recv() => {
                        let Some(disc) = maybe else { break };
                        engine.handle_discovered_peer(disc);
                    }
                }
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn inject_discovered_peer_for_test(
        &self,
        device_id: String,
        name: String,
        os: DeviceOs,
        fingerprint_prefix: String,
        address: String,
        port: u16,
    ) {
        self.handle_discovered_peer(DiscoveredPeer {
            device_id,
            name,
            os,
            fingerprint_prefix,
            address,
            port,
        });
    }

    fn handle_discovered_peer(&self, disc: DiscoveredPeer) {
        if disc.device_id == self.inner.identity.device_id {
            return;
        }
        #[cfg(not(test))]
        if let Ok(ip) = disc.address.parse::<IpAddr>() {
            if ip.is_loopback() || ip.is_unspecified() {
                return;
            }
        }
        let now = chrono::Utc::now().timestamp_millis();
        let (should_connect, addr_to_dial, updated_info) = {
            let mut peers = self.inner.peers.write().unwrap();
            let entry = peers.entry(disc.device_id.clone()).or_insert_with(|| {
                PeerRecord {
                    info: DeviceInfo {
                        device_id: disc.device_id.clone(),
                        name: disc.name.clone(),
                        os: disc.os,
                        fingerprint: disc.fingerprint_prefix.clone(),
                        short_fingerprint: format_short_fingerprint(&disc.fingerprint_prefix),
                        addresses: vec![disc.address.clone()],
                        port: disc.port,
                        status: ConnectionStatus::Discovered,
                        trusted: false,
                        last_seen: now,
                        rtt_ms: None,
                    },
                    conn: None,
                }
            });

            entry.info.name = disc.name;
            entry.info.os = disc.os;
            entry.info.port = disc.port;
            entry.info.last_seen = now;
            if !entry.info.addresses.contains(&disc.address) {
                entry.info.addresses.insert(0, disc.address.clone());
                entry.info.addresses.truncate(4);
            }
            if entry.info.status == ConnectionStatus::Offline {
                entry.info.status = ConnectionStatus::Discovered;
            }

            let is_connected = entry
                .conn
                .as_ref()
                .map(|c| c.close_reason().is_none())
                .unwrap_or(false);
            // Auto-connect to EVERY discovered device on the same LAN so Universal Drop works with zero pairing!
            let want_connect = !is_connected && entry.info.status != ConnectionStatus::Connecting;
            if want_connect {
                entry.info.status = ConnectionStatus::Connecting;
            }

            let target = format!("{}:{}", disc.address, disc.port);
            (want_connect, target, entry.info.clone())
        };

        self.emit(AppEvent::DeviceUpdated(updated_info));

        if should_connect {
            let engine = self.clone();
            let pid = disc.device_id;
            tokio::spawn(async move {
                if let Ok(sa) = addr_to_dial.parse::<SocketAddr>() {
                    let _ = engine.connect_lan_peer(&pid, sa).await;
                }
            });
        }
    }

    fn spawn_reconnector_loop(&self) {
        let engine = self.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tokio::select! {
                    _ = engine.inner.shutdown.cancelled() => break,
                    _ = tick.tick() => {
                        let candidates: Vec<(String, SocketAddr)> = {
                            let peers = engine.inner.peers.read().unwrap();
                            peers
                                .values()
                                .filter(|p| {
                                    p.info.status != ConnectionStatus::Connecting
                                        && p.conn.as_ref().map(|c| c.close_reason().is_some()).unwrap_or(true)
                                })
                                .filter_map(|p| {
                                    let ip = p.info.addresses.iter().find(|a| {
                                        a.parse::<IpAddr>()
                                            .map(|ip| !ip.is_loopback() && !ip.is_unspecified())
                                            .unwrap_or(false)
                                    })?;
                                    let sa: SocketAddr = format!("{ip}:{}", p.info.port).parse().ok()?;
                                    Some((p.info.device_id.clone(), sa))
                                })
                                .collect()
                        };
                        for (pid, sa) in candidates {
                            let eng = engine.clone();
                            tokio::spawn(async move {
                                let _ = eng.connect_lan_peer(&pid, sa).await;
                            });
                        }
                    }
                }
            }
        });
    }

    /// Connect to any discovered or known LAN peer over TLS 1.3 QUIC.
    /// Universal Drop syncs immediately; Private Drop unlocks once both peers are paired/trusted.
    async fn connect_lan_peer(&self, device_id: &str, addr: SocketAddr) -> Result<()> {
        let conn = match connect_peer(&self.inner.endpoint, addr).await {
            Ok(c) => c,
            Err(e) => {
                let mut peers = self.inner.peers.write().unwrap();
                if let Some(rec) = peers.get_mut(device_id) {
                    if rec.info.status == ConnectionStatus::Connecting {
                        rec.info.status = ConnectionStatus::Offline;
                    }
                }
                return Err(e);
            }
        };

        let peer_fp = extract_peer_fingerprint(&conn)?;
        let local_trusted = self
            .inner
            .storage
            .is_fingerprint_trusted(&peer_fp)?
            .is_some();

        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| RaktaktoError::Transport(e.to_string()))?;

        let local_name = self.inner.settings.read().unwrap().device_name.clone();
        send.write_u8(StreamChannel::Control as u8).await?;
        write_json_frame(
            &mut send,
            &ControlMessage::Hello {
                protocol_version: PROTOCOL_VERSION,
                device_id: self.inner.identity.device_id.clone(),
                device_name: local_name,
                os: self.inner.local_os,
                listen_port: self.inner.listen_port,
            },
        )
        .await?;
        let _ = send.finish();

        let ack: ControlMessage =
            tokio::time::timeout(Duration::from_secs(8), read_json_frame(&mut recv))
                .await
                .map_err(|_| RaktaktoError::Transport("HelloAck timeout".to_string()))??;

        match ack {
            ControlMessage::HelloAck {
                device_id: remote_id,
                device_name,
                os,
                listen_port,
                trusted: remote_trusted,
                ..
            } => {
                let is_mutually_trusted = local_trusted && remote_trusted;
                let ip_str = addr.ip().to_string();
                if local_trusted {
                    let _ = self.inner.storage.upsert_trusted_device(
                        &remote_id,
                        &device_name,
                        os,
                        &peer_fp,
                        Some(&ip_str),
                        listen_port,
                    );
                }
                self.register_live_connection(
                    remote_id.clone(),
                    device_name,
                    os,
                    peer_fp,
                    ip_str,
                    listen_port,
                    is_mutually_trusted,
                    conn.clone(),
                );
                self.spawn_connection_dispatcher(conn, remote_id.clone(), is_mutually_trusted);
                self.trigger_universal_sync(&remote_id);
                Ok(())
            }
            _ => {
                conn.close(1u32.into(), b"unexpected hello ack");
                Err(RaktaktoError::Transport("unexpected HelloAck".to_string()))
            }
        }
    }

    // ---- Shared State Helpers ----

    #[allow(clippy::too_many_arguments)]
    fn register_live_connection(
        &self,
        device_id: String,
        name: String,
        os: DeviceOs,
        fingerprint: String,
        ip: String,
        port: u16,
        trusted: bool,
        conn: quinn::Connection,
    ) -> DeviceInfo {
        let now = chrono::Utc::now().timestamp_millis();
        let rtt_ms = Some(conn.rtt().as_millis() as u32);
        let info = {
            let mut peers = self.inner.peers.write().unwrap();
            let entry = peers.entry(device_id.clone()).or_insert_with(|| PeerRecord {
                info: DeviceInfo {
                    device_id: device_id.clone(),
                    name: name.clone(),
                    os,
                    short_fingerprint: format_short_fingerprint(&fingerprint),
                    fingerprint: fingerprint.clone(),
                    addresses: vec![ip.clone()],
                    port,
                    status: ConnectionStatus::Connected,
                    trusted,
                    last_seen: now,
                    rtt_ms,
                },
                conn: None,
            });
            entry.info.name = name;
            entry.info.os = os;
            entry.info.fingerprint = fingerprint.clone();
            entry.info.short_fingerprint = format_short_fingerprint(&fingerprint);
            entry.info.port = port;
            entry.info.trusted = trusted;
            entry.info.status = ConnectionStatus::Connected;
            entry.info.last_seen = now;
            entry.info.rtt_ms = rtt_ms;
            if !entry.info.addresses.contains(&ip) {
                entry.info.addresses.insert(0, ip);
                entry.info.addresses.truncate(4);
            }
            entry.conn = Some(conn);
            entry.info.clone()
        };
        self.emit(AppEvent::DeviceUpdated(info.clone()));
        info
    }

    fn get_any_connection(&self, peer_id: &str) -> Option<quinn::Connection> {
        let peers = self.inner.peers.read().unwrap();
        let rec = peers.get(peer_id)?;
        rec.conn.clone().filter(|c| c.close_reason().is_none())
    }

    fn connected_all_connections(&self) -> Vec<(String, quinn::Connection)> {
        self.inner
            .peers
            .read()
            .unwrap()
            .iter()
            .filter_map(|(id, rec)| {
                let c = rec.conn.as_ref()?.clone();
                if c.close_reason().is_none() {
                    Some((id.clone(), c))
                } else {
                    None
                }
            })
            .collect()
    }

    fn get_trusted_connection(&self, peer_id: &str) -> Option<quinn::Connection> {
        let peers = self.inner.peers.read().unwrap();
        let rec = peers.get(peer_id)?;
        if !rec.info.trusted {
            return None;
        }
        rec.conn.clone().filter(|c| c.close_reason().is_none())
    }

    fn connected_trusted_connections(&self) -> Vec<(String, quinn::Connection)> {
        self.inner
            .peers
            .read()
            .unwrap()
            .iter()
            .filter_map(|(id, rec)| {
                if !rec.info.trusted {
                    return None;
                }
                let c = rec.conn.as_ref()?.clone();
                if c.close_reason().is_none() {
                    Some((id.clone(), c))
                } else {
                    None
                }
            })
            .collect()
    }

    fn register_active_transfer(&self, progress: TransferProgress, cancel: CancellationToken) {
        self.inner.active_transfers.write().unwrap().insert(
            progress.transfer_id.clone(),
            ActiveTransferHandle {
                progress: progress.clone(),
                cancel,
            },
        );
        self.emit(AppEvent::TransferUpdated(progress));
    }

    fn set_transfer_status(&self, transfer_id: &str, status: TransferStatus) {
        let updated = {
            let mut map = self.inner.active_transfers.write().unwrap();
            if let Some(h) = map.get_mut(transfer_id) {
                h.progress.status = status;
                h.progress.updated_at = chrono::Utc::now().timestamp_millis();
                Some(h.progress.clone())
            } else {
                None
            }
        };
        if let Some(p) = updated {
            self.emit(AppEvent::TransferUpdated(p));
        }
    }

    fn update_transfer_progress(
        &self,
        transfer_id: &str,
        bytes_transferred: u64,
        files_completed: u32,
        speed_bps: u64,
        eta_seconds: Option<u64>,
    ) {
        let updated = {
            let mut map = self.inner.active_transfers.write().unwrap();
            if let Some(h) = map.get_mut(transfer_id) {
                h.progress.bytes_transferred = bytes_transferred;
                h.progress.files_completed = files_completed;
                h.progress.speed_bytes_per_sec = speed_bps;
                h.progress.eta_seconds = eta_seconds;
                h.progress.updated_at = chrono::Utc::now().timestamp_millis();
                Some(h.progress.clone())
            } else {
                None
            }
        };
        if let Some(p) = updated {
            self.emit(AppEvent::TransferUpdated(p));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_transfer_success(
        &self,
        transfer_id: &str,
        total_bytes: u64,
        files_completed: u32,
        avg_speed_bps: u64,
        blake3_hash: Option<String>,
        local_path: Option<String>,
        text_content: Option<String>,
    ) -> Result<TransferProgress> {
        let now = chrono::Utc::now().timestamp_millis();
        let progress = {
            let mut map = self.inner.active_transfers.write().unwrap();
            let handle = map
                .get_mut(transfer_id)
                .ok_or_else(|| RaktaktoError::ItemNotFound(transfer_id.to_string()))?;
            handle.progress.status = TransferStatus::Completed;
            handle.progress.bytes_transferred = total_bytes;
            handle.progress.files_completed = files_completed;
            handle.progress.speed_bytes_per_sec = avg_speed_bps;
            handle.progress.eta_seconds = Some(0);
            handle.progress.blake3_verified = true;
            handle.progress.blake3_hash = blake3_hash.clone();
            handle.progress.local_path = local_path.clone();
            handle.progress.updated_at = now;
            handle.progress.clone()
        };

        let _ = self.inner.storage.upsert_history(&HistoryEntry {
            id: progress.transfer_id.clone(),
            channel: progress.channel,
            direction: progress.direction,
            peer_id: progress.peer_id.clone(),
            peer_name: progress.peer_name.clone(),
            title: progress.title.clone(),
            kind: progress.kind,
            total_bytes: progress.total_bytes,
            status: TransferStatus::Completed,
            blake3_hash,
            blake3_verified: true,
            local_path,
            text_content,
            error: None,
            avg_speed_bps,
            created_at: progress.created_at,
            completed_at: Some(now),
        });

        self.emit(AppEvent::TransferUpdated(progress.clone()));
        Ok(progress)
    }

    fn finish_transfer_error(
        &self,
        transfer_id: &str,
        status: TransferStatus,
        error: String,
    ) -> Result<TransferProgress> {
        let now = chrono::Utc::now().timestamp_millis();
        let maybe_progress = {
            let mut map = self.inner.active_transfers.write().unwrap();
            map.get_mut(transfer_id).map(|handle| {
                handle.progress.status = status;
                handle.progress.error = Some(error.clone());
                handle.progress.speed_bytes_per_sec = 0;
                handle.progress.eta_seconds = None;
                handle.progress.updated_at = now;
                handle.progress.clone()
            })
        };

        if let Some(progress) = maybe_progress {
            let _ = self.inner.storage.upsert_history(&HistoryEntry {
                id: progress.transfer_id.clone(),
                channel: progress.channel,
                direction: progress.direction,
                peer_id: progress.peer_id.clone(),
                peer_name: progress.peer_name.clone(),
                title: progress.title.clone(),
                kind: progress.kind,
                total_bytes: progress.total_bytes,
                status,
                blake3_hash: None,
                blake3_verified: false,
                local_path: progress.local_path.clone(),
                text_content: None,
                error: Some(error),
                avg_speed_bps: 0,
                created_at: progress.created_at,
                completed_at: Some(now),
            });
            self.emit(AppEvent::TransferUpdated(progress.clone()));
            Ok(progress)
        } else {
            Err(RaktaktoError::Transfer(error))
        }
    }
}

fn first_line_preview(s: &str, max_chars: usize) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or(s).trim();
    if line.chars().count() <= max_chars {
        line.to_string()
    } else {
        let cut: String = line.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

/// Inspect a local file path to detect its kind & MIME (exported helper for UIs).
pub fn inspect_local_file_kind(path: &Path) -> (DropContentKind, String) {
    classify_path(path)
}
