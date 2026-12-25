use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_QUIC_PORT: u16 = 47821;
pub const DEFAULT_BEACON_PORT: u16 = 47822;
pub const ALPN_PROTOCOL: &[u8] = b"raktakto-drop/1";
pub const MDNS_SERVICE_TYPE: &str = "_raktakto-drop._udp.local.";
/// 1 MiB chunk size — optimal balance between Gigabit/Wi-Fi 6 LAN throughput and ultra-low RAM.
pub const TRANSFER_CHUNK_SIZE: usize = 1024 * 1024;
/// Maximum inline text payload stored directly in Universal Drop metadata (256 KiB).
pub const MAX_INLINE_TEXT_BYTES: usize = 256 * 1024;
/// Maximum inline thumbnail size in bytes (48 KiB base64-encoded WebP/JPEG).
pub const MAX_THUMBNAIL_BYTES: usize = 48 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceOs {
    Windows,
    Linux,
    Macos,
    Android,
    Ios,
    Unknown,
}

impl DeviceOs {
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "macos")]
        {
            Self::Macos
        }
        #[cfg(target_os = "android")]
        {
            Self::Android
        }
        #[cfg(target_os = "ios")]
        {
            Self::Ios
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "linux",
            target_os = "macos",
            target_os = "android",
            target_os = "ios"
        )))]
        {
            Self::Unknown
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Android => "android",
            Self::Ios => "ios",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "windows" | "win" => Self::Windows,
            "linux" => Self::Linux,
            "macos" | "darwin" | "osx" => Self::Macos,
            "android" => Self::Android,
            "ios" => Self::Ios,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IncomingPolicy {
    /// Always prompt the user before receiving a Private Drop.
    AlwaysAsk,
    /// Automatically accept Private Drops from trusted devices.
    AutoAcceptTrusted,
    /// Automatically accept small Private Drops (up to threshold MB) from trusted devices; ask for larger ones.
    AutoAcceptBelowThreshold,
    /// Reject all incoming Private Drop offers.
    RejectAll,
}

impl Default for IncomingPolicy {
    fn default() -> Self {
        Self::AlwaysAsk
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub device_name: String,
    pub download_dir: PathBuf,
    pub incoming_policy: IncomingPolicy,
    pub auto_accept_threshold_mb: u64,
    pub auto_download_small_images: bool,
    pub enable_mdns: bool,
    pub enable_udp_beacon: bool,
    pub listen_port: u16,
}

impl AppSettings {
    pub fn default_with_paths(data_dir: &PathBuf, download_dir: Option<PathBuf>) -> Self {
        let default_name = hostname::get()
            .ok()
            .and_then(|s| s.into_string().ok())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Raktakto-{}", DeviceOs::current().as_str()));

        let dl = download_dir
            .or_else(|| dirs::download_dir().map(|d| d.join("Raktakto Drop")))
            .unwrap_or_else(|| data_dir.join("downloads"));

        Self {
            device_name: default_name,
            download_dir: dl,
            incoming_policy: IncomingPolicy::AlwaysAsk,
            auto_accept_threshold_mb: 50,
            auto_download_small_images: false,
            enable_mdns: true,
            enable_udp_beacon: true,
            listen_port: DEFAULT_QUIC_PORT,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub data_dir: PathBuf,
    pub download_dir: Option<PathBuf>,
    pub device_name_override: Option<String>,
    pub os_override: Option<DeviceOs>,
    pub listen_port: Option<u16>,
    pub beacon_port: u16,
    pub enable_discovery: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("raktakto-drop");
        Self {
            data_dir,
            download_dir: None,
            device_name_override: None,
            os_override: None,
            listen_port: None,
            beacon_port: DEFAULT_BEACON_PORT,
            enable_discovery: true,
        }
    }
}
