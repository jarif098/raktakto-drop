use crate::config::{AppSettings, DeviceOs};
use crate::error::Result;
use crate::identity::format_short_fingerprint;
use crate::models::{
    ConnectionStatus, DeviceInfo, DropChannel, DropContentKind, HistoryEntry, ManifestFileEntry,
    TransferDirection, TransferStatus, UniversalDropItem, UniversalTombstone,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

/// Thread-safe SQLite store (WAL mode) keeping metadata, trusted devices, Universal feed,
/// isolated transfer history, and chunk resume checkpoints.
pub struct Storage {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone)]
pub struct ResumeCheckpoint {
    pub transfer_key: String,
    pub part_path: String,
    pub verified_offset: u64,
    pub total_size: u64,
    pub updated_at: i64,
}

impl Storage {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trusted_devices (
                device_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                os TEXT NOT NULL,
                fingerprint TEXT NOT NULL UNIQUE,
                last_address TEXT,
                last_port INTEGER NOT NULL DEFAULT 47821,
                trusted_at INTEGER NOT NULL,
                last_seen INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS universal_items (
                id TEXT PRIMARY KEY,
                sender_id TEXT NOT NULL,
                sender_name TEXT NOT NULL,
                sender_os TEXT NOT NULL,
                kind TEXT NOT NULL,
                title TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                total_size INTEGER NOT NULL,
                file_count INTEGER NOT NULL,
                files_json TEXT NOT NULL,
                text_content TEXT,
                thumbnail_data_uri TEXT,
                blake3 TEXT,
                created_at INTEGER NOT NULL,
                local_path TEXT,
                available_locally INTEGER NOT NULL DEFAULT 0,
                is_local_origin INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_universal_created_at ON universal_items(created_at DESC);

            CREATE TABLE IF NOT EXISTS universal_tombstones (
                item_id TEXT PRIMARY KEY,
                deleted_by TEXT NOT NULL,
                deleted_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS transfer_history (
                id TEXT PRIMARY KEY,
                channel TEXT NOT NULL,
                direction TEXT NOT NULL,
                peer_id TEXT NOT NULL,
                peer_name TEXT NOT NULL,
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                total_bytes INTEGER NOT NULL,
                status TEXT NOT NULL,
                blake3_hash TEXT,
                blake3_verified INTEGER NOT NULL DEFAULT 0,
                local_path TEXT,
                text_content TEXT,
                error TEXT,
                avg_speed_bps INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                completed_at INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_history_created_at ON transfer_history(created_at DESC);
            CREATE INDEX IF NOT EXISTS idx_history_channel ON transfer_history(channel);

            CREATE TABLE IF NOT EXISTS resume_state (
                transfer_key TEXT PRIMARY KEY,
                part_path TEXT NOT NULL,
                verified_offset INTEGER NOT NULL,
                total_size INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            "#,
        )?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    // ---- Settings ----

    pub fn load_settings(&self, default_settings: &AppSettings) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(json) = val {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&json) {
                return Ok(parsed);
            }
        }
        Ok(default_settings.clone())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    // ---- Trusted Devices ----

    pub fn upsert_trusted_device(
        &self,
        device_id: &str,
        name: &str,
        os: DeviceOs,
        fingerprint: &str,
        last_address: Option<&str>,
        last_port: u16,
    ) -> Result<()> {
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trusted_devices (device_id, name, os, fingerprint, last_address, last_port, trusted_at, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
             ON CONFLICT(device_id) DO UPDATE SET
               name = excluded.name,
               os = excluded.os,
               fingerprint = excluded.fingerprint,
               last_address = COALESCE(excluded.last_address, trusted_devices.last_address),
               last_port = excluded.last_port,
               last_seen = excluded.last_seen",
            params![device_id, name, os.as_str(), fingerprint, last_address, last_port as i64, now],
        )?;
        Ok(())
    }

    pub fn remove_trusted_device(&self, device_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "DELETE FROM trusted_devices WHERE device_id = ?1",
            params![device_id],
        )?;
        Ok(n > 0)
    }

    pub fn is_fingerprint_trusted(&self, fingerprint: &str) -> Result<Option<DeviceInfo>> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT device_id, name, os, fingerprint, last_address, last_port, last_seen
                 FROM trusted_devices WHERE fingerprint = ?1",
                params![fingerprint],
                |r| {
                    let fp: String = r.get(3)?;
                    let addr: Option<String> = r.get(4)?;
                    Ok(DeviceInfo {
                        device_id: r.get(0)?,
                        name: r.get(1)?,
                        os: DeviceOs::from_str_loose(&r.get::<_, String>(2)?),
                        short_fingerprint: format_short_fingerprint(&fp),
                        fingerprint: fp,
                        addresses: addr.into_iter().collect(),
                        port: r.get::<_, i64>(5)? as u16,
                        status: ConnectionStatus::Offline,
                        trusted: true,
                        last_seen: r.get(6)?,
                        rtt_ms: None,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_trusted_devices(&self) -> Result<Vec<DeviceInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT device_id, name, os, fingerprint, last_address, last_port, last_seen
             FROM trusted_devices ORDER BY last_seen DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let fp: String = r.get(3)?;
            let addr: Option<String> = r.get(4)?;
            Ok(DeviceInfo {
                device_id: r.get(0)?,
                name: r.get(1)?,
                os: DeviceOs::from_str_loose(&r.get::<_, String>(2)?),
                short_fingerprint: format_short_fingerprint(&fp),
                fingerprint: fp,
                addresses: addr.into_iter().collect(),
                port: r.get::<_, i64>(5)? as u16,
                status: ConnectionStatus::Offline,
                trusted: true,
                last_seen: r.get(6)?,
                rtt_ms: None,
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    // ---- Universal Drop Feed (strictly separate from Private Drop) ----

    /// Insert item if not already present and not tombstoned. Returns `true` if newly inserted.
    pub fn insert_universal_item(&self, item: &UniversalDropItem) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let tombstoned: Option<String> = conn
            .query_row(
                "SELECT item_id FROM universal_tombstones WHERE item_id = ?1",
                params![&item.id],
                |r| r.get(0),
            )
            .optional()?;
        if tombstoned.is_some() {
            return Ok(false);
        }

        let files_json = serde_json::to_string(&item.files)?;
        let kind_str = serde_json::to_string(&item.kind)?;
        let changed = conn.execute(
            "INSERT OR IGNORE INTO universal_items (
                id, sender_id, sender_name, sender_os, kind, title, mime_type,
                total_size, file_count, files_json, text_content, thumbnail_data_uri,
                blake3, created_at, local_path, available_locally, is_local_origin
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                item.id,
                item.sender_id,
                item.sender_name,
                item.sender_os.as_str(),
                kind_str,
                item.title,
                item.mime_type,
                item.total_size as i64,
                item.file_count as i64,
                files_json,
                item.text_content,
                item.thumbnail_data_uri,
                item.blake3,
                item.created_at,
                item.local_path,
                if item.available_locally { 1 } else { 0 },
                if item.is_local_origin { 1 } else { 0 },
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn mark_universal_item_downloaded(
        &self,
        item_id: &str,
        local_path: &str,
        blake3: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE universal_items
             SET local_path = ?2, available_locally = 1, blake3 = COALESCE(?3, blake3)
             WHERE id = ?1",
            params![item_id, local_path, blake3],
        )?;
        Ok(())
    }

    pub fn update_universal_item_blake3(&self, item_id: &str, blake3: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE universal_items SET blake3 = ?2 WHERE id = ?1",
            params![item_id, blake3],
        )?;
        Ok(())
    }

    pub fn get_universal_item(&self, item_id: &str) -> Result<Option<UniversalDropItem>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, sender_id, sender_name, sender_os, kind, title, mime_type,
                    total_size, file_count, files_json, text_content, thumbnail_data_uri,
                    blake3, created_at, local_path, available_locally, is_local_origin
             FROM universal_items WHERE id = ?1",
            params![item_id],
            Self::row_to_universal_item,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_universal_items(&self, limit: usize) -> Result<Vec<UniversalDropItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, sender_id, sender_name, sender_os, kind, title, mime_type,
                    total_size, file_count, files_json, text_content, thumbnail_data_uri,
                    blake3, created_at, local_path, available_locally, is_local_origin
             FROM universal_items ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], Self::row_to_universal_item)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_universal_item_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id FROM universal_items")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn delete_universal_item(&self, tombstone: &UniversalTombstone) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO universal_tombstones (item_id, deleted_by, deleted_at)
             VALUES (?1, ?2, ?3)",
            params![tombstone.item_id, tombstone.deleted_by, tombstone.deleted_at],
        )?;
        let removed = conn.execute(
            "DELETE FROM universal_items WHERE id = ?1",
            params![tombstone.item_id],
        )?;
        Ok(removed > 0)
    }

    pub fn list_universal_tombstones(&self) -> Result<Vec<UniversalTombstone>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT item_id, deleted_by, deleted_at FROM universal_tombstones ORDER BY deleted_at DESC LIMIT 2000",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(UniversalTombstone {
                item_id: r.get(0)?,
                deleted_by: r.get(1)?,
                deleted_at: r.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_universal_feed(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM universal_items", [])?;
        Ok(())
    }

    fn row_to_universal_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<UniversalDropItem> {
        let kind_str: String = r.get(4)?;
        let kind: DropContentKind =
            serde_json::from_str(&kind_str).unwrap_or(DropContentKind::Binary);
        let files_json: String = r.get(9)?;
        let files: Vec<ManifestFileEntry> = serde_json::from_str(&files_json).unwrap_or_default();
        Ok(UniversalDropItem {
            id: r.get(0)?,
            sender_id: r.get(1)?,
            sender_name: r.get(2)?,
            sender_os: DeviceOs::from_str_loose(&r.get::<_, String>(3)?),
            kind,
            title: r.get(5)?,
            mime_type: r.get(6)?,
            total_size: r.get::<_, i64>(7)? as u64,
            file_count: r.get::<_, i64>(8)? as u32,
            files,
            text_content: r.get(10)?,
            thumbnail_data_uri: r.get(11)?,
            blake3: r.get(12)?,
            created_at: r.get(13)?,
            local_path: r.get(14)?,
            available_locally: r.get::<_, i64>(15)? != 0,
            is_local_origin: r.get::<_, i64>(16)? != 0,
        })
    }

    // ---- Transfer History (Universal + Private) ----

    pub fn upsert_history(&self, entry: &HistoryEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let channel = serde_json::to_string(&entry.channel)?;
        let direction = serde_json::to_string(&entry.direction)?;
        let kind = serde_json::to_string(&entry.kind)?;
        let status = serde_json::to_string(&entry.status)?;
        conn.execute(
            "INSERT INTO transfer_history (
                id, channel, direction, peer_id, peer_name, title, kind, total_bytes,
                status, blake3_hash, blake3_verified, local_path, text_content, error,
                avg_speed_bps, created_at, completed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                status = excluded.status,
                blake3_hash = COALESCE(excluded.blake3_hash, transfer_history.blake3_hash),
                blake3_verified = excluded.blake3_verified,
                local_path = COALESCE(excluded.local_path, transfer_history.local_path),
                error = excluded.error,
                avg_speed_bps = excluded.avg_speed_bps,
                completed_at = excluded.completed_at",
            params![
                entry.id,
                channel,
                direction,
                entry.peer_id,
                entry.peer_name,
                entry.title,
                kind,
                entry.total_bytes as i64,
                status,
                entry.blake3_hash,
                if entry.blake3_verified { 1 } else { 0 },
                entry.local_path,
                entry.text_content,
                entry.error,
                entry.avg_speed_bps as i64,
                entry.created_at,
                entry.completed_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_history(
        &self,
        channel_filter: Option<DropChannel>,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        if let Some(ch) = channel_filter {
            let ch_json = serde_json::to_string(&ch)?;
            let mut stmt = conn.prepare(
                "SELECT id, channel, direction, peer_id, peer_name, title, kind, total_bytes,
                        status, blake3_hash, blake3_verified, local_path, text_content, error,
                        avg_speed_bps, created_at, completed_at
                 FROM transfer_history WHERE channel = ?1 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![ch_json, limit as i64], Self::row_to_history)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, channel, direction, peer_id, peer_name, title, kind, total_bytes,
                        status, blake3_hash, blake3_verified, local_path, text_content, error,
                        avg_speed_bps, created_at, completed_at
                 FROM transfer_history ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], Self::row_to_history)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn clear_history(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transfer_history", [])?;
        Ok(())
    }

    fn row_to_history(r: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
        let ch: String = r.get(1)?;
        let dir: String = r.get(2)?;
        let kind: String = r.get(6)?;
        let status: String = r.get(8)?;
        Ok(HistoryEntry {
            id: r.get(0)?,
            channel: serde_json::from_str(&ch).unwrap_or(DropChannel::Universal),
            direction: serde_json::from_str(&dir).unwrap_or(TransferDirection::Receive),
            peer_id: r.get(3)?,
            peer_name: r.get(4)?,
            title: r.get(5)?,
            kind: serde_json::from_str(&kind).unwrap_or(DropContentKind::Binary),
            total_bytes: r.get::<_, i64>(7)? as u64,
            status: serde_json::from_str(&status).unwrap_or(TransferStatus::Completed),
            blake3_hash: r.get(9)?,
            blake3_verified: r.get::<_, i64>(10)? != 0,
            local_path: r.get(11)?,
            text_content: r.get(12)?,
            error: r.get(13)?,
            avg_speed_bps: r.get::<_, i64>(14)? as u64,
            created_at: r.get(15)?,
            completed_at: r.get(16)?,
        })
    }

    // ---- Chunk-Aligned Resume State (for 100GB+ interrupted transfers) ----

    pub fn save_resume_checkpoint(&self, cp: &ResumeCheckpoint) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO resume_state (transfer_key, part_path, verified_offset, total_size, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(transfer_key) DO UPDATE SET
               part_path = excluded.part_path,
               verified_offset = excluded.verified_offset,
               total_size = excluded.total_size,
               updated_at = excluded.updated_at",
            params![
                cp.transfer_key,
                cp.part_path,
                cp.verified_offset as i64,
                cp.total_size as i64,
                cp.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn load_resume_checkpoint(&self, transfer_key: &str) -> Result<Option<ResumeCheckpoint>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT transfer_key, part_path, verified_offset, total_size, updated_at
             FROM resume_state WHERE transfer_key = ?1",
            params![transfer_key],
            |r| {
                Ok(ResumeCheckpoint {
                    transfer_key: r.get(0)?,
                    part_path: r.get(1)?,
                    verified_offset: r.get::<_, i64>(2)? as u64,
                    total_size: r.get::<_, i64>(3)? as u64,
                    updated_at: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn clear_resume_checkpoint(&self, transfer_key: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM resume_state WHERE transfer_key = ?1",
            params![transfer_key],
        )?;
        Ok(())
    }
}
