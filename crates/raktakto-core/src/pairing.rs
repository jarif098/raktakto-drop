use crate::error::{RaktaktoError, Result};
use qrcode::render::svg;
use qrcode::QrCode;
use rand::Rng;
use std::collections::HashMap;
use std::sync::Mutex;
use url::Url;

#[derive(Debug, Clone)]
pub struct ParsedPairingUri {
    pub ip: String,
    pub port: u16,
    pub device_id: String,
    pub fingerprint: String,
    pub token: String,
    pub name: Option<String>,
}

/// Manages local 6-digit visual pairing PIN and QR one-time pairing token.
pub struct PairingManager {
    state: Mutex<PairingSecrets>,
}

struct PairingSecrets {
    pin: String,
    qr_token: String,
}

impl PairingManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(PairingSecrets {
                pin: generate_6digit_pin(),
                qr_token: generate_qr_token(),
            }),
        }
    }

    pub fn current_pin(&self) -> String {
        self.state.lock().unwrap().pin.clone()
    }

    pub fn current_qr_token(&self) -> String {
        self.state.lock().unwrap().qr_token.clone()
    }

    pub fn rotate(&self) -> (String, String) {
        let mut guard = self.state.lock().unwrap();
        guard.pin = generate_6digit_pin();
        guard.qr_token = generate_qr_token();
        (guard.pin.clone(), guard.qr_token.clone())
    }

    /// Constant-time-style check against either the current 6-digit PIN or QR token.
    pub fn verify_secret(&self, candidate: &str) -> bool {
        let cleaned = candidate.trim();
        if cleaned.is_empty() {
            return false;
        }
        let guard = self.state.lock().unwrap();
        constant_time_eq(cleaned.as_bytes(), guard.pin.as_bytes())
            || constant_time_eq(cleaned.as_bytes(), guard.qr_token.as_bytes())
    }

    pub fn build_pairing_uri(
        &self,
        ip: &str,
        port: u16,
        device_id: &str,
        fingerprint: &str,
        name: &str,
    ) -> String {
        let token = self.current_qr_token();
        let mut url = Url::parse("raktakto://pair").expect("valid static scheme");
        url.query_pairs_mut()
            .append_pair("ip", ip)
            .append_pair("port", &port.to_string())
            .append_pair("id", device_id)
            .append_pair("fp", fingerprint)
            .append_pair("token", &token)
            .append_pair("name", name);
        url.to_string()
    }

    pub fn render_qr_svg(uri: &str) -> String {
        match QrCode::new(uri.as_bytes()) {
            Ok(code) => code
                .render::<svg::Color<'_>>()
                .min_dimensions(220, 220)
                .quiet_zone(true)
                .dark_color(svg::Color("#09090B"))
                .light_color(svg::Color("#FFFFFF"))
                .build(),
            Err(_) => String::new(),
        }
    }
}

pub fn parse_pairing_uri(raw: &str) -> Result<ParsedPairingUri> {
    let url = Url::parse(raw.trim())
        .map_err(|e| RaktaktoError::Pairing(format!("invalid pairing URI: {e}")))?;
    if url.scheme() != "raktakto" {
        return Err(RaktaktoError::Pairing(
            "URI scheme must be raktakto://".to_string(),
        ));
    }
    let map: HashMap<String, String> = url.query_pairs().into_owned().collect();
    let ip = map
        .get("ip")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RaktaktoError::Pairing("missing ip in pairing URI".to_string()))?;
    let port: u16 = map
        .get("port")
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| RaktaktoError::Pairing("missing/invalid port in pairing URI".to_string()))?;
    let device_id = map
        .get("id")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RaktaktoError::Pairing("missing device id in pairing URI".to_string()))?;
    let fingerprint = map
        .get("fp")
        .cloned()
        .filter(|s| s.len() == 64)
        .ok_or_else(|| RaktaktoError::Pairing("missing/invalid fingerprint in pairing URI".to_string()))?;
    let token = map
        .get("token")
        .cloned()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| RaktaktoError::Pairing("missing token in pairing URI".to_string()))?;

    Ok(ParsedPairingUri {
        ip,
        port,
        device_id,
        fingerprint,
        token,
        name: map.get("name").cloned(),
    })
}

/// Deterministic 6-digit verification code computed symmetrically from two certificate fingerprints,
/// so both users see the exact same 6 digits during interactive pairing.
pub fn derive_verification_code(fp_a: &str, fp_b: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"raktakto-pair-sas-v1:");
    if fp_a <= fp_b {
        hasher.update(fp_a.as_bytes());
        hasher.update(b":");
        hasher.update(fp_b.as_bytes());
    } else {
        hasher.update(fp_b.as_bytes());
        hasher.update(b":");
        hasher.update(fp_a.as_bytes());
    }
    let digest = hasher.finalize();
    let bytes = digest.as_bytes();
    let num = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000;
    format!("{num:06}")
}

fn generate_6digit_pin() -> String {
    let mut rng = rand::thread_rng();
    let n: u32 = rng.gen_range(0..1_000_000);
    format!("{n:06}")
}

fn generate_qr_token() -> String {
    let mut rng = rand::thread_rng();
    let mut bytes = [0u8; 16];
    rng.fill(&mut bytes);
    hex::encode(bytes)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
