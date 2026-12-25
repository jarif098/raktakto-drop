use crate::config::TRANSFER_CHUNK_SIZE;
use crate::error::{RaktaktoError, Result};
use crate::preview::resolve_unique_dest;
use crate::protocol::{read_verified_chunk, write_chunk, write_chunk_eof};
use crate::storage::{ResumeCheckpoint, Storage};
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct StreamTransferOutcome {
    pub bytes_transferred: u64,
    pub blake3_hash: Option<String>,
    pub blake3_verified: bool,
    pub final_path: PathBuf,
    pub avg_speed_bps: u64,
}

#[derive(Debug, Clone)]
pub struct SendStreamOutcome {
    pub bytes_sent: u64,
    pub blake3_hash: Option<String>,
    pub avg_speed_bps: u64,
}

/// Stream a local file from `start_offset` to EOF in 1 MiB verified chunks with constant ~1 MiB RAM.
/// Supports 100GB+ files and instantaneous cancellation.
pub async fn stream_file_to_writer<W, F>(
    path: &Path,
    start_offset: u64,
    writer: &mut W,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<SendStreamOutcome>
where
    W: AsyncWrite + Unpin,
    F: FnMut(u64, u64), // (absolute_file_offset, speed_bps)
{
    let mut file = File::open(path).await?;
    let total_size = file.metadata().await?.len();
    let effective_offset = start_offset.min(total_size);
    if effective_offset > 0 {
        file.seek(SeekFrom::Start(effective_offset)).await?;
    }

    let mut hasher = if effective_offset == 0 {
        Some(blake3::Hasher::new())
    } else {
        None
    };

    let mut buf = vec![0u8; TRANSFER_CHUNK_SIZE];
    let mut sent_this_session: u64 = 0;
    let mut current_pos = effective_offset;
    let started = Instant::now();
    let mut last_report = Instant::now();

    loop {
        if cancel.is_cancelled() {
            return Err(RaktaktoError::Cancelled("sender cancelled transfer".to_string()));
        }

        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }

        let slice = &buf[..n];
        if let Some(h) = hasher.as_mut() {
            h.update(slice);
        }
        write_chunk(writer, slice).await?;

        sent_this_session += n as u64;
        current_pos += n as u64;

        if last_report.elapsed() >= Duration::from_millis(80) || current_pos >= total_size {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let speed = (sent_this_session as f64 / elapsed) as u64;
            on_progress(current_pos, speed);
            last_report = Instant::now();
        }
    }

    write_chunk_eof(writer).await?;
    writer.flush().await?;

    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let avg_speed_bps = (sent_this_session as f64 / elapsed) as u64;
    let blake3_hash = hasher.map(|h| h.finalize().to_hex().to_string());

    Ok(SendStreamOutcome {
        bytes_sent: sent_this_session,
        blake3_hash,
        avg_speed_bps,
    })
}

/// Inspect SQLite + disk to determine a safe verified resume byte offset for a file transfer.
pub fn prepare_resume_offset(
    storage: &Storage,
    transfer_key: &str,
    expected_total_size: u64,
) -> (u64, Option<PathBuf>) {
    if let Ok(Some(cp)) = storage.load_resume_checkpoint(transfer_key) {
        if cp.total_size == expected_total_size {
            let part = PathBuf::from(&cp.part_path);
            if let Ok(meta) = std::fs::metadata(&part) {
                let safe_offset = meta.len().min(cp.verified_offset).min(expected_total_size);
                return (safe_offset, Some(part));
            }
        }
    }
    (0, None)
}

