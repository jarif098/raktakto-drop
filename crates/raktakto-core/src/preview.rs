use crate::config::{MAX_THUMBNAIL_BYTES, TRANSFER_CHUNK_SIZE};
use crate::error::{RaktaktoError, Result};
use crate::models::{DropContentKind, ManifestFileEntry};
use base64::Engine;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

/// Classify content kind from file path / extension / MIME without restricting any extension.
pub fn classify_path(path: &Path) -> (DropContentKind, String) {
    if path.is_dir() {
        return (DropContentKind::Folder, "inode/directory".to_string());
    }

    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let kind = if mime.starts_with("image/") {
        DropContentKind::Image
    } else if mime.starts_with("video/") {
        DropContentKind::Video
    } else if mime.starts_with("audio/") {
        DropContentKind::Audio
    } else if ext == "pdf" || mime == "application/pdf" {
        DropContentKind::Pdf
    } else if matches!(
        ext.as_str(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz"
    ) {
        DropContentKind::Archive
    } else if matches!(
        ext.as_str(),
        "rs" | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "java"
            | "kt"
            | "swift"
            | "go"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "xml"
            | "html"
            | "css"
            | "sh"
            | "ps1"
            | "sql"
    ) {
        DropContentKind::Code
    } else if matches!(
        ext.as_str(),
        "exe" | "msi" | "apk" | "aab" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "bin" | "elf"
    ) {
        DropContentKind::Executable
    } else if matches!(
        ext.as_str(),
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "rtf" | "md" | "txt" | "csv" | "epub"
    ) || mime.starts_with("text/")
    {
        DropContentKind::Document
    } else {
        DropContentKind::Binary
    };

    (kind, mime)
}

pub fn classify_text(text: &str) -> (DropContentKind, String) {
    let trimmed = text.trim();
    if !trimmed.contains(char::is_whitespace)
        && (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
    {
        (DropContentKind::Url, "text/uri-list".to_string())
    } else {
        (DropContentKind::Text, "text/plain; charset=utf-8".to_string())
    }
}

/// Generate a tiny inline JPEG thumbnail data URI for local image files (<= 320px, <= 48 KiB).
/// Skips gigantic raw images (> 64 MiB) to keep memory footprint tiny.
pub fn generate_image_thumbnail(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > 64 * 1024 * 1024 {
        return None;
    }

    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let thumb = img.thumbnail(320, 320);
    let rgb = thumb.to_rgb8();

    let mut out = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 76);
    encoder.encode_image(&rgb).ok()?;

    let bytes = out.into_inner();
    if bytes.len() > MAX_THUMBNAIL_BYTES {
        return None;
    }

    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:image/jpeg;base64,{b64}"))
}

/// Streaming BLAKE3 hash computation using a fixed 1 MiB stack/heap buffer (supports 100GB+ files).
pub async fn hash_file_streaming(path: PathBuf) -> Result<String> {
    tokio::task::spawn_blocking(move || -> Result<String> {
        use std::io::Read;
        let mut file = std::fs::File::open(&path)?;
        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; TRANSFER_CHUNK_SIZE];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().to_hex().to_string())
    })
    .await
    .map_err(|e| RaktaktoError::Transfer(format!("hash task failed: {e}")))?
}

/// Build a file manifest + source path mapping for one or multiple dropped files/folders.
/// Never copies files or creates temp ZIPs; walks directories lazily and rejects symlinks escaping root.
pub fn build_manifest_for_paths(
    paths: &[PathBuf],
) -> Result<(
    String,
    DropContentKind,
    String,
    Vec<ManifestFileEntry>,
    Vec<PathBuf>,
    u64,
)> {
    if paths.is_empty() {
        return Err(RaktaktoError::InvalidInput("no paths provided".to_string()));
    }

    let mut entries = Vec::new();
    let mut source_paths = Vec::new();
    let mut total_size: u64 = 0;

    if paths.len() == 1 {
        let root = &paths[0];
        if !root.exists() {
            return Err(RaktaktoError::InvalidInput(format!(
                "path does not exist: {}",
                root.display()
            )));
        }
        let name = root
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("drop")
            .to_string();

        if root.is_dir() {
            collect_directory(root, &name, &mut entries, &mut source_paths, &mut total_size)?;
            return Ok((
                name,
                DropContentKind::Folder,
                "inode/directory".to_string(),
                entries,
                source_paths,
                total_size,
            ));
        } else {
            let meta = std::fs::metadata(root)?;
            let (kind, mime) = classify_path(root);
            total_size = meta.len();
            entries.push(ManifestFileEntry {
                rel_path: sanitize_rel_path(&name)?,
                size: total_size,
                mime_type: mime.clone(),
                blake3: None,
            });
            source_paths.push(root.clone());
            return Ok((name, kind, mime, entries, source_paths, total_size));
        }
    }

    // Multiple files / folders dropped together
    for p in paths {
        if !p.exists() {
            return Err(RaktaktoError::InvalidInput(format!(
                "path does not exist: {}",
                p.display()
            )));
        }
        let base_name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("item")
            .to_string();

        if p.is_dir() {
            collect_directory(p, &base_name, &mut entries, &mut source_paths, &mut total_size)?;
        } else {
            let meta = std::fs::metadata(p)?;
            let (_, mime) = classify_path(p);
            total_size = total_size.saturating_add(meta.len());
            entries.push(ManifestFileEntry {
                rel_path: sanitize_rel_path(&base_name)?,
                size: meta.len(),
                mime_type: mime,
                blake3: None,
            });
            source_paths.push(p.clone());
        }
    }

    let first_name = paths[0]
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("files");
    let title = format!("{first_name} + {} more", paths.len() - 1);

    Ok((
        title,
        DropContentKind::MultiFile,
        "application/octet-stream".to_string(),
        entries,
        source_paths,
        total_size,
    ))
}

