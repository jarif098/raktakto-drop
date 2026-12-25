use crate::config::{AppSettings, DeviceOs};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Discovered,
    Connecting,
    Connected,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropChannel {
    Universal,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropContentKind {
    Text,
    Url,
    Image,
    Video,
    Audio,
    Pdf,
    Document,
    Archive,
    Code,
    Executable,
    Folder,
    MultiFile,
    Binary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFileEntry {
    /// Relative POSIX-style path (e.g. "docs/readme.md" or "photo.png").
    pub rel_path: String,
    pub size: u64,
    pub mime_type: String,
    pub blake3: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub name: String,
    pub os: DeviceOs,
    pub fingerprint: String,
    pub short_fingerprint: String,
    pub addresses: Vec<String>,
    pub port: u16,
    pub status: ConnectionStatus,
    pub trusted: bool,
    pub last_seen: i64,
    pub rtt_ms: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalNodeInfo {
    pub device_id: String,
    pub name: String,
    pub os: DeviceOs,
    pub fingerprint: String,
    pub short_fingerprint: String,
    pub local_ips: Vec<String>,
    pub port: u16,
    pub pairing_pin: String,
    pub pairing_uri: String,
    pub qr_svg: String,
}

/// An item synchronized across the Universal Drop shared feed.
/// Large file bytes are NEVER duplicated eagerly — only lightweight metadata
/// (and optional tiny thumbnail / inline text) is synced.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalDropItem {
    pub id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub sender_os: DeviceOs,
    pub kind: DropContentKind,
    /// Display title: filename, folder name, or truncated text snippet.
    pub title: String,
    pub mime_type: String,
    pub total_size: u64,
    pub file_count: u32,
    pub files: Vec<ManifestFileEntry>,
    /// Inline text content for text/URL/clipboard drops (up to 256 KiB).
    pub text_content: Option<String>,
    /// Tiny inline JPEG/WebP thumbnail encoded as data URI (`data:image/jpeg;base64,...`) for instant preview.
    pub thumbnail_data_uri: Option<String>,
    /// Verified BLAKE3 hash (for single files or manifest digest).
    pub blake3: Option<String>,
    pub created_at: i64,
    /// Origin-local source path (NEVER transmitted over the wire; only populated on the device that owns or downloaded the item).
    #[serde(default)]
    pub local_path: Option<String>,
    /// Whether the content is already available locally on this device (either originated here or already downloaded).
    #[serde(default)]
    pub available_locally: bool,
    /// True if this item originated from the local device.
    #[serde(default)]
    pub is_local_origin: bool,
}

/// Wire-safe view of `UniversalDropItem` stripped of local filesystem paths.
impl UniversalDropItem {
    pub fn wire_clone(&self) -> Self {
        let mut c = self.clone();
        c.local_path = None;
        c.available_locally = false;
        c.is_local_origin = false;
        c
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalTombstone {
    pub item_id: String,
    pub deleted_by: String,
    pub deleted_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferDirection {
    Send,
    Receive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    PendingApproval,
    Queued,
    Transferring,
    Verifying,
    Completed,
    Declined,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub transfer_id: String,
    pub channel: DropChannel,
    pub direction: TransferDirection,
    pub item_id: Option<String>,
    pub peer_id: String,
    pub peer_name: String,
    pub title: String,
    pub kind: DropContentKind,
    pub status: TransferStatus,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub files_completed: u32,
    pub total_files: u32,
    pub speed_bytes_per_sec: u64,
    pub eta_seconds: Option<u64>,
    pub blake3_verified: bool,
    pub blake3_hash: Option<String>,
    pub local_path: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Incoming Private Drop request awaiting user acceptance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateOfferRequest {
    pub transfer_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub sender_os: DeviceOs,
    pub kind: DropContentKind,
    pub title: String,
    pub mime_type: String,
    pub total_size: u64,
    pub file_count: u32,
    pub files: Vec<ManifestFileEntry>,
    pub text_preview: Option<String>,
    pub created_at: i64,
}

/// Incoming pairing request awaiting user confirmation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingRequestPrompt {
    pub request_id: String,
    pub device_id: String,
    pub device_name: String,
    pub os: DeviceOs,
    pub fingerprint: String,
    pub short_fingerprint: String,
    pub verification_code: String,
    pub remote_addr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub channel: DropChannel,
    pub direction: TransferDirection,
    pub peer_id: String,
    pub peer_name: String,
    pub title: String,
    pub kind: DropContentKind,
    pub total_bytes: u64,
    pub status: TransferStatus,
    pub blake3_hash: Option<String>,
    pub blake3_verified: bool,
    pub local_path: Option<String>,
    pub text_content: Option<String>,
    pub error: Option<String>,
    pub avg_speed_bps: u64,
    pub created_at: i64,
    pub completed_at: Option<i64>,
}

/// Real-time events pushed from `raktakto-core` to UI clients (Desktop Tauri, Android JNI, iOS Swift, CLI).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum AppEvent {
    NodeReady(LocalNodeInfo),
    DeviceUpdated(DeviceInfo),
    DeviceRemoved { device_id: String },
    UniversalItemAdded(UniversalDropItem),
    UniversalItemUpdated(UniversalDropItem),
    UniversalItemRemoved { item_id: String },
    UniversalFeedSynced { count: usize },
    TransferUpdated(TransferProgress),
    PrivateOfferReceived(PrivateOfferRequest),
    PrivateTextReceived {
        transfer_id: String,
        sender_id: String,
        sender_name: String,
        text: String,
        created_at: i64,
    },
    PairingRequested(PairingRequestPrompt),
    PairingCompleted {
        device_id: String,
        device_name: String,
        accepted: bool,
        reason: Option<String>,
    },
    SettingsUpdated(AppSettings),
    Error { message: String },
}