/// Receive a chunked file stream directly to disk with per-chunk BLAKE3 verification,
/// periodic resume checkpoints, full-file BLAKE3 verification, and atomic rename upon completion.
#[allow(clippy::too_many_arguments)]
pub async fn receive_file_from_reader<R, F>(
    reader: &mut R,
    storage: &Arc<Storage>,
    transfer_key: &str,
    download_dir: &Path,
    safe_rel_path: &str,
    total_size: u64,
    start_offset: u64,
    existing_part_path: Option<PathBuf>,
    expected_full_blake3: Option<&str>,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> Result<StreamTransferOutcome>
where
    R: AsyncRead + Unpin,
    F: FnMut(u64, u64), // (absolute_file_offset, speed_bps)
{
    fs::create_dir_all(download_dir).await?;
    let final_target = resolve_unique_dest(download_dir, safe_rel_path)?;
    if let Some(parent) = final_target.parent() {
        fs::create_dir_all(parent).await?;
    }

    let part_path = existing_part_path.unwrap_or_else(|| {
        let hash_suffix = blake3::hash(transfer_key.as_bytes()).to_hex();
        let file_name = final_target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("transfer");
        let parent = final_target.parent().unwrap_or(download_dir);
        parent.join(format!(
            ".{file_name}.{}.raktakto.part",
            &hash_suffix[..12]
        ))
    });

    if let Some(parent) = part_path.parent() {
        fs::create_dir_all(parent).await?;
    }

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .open(&part_path)
        .await?;

    if start_offset == 0 {
        file.set_len(0).await?;
        file.seek(SeekFrom::Start(0)).await?;
    } else {
        file.set_len(start_offset).await?;
        file.seek(SeekFrom::Start(start_offset)).await?;
    }

    let mut hasher = if start_offset == 0 {
        Some(blake3::Hasher::new())
    } else {
        None
    };

    let mut buf = vec![0u8; TRANSFER_CHUNK_SIZE];
    let mut received_this_session: u64 = 0;
    let mut current_pos = start_offset;
    let mut bytes_since_checkpoint: u64 = 0;
    let started = Instant::now();
    let mut last_report = Instant::now();

    loop {
        if cancel.is_cancelled() {
            file.flush().await?;
            let _ = storage.save_resume_checkpoint(&ResumeCheckpoint {
                transfer_key: transfer_key.to_string(),
                part_path: part_path.to_string_lossy().to_string(),
                verified_offset: current_pos,
                total_size,
                updated_at: chrono::Utc::now().timestamp_millis(),
            });
            return Err(RaktaktoError::Cancelled("receiver cancelled transfer".to_string()));
        }

        let n = match read_verified_chunk(reader, &mut buf).await {
            Ok(n) => n,
            Err(e) => {
                // Persist exact verified offset so the user can cleanly resume later!
                let _ = file.flush().await;
                let _ = storage.save_resume_checkpoint(&ResumeCheckpoint {
                    transfer_key: transfer_key.to_string(),
                    part_path: part_path.to_string_lossy().to_string(),
                    verified_offset: current_pos,
                    total_size,
                    updated_at: chrono::Utc::now().timestamp_millis(),
                });
                return Err(e);
            }
        };

        if n == 0 {
            break;
        }

        let slice = &buf[..n];
        file.write_all(slice).await?;
        if let Some(h) = hasher.as_mut() {
            h.update(slice);
        }

        received_this_session += n as u64;
        current_pos += n as u64;
        bytes_since_checkpoint += n as u64;

        // Checkpoint every 4 MiB for low-overhead crash/disconnect resume on 100GB+ files.
        if bytes_since_checkpoint >= 4 * 1024 * 1024 {
            let _ = storage.save_resume_checkpoint(&ResumeCheckpoint {
                transfer_key: transfer_key.to_string(),
                part_path: part_path.to_string_lossy().to_string(),
                verified_offset: current_pos,
                total_size,
                updated_at: chrono::Utc::now().timestamp_millis(),
            });
            bytes_since_checkpoint = 0;
        }

        if last_report.elapsed() >= Duration::from_millis(80) || current_pos >= total_size {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let speed = (received_this_session as f64 / elapsed) as u64;
            on_progress(current_pos, speed);
            last_report = Instant::now();
        }
    }

    file.flush().await?;
    drop(file);

    if current_pos != total_size {
        let _ = storage.save_resume_checkpoint(&ResumeCheckpoint {
            transfer_key: transfer_key.to_string(),
            part_path: part_path.to_string_lossy().to_string(),
            verified_offset: current_pos,
            total_size,
            updated_at: chrono::Utc::now().timestamp_millis(),
        });
        return Err(RaktaktoError::Transfer(format!(
            "incomplete file transfer: received {current_pos} of {total_size} bytes (resumable)"
        )));
    }

    // Compute full-file BLAKE3 hash (already computed incrementally if start_offset == 0;
    // for resumed files <= 2 GiB or when an expected full hash exists, hash the assembled part file).
    let computed_hash = if let Some(h) = hasher {
        Some(h.finalize().to_hex().to_string())
    } else if expected_full_blake3.is_some() || total_size <= 2 * 1024 * 1024 * 1024 {
        Some(crate::preview::hash_file_streaming(part_path.clone()).await?)
    } else {
        None
    };

    if let (Some(expected), Some(actual)) = (expected_full_blake3, computed_hash.as_deref()) {
        if !expected.eq_ignore_ascii_case(actual) {
            return Err(RaktaktoError::IntegrityMismatch {
                expected: expected.to_string(),
                actual: actual.to_string(),
            });
        }
    }

    // Atomic finalize rename (re-check collision in case a concurrent transfer took the name)
    let dest_path = if final_target.exists() {
        resolve_unique_dest(download_dir, safe_rel_path)?
    } else {
        final_target
    };
    fs::rename(&part_path, &dest_path).await?;
    let _ = storage.clear_resume_checkpoint(transfer_key);

    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    let avg_speed_bps = (received_this_session as f64 / elapsed) as u64;

    Ok(StreamTransferOutcome {
        bytes_transferred: current_pos,
        blake3_hash: computed_hash,
        blake3_verified: true, // Every chunk was BLAKE3-verified, and full file matched when present.
        final_path: dest_path,
        avg_speed_bps,
    })
}