fn collect_directory(
    root: &Path,
    prefix: &str,
    entries: &mut Vec<ManifestFileEntry>,
    source_paths: &mut Vec<PathBuf>,
    total_size: &mut u64,
) -> Result<()> {
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.map_err(|e| RaktaktoError::Io(std::io::Error::other(e.to_string())))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .map_err(|e| RaktaktoError::InvalidInput(e.to_string()))?;
        let rel_posix = format!(
            "{}/{}",
            prefix,
            rel.to_string_lossy().replace('\\', "/")
        );
        let safe_rel = sanitize_rel_path(&rel_posix)?;
        let meta = entry
            .metadata()
            .map_err(|e| RaktaktoError::Io(std::io::Error::other(e.to_string())))?;
        let (_, mime) = classify_path(entry.path());
        *total_size = total_size.saturating_add(meta.len());
        entries.push(ManifestFileEntry {
            rel_path: safe_rel,
            size: meta.len(),
            mime_type: mime,
            blake3: None,
        });
        source_paths.push(entry.path().to_path_buf());
    }
    Ok(())
}

/// Strictly validate and sanitize a relative path so malicious peers cannot traverse outside `download_dir`.
pub fn sanitize_rel_path(raw: &str) -> Result<String> {
    let normalized = raw.replace('\\', "/");
    let mut parts = Vec::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(os_str) => {
                let s = os_str.to_string_lossy();
                let cleaned: String = s
                    .chars()
                    .map(|c| {
                        if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control() {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                if !cleaned.is_empty() && cleaned != "." && cleaned != ".." {
                    parts.push(cleaned);
                }
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(RaktaktoError::InvalidInput(format!(
                    "disallowed path component in '{raw}'"
                )));
            }
            Component::CurDir => {}
        }
    }
    if parts.is_empty() {
        return Err(RaktaktoError::InvalidInput(
            "empty relative path".to_string(),
        ));
    }
    Ok(parts.join("/"))
}

/// Resolve a safe, collision-free destination path inside `base_dir`.
pub fn resolve_unique_dest(base_dir: &Path, safe_rel_path: &str) -> Result<PathBuf> {
    let safe = sanitize_rel_path(safe_rel_path)?;
    let target = base_dir.join(Path::new(&safe));
    if !target.exists() {
        return Ok(target);
    }
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let ext = target
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let parent = target.parent().unwrap_or(base_dir);
    for idx in 1..10_000 {
        let candidate = parent.join(format!("{stem} ({idx}){ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Ok(parent.join(format!("{stem}_{}{ext}", uuid::Uuid::new_v4())))
}

/// Probe the OS routing table via an unconnected-wire UDP socket to obtain the primary LAN IPv4.
/// Works reliably even on Android 11+ where SELinux restricts `getifaddrs()` netlink enumeration.
pub fn probe_primary_lan_ipv4() -> Option<std::net::Ipv4Addr> {
    for target in ["192.168.1.1:80", "10.0.0.1:80", "1.1.1.1:80"] {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(std::net::SocketAddr::V4(v4)) = sock.local_addr() {
                    let ip = *v4.ip();
                    if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local() {
                        return Some(ip);
                    }
                }
            }
        }
    }
    None
}

/// Enumerate active non-loopback local IPv4 addresses on this machine (preferring RFC1918 LAN subnets).
pub fn get_local_lan_ips() -> Vec<String> {
    let mut private_ips = Vec::new();
    let mut other_ips = Vec::new();

    if let Some(primary) = probe_primary_lan_ipv4() {
        private_ips.push(primary.to_string());
    }

    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if iface.is_loopback() {
                continue;
            }
            if let std::net::IpAddr::V4(v4) = iface.ip() {
                if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() {
                    continue;
                }
                let octets = v4.octets();
                let is_rfc1918 = octets[0] == 192 && octets[1] == 168
                    || octets[0] == 10
                    || (octets[0] == 172 && (16..=31).contains(&octets[1]));
                let s = v4.to_string();
                if is_rfc1918 {
                    if !private_ips.contains(&s) {
                        private_ips.push(s);
                    }
                } else if !other_ips.contains(&s) {
                    other_ips.push(s);
                }
            }
        }
    }

    private_ips.extend(other_ips);
    if private_ips.is_empty() {
        private_ips.push("127.0.0.1".to_string());
    }
    private_ips
}
