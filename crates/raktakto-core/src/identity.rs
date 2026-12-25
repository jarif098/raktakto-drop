use crate::config::ALPN_PROTOCOL;
use crate::error::{RaktaktoError, Result};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, PKCS_ED25519};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
#[allow(deprecated)]
use rustls::crypto::ring::default_provider;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName as RustlsDn, SignatureScheme};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use uuid::Uuid;

/// Persistent local device cryptographic identity (Ed25519 X.509 certificate + Device UUID).
#[derive(Clone)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub cert_der: Vec<u8>,
    pub key_pkcs8_der: Vec<u8>,
    /// Full 64-char hex BLAKE3 digest of `cert_der`.
    pub fingerprint: String,
    /// Human-readable 16-char grouped fingerprint (e.g., "A1B2-C3D4-E5F6-0718").
    pub short_fingerprint: String,
}

impl DeviceIdentity {
    pub fn load_or_create(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        let id_path = data_dir.join("device_id.txt");
        let cert_path = data_dir.join("identity_cert.der");
        let key_path = data_dir.join("identity_key.der");

        if id_path.exists() && cert_path.exists() && key_path.exists() {
            let device_id = fs::read_to_string(&id_path)?.trim().to_string();
            let cert_der = fs::read(&cert_path)?;
            let key_pkcs8_der = fs::read(&key_path)?;
            if !device_id.is_empty() && !cert_der.is_empty() && !key_pkcs8_der.is_empty() {
                let fingerprint = compute_fingerprint(&cert_der);
                let short_fingerprint = format_short_fingerprint(&fingerprint);
                return Ok(Self {
                    device_id,
                    cert_der,
                    key_pkcs8_der,
                    fingerprint,
                    short_fingerprint,
                });
            }
        }

        let device_id = Uuid::new_v4().to_string();
        let key_pair = KeyPair::generate_for(&PKCS_ED25519)
            .map_err(|e| RaktaktoError::Tls(format!("failed to generate Ed25519 keypair: {e}")))?;

        let mut params = CertificateParams::new(vec![
            format!("{device_id}.raktakto.local"),
            "raktakto.local".to_string(),
            "localhost".to_string(),
        ])
        .map_err(|e| RaktaktoError::Tls(format!("failed to build cert params: {e}")))?;

        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, format!("raktakto-drop:{device_id}"));
        dn.push(DnType::OrganizationName, "Raktakto Drop LAN");
        params.distinguished_name = dn;

        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| RaktaktoError::Tls(format!("failed to self-sign cert: {e}")))?;

        let cert_der = cert.der().to_vec();
        let key_pkcs8_der = key_pair.serialize_der();

        fs::write(&id_path, &device_id)?;
        fs::write(&cert_path, &cert_der)?;
        fs::write(&key_path, &key_pkcs8_der)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
        }

        let fingerprint = compute_fingerprint(&cert_der);
        let short_fingerprint = format_short_fingerprint(&fingerprint);

        Ok(Self {
            device_id,
            cert_der,
            key_pkcs8_der,
            fingerprint,
            short_fingerprint,
        })
    }

    #[allow(deprecated)]
    pub fn build_server_tls_config(&self) -> Result<rustls::ServerConfig> {
        let provider = Arc::new(default_provider());
        let cert_chain = vec![CertificateDer::from(self.cert_der.clone())];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8_der.clone()));

        let client_verifier = Arc::new(RaktaktoMutualCertVerifier::new(provider.clone()));

        let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| RaktaktoError::Tls(format!("server TLS13 config: {e}")))?
            .with_client_cert_verifier(client_verifier)
            .with_single_cert(cert_chain, key)
            .map_err(|e| RaktaktoError::Tls(format!("server cert load: {e}")))?;

        cfg.alpn_protocols = vec![ALPN_PROTOCOL.to_vec()];
        cfg.max_early_data_size = 0;
        Ok(cfg)
    }

    #[allow(deprecated)]
    pub fn build_client_tls_config(&self) -> Result<rustls::ClientConfig> {
        let provider = Arc::new(default_provider());
        let cert_chain = vec![CertificateDer::from(self.cert_der.clone())];
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8_der.clone()));

        let server_verifier = Arc::new(RaktaktoMutualCertVerifier::new(provider.clone()));

        let mut cfg = rustls::ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|e| RaktaktoError::Tls(format!("client TLS13 config: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(server_verifier)
            .with_client_auth_cert(cert_chain, key)
            .map_err(|e| RaktaktoError::Tls(format!("client auth cert load: {e}")))?;

        cfg.alpn_protocols = vec![ALPN_PROTOCOL.to_vec()];
        Ok(cfg)
    }
}

pub fn compute_fingerprint(cert_der: &[u8]) -> String {
    blake3::hash(cert_der).to_hex().to_string()
}

pub fn format_short_fingerprint(full_hex: &str) -> String {
    let upper = full_hex.to_ascii_uppercase();
    let take: String = upper.chars().take(16).collect();
    take.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("-")
}

/// Extract the verified peer certificate fingerprint from an established Quinn connection.
pub fn extract_peer_fingerprint(conn: &quinn::Connection) -> Result<String> {
    let identity = conn
        .peer_identity()
        .ok_or_else(|| RaktaktoError::Tls("peer presented no TLS certificate".to_string()))?;

    let certs = identity
        .downcast::<Vec<CertificateDer<'static>>>()
        .map_err(|_| RaktaktoError::Tls("unexpected peer TLS identity type".to_string()))?;

    let leaf = certs
        .first()
        .ok_or_else(|| RaktaktoError::Tls("peer certificate chain is empty".to_string()))?;

    Ok(compute_fingerprint(leaf.as_ref()))
}

/// Mutual-TLS verifier for peer-to-peer LAN devices using self-signed X.509 certs.
///
/// Crucially, TLS 1.3 handshake signatures ARE cryptographically verified against the
/// peer's certificate public key (`verify_tls13_signature`), binding the QUIC connection
/// to the peer's private key. Trust authorization is then enforced immediately on
/// `connection.peer_identity()` against the SQLite pinned-fingerprint store or the
/// explicit QR/PIN pairing handshake.
#[derive(Debug)]
struct RaktaktoMutualCertVerifier {
    provider: Arc<CryptoProvider>,
}

impl RaktaktoMutualCertVerifier {
    fn new(provider: Arc<CryptoProvider>) -> Self {
        Self { provider }
    }

    fn verify_cert_parseable(cert: &CertificateDer<'_>) -> std::result::Result<(), rustls::Error> {
        x509_parser::parse_x509_certificate(cert.as_ref())
            .map(|_| ())
            .map_err(|_| rustls::Error::InvalidCertificate(rustls::CertificateError::BadEncoding))
    }
}

impl ServerCertVerifier for RaktaktoMutualCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Self::verify_cert_parseable(end_entity)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

impl ClientCertVerifier for RaktaktoMutualCertVerifier {
    fn root_hint_subjects(&self) -> &[RustlsDn] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> std::result::Result<ClientCertVerified, rustls::Error> {
        Self::verify_cert_parseable(end_entity)?;
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }
}
