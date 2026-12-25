use crate::config::DeviceOs;
use crate::error::{RaktaktoError, Result};
use crate::models::{DropContentKind, ManifestFileEntry, UniversalDropItem, UniversalTombstone};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// 1-byte logical channel discriminator sent at the start of every QUIC stream.
/// Guarantees strict protocol-level isolation between Control, Universal Drop, and Private Drop.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamChannel {
    /// Identity hello, pairing handshake, keepalive.
    Control = 0x01,
    /// Universal Drop real-time metadata & tombstone synchronization.
    UniversalSync = 0x02,
    /// On-demand streaming download of a Universal Drop file/folder item.
    UniversalPull = 0x03,
    /// Isolated Private Drop control (offers, responses, progress acks, cancellations).
    PrivateControl = 0x04,
    /// Isolated Private Drop streaming payload transfer.
    PrivateData = 0x05,
}

impl StreamChannel {
    pub fn from_byte(b: u8) -> Result<Self> {
        match b {
            0x01 => Ok(Self::Control),
            0x02 => Ok(Self::UniversalSync),
            0x03 => Ok(Self::UniversalPull),
            0x04 => Ok(Self::PrivateControl),
            0x05 => Ok(Self::PrivateData),
            other => Err(RaktaktoError::Transport(format!(
                "unknown stream channel tag: 0x{other:02x}"
            ))),
        }
    }
}

/// Maximum control/metadata JSON frame size (8 MiB — safely accommodates large folder manifests & snapshots).
pub const MAX_FRAME_LEN: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ControlMessage {
    Hello {
        protocol_version: u16,
        device_id: String,
        device_name: String,
        os: DeviceOs,
        listen_port: u16,
    },
    HelloAck {
        protocol_version: u16,
        device_id: String,
        device_name: String,
        os: DeviceOs,
        listen_port: u16,
        trusted: bool,
    },
    PairRequest {
        device_id: String,
        device_name: String,
        os: DeviceOs,
        listen_port: u16,
        /// Optional 6-digit PIN or QR one-time token for automatic verification.
        pin_or_token: Option<String>,
    },
    PairResponse {
        accepted: bool,
        device_id: String,
        device_name: String,
        os: DeviceOs,
        listen_port: u16,
        reason: Option<String>,
    },
    DeviceRenamed {
        device_id: String,
        new_name: String,
    },
    Unpair {
        device_id: String,
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum UniversalSyncMessage {
    SyncRequest {
        known_item_ids: Vec<String>,
        known_tombstone_ids: Vec<String>,
    },
    SyncSnapshot {
        items: Vec<UniversalDropItem>,
        tombstones: Vec<UniversalTombstone>,
    },
    ItemAdded {
        item: UniversalDropItem,
    },
    ItemHashUpdated {
        item_id: String,
        blake3: String,
    },
    ItemDeleted {
        tombstone: UniversalTombstone,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalPullRequest {
    pub item_id: String,
    /// Index into `item.files` (0 for single-file items).
    pub file_index: usize,
    /// Byte offset to resume from (must be verified chunk boundary or 0).
    pub offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UniversalPullResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub rel_path: String,
    pub total_size: u64,
    pub start_offset: u64,
    pub file_blake3: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PrivateControlMessage {
    Offer {
        transfer_id: String,
        sender_id: String,
        sender_name: String,
        sender_os: DeviceOs,
        kind: DropContentKind,
        title: String,
        mime_type: String,
        total_size: u64,
        file_count: u32,
        files: Vec<ManifestFileEntry>,
        /// For pure text/clipboard private drops, sent directly on the isolated private channel.
        text_content: Option<String>,
        created_at: i64,
    },
    OfferResponse {
        transfer_id: String,
        accepted: bool,
        reason: Option<String>,
        /// Resume byte offsets per file index (file_index -> offset).
        resume_offsets: Vec<u64>,
    },
    ProgressReport {
        transfer_id: String,
        bytes_received: u64,
        files_completed: u32,
        speed_bps: u64,
    },
    Completed {
        transfer_id: String,
        blake3_verified: bool,
        blake3_hash: Option<String>,
    },
    Cancel {
        transfer_id: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateDataHeader {
    pub transfer_id: String,
    pub file_index: usize,
    pub rel_path: String,
    pub total_size: u64,
    pub start_offset: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateDataFooter {
    pub transfer_id: String,
    pub file_index: usize,
    pub bytes_sent: u64,
    pub file_blake3: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivateDataAck {
    pub ok: bool,
    pub verified: bool,
    pub bytes_received: u64,
    pub error: Option<String>,
}

/// Write a length-prefixed JSON frame `[u32 BE length][json bytes]`.
pub async fn write_json_frame<W, T>(writer: &mut W, msg: &T) -> Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload = serde_json::to_vec(msg)?;
    if payload.len() > MAX_FRAME_LEN {
        return Err(RaktaktoError::Transport(format!(
            "frame size {} exceeds limit {}",
            payload.len(),
            MAX_FRAME_LEN
        )));
    }
    writer.write_u32(payload.len() as u32).await?;
    writer.write_all(&payload).await?;
    Ok(())
}

/// Read a length-prefixed JSON frame `[u32 BE length][json bytes]`.
pub async fn read_json_frame<R, T>(reader: &mut R) -> Result<T>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let len = reader.read_u32().await? as usize;
    if len > MAX_FRAME_LEN {
        return Err(RaktaktoError::Transport(format!(
            "incoming frame size {} exceeds limit {}",
            len, MAX_FRAME_LEN
        )));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let val = serde_json::from_slice(&buf)?;
    Ok(val)
}

/// Chunk wire header for streaming file transfers:
/// `[u32 BE chunk_len (0 == EOF)][32-byte BLAKE3 chunk digest][chunk_bytes]`
pub async fn write_chunk<W: AsyncWrite + Unpin>(writer: &mut W, data: &[u8]) -> Result<()> {
    let hash = blake3::hash(data);
    writer.write_u32(data.len() as u32).await?;
    writer.write_all(hash.as_bytes()).await?;
    writer.write_all(data).await?;
    Ok(())
}

/// Write EOF chunk marker (`chunk_len = 0`).
pub async fn write_chunk_eof<W: AsyncWrite + Unpin>(writer: &mut W) -> Result<()> {
    writer.write_u32(0u32).await?;
    Ok(())
}

/// Read and verify one chunk into `buf`. Returns `Ok(0)` on EOF.
pub async fn read_verified_chunk<R: AsyncRead + Unpin>(
    reader: &mut R,
    buf: &mut Vec<u8>,
) -> Result<usize> {
    let len = reader.read_u32().await? as usize;
    if len == 0 {
        return Ok(0);
    }
    if len > 4 * 1024 * 1024 {
        return Err(RaktaktoError::Transfer(format!(
            "chunk size {len} exceeds 4 MiB safety limit"
        )));
    }
    let mut expected_hash = [0u8; 32];
    reader.read_exact(&mut expected_hash).await?;

    if buf.len() < len {
        buf.resize(len, 0);
    }
    reader.read_exact(&mut buf[..len]).await?;

    let actual_hash = blake3::hash(&buf[..len]);
    if actual_hash.as_bytes() != &expected_hash {
        return Err(RaktaktoError::IntegrityMismatch {
            expected: hex::encode(expected_hash),
            actual: actual_hash.to_hex().to_string(),
        });
    }
    Ok(len)
}
