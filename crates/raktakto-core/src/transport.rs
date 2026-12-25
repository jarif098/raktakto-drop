use crate::error::{RaktaktoError, Result};
use crate::identity::DeviceIdentity;
use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{ClientConfig, Endpoint, ServerConfig, TransportConfig, VarInt};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

/// Build a tuned Quinn QUIC `Endpoint` supporting both incoming and outgoing mutual-TLS connections.
/// Configured for multi-Gbps LAN throughput with minimal idle memory and CPU usage.
pub fn create_quic_endpoint(identity: &DeviceIdentity, port: u16) -> Result<(Endpoint, u16)> {
    let server_tls = identity.build_server_tls_config()?;
    let client_tls = identity.build_client_tls_config()?;

    let quic_server_crypto = QuicServerConfig::try_from(server_tls)
        .map_err(|e| RaktaktoError::Tls(format!("QUIC server crypto: {e}")))?;
    let quic_client_crypto = QuicClientConfig::try_from(client_tls)
        .map_err(|e| RaktaktoError::Tls(format!("QUIC client crypto: {e}")))?;

    let transport = Arc::new(build_transport_config());

    let mut server_config = ServerConfig::with_crypto(Arc::new(quic_server_crypto));
    server_config.transport_config(transport.clone());

    let mut client_config = ClientConfig::new(Arc::new(quic_client_crypto));
    client_config.transport_config(transport);

    let bind_addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    let mut endpoint = Endpoint::server(server_config, bind_addr).map_err(|e| {
        RaktaktoError::Transport(format!("failed to bind QUIC UDP socket on {bind_addr}: {e}"))
    })?;
    endpoint.set_default_client_config(client_config);

    let actual_port = endpoint
        .local_addr()
        .map_err(|e| RaktaktoError::Transport(format!("local_addr error: {e}")))?
        .port();

    Ok((endpoint, actual_port))
}

fn build_transport_config() -> TransportConfig {
    let mut cfg = TransportConfig::default();
    cfg.max_concurrent_bidi_streams(VarInt::from_u32(128));
    cfg.max_concurrent_uni_streams(VarInt::from_u32(64));
    // Large flow-control windows so Gigabit / Wi-Fi 6 / 10GbE LAN transfers run at line rate.
    cfg.stream_receive_window(VarInt::from_u32(16 * 1024 * 1024));
    cfg.receive_window(VarInt::from_u32(64 * 1024 * 1024));
    cfg.send_window(64 * 1024 * 1024);
    cfg.keep_alive_interval(Some(Duration::from_secs(5)));
    if let Ok(idle) = Duration::from_secs(20).try_into() {
        cfg.max_idle_timeout(Some(idle));
    }
    cfg
}

/// Dial a remote Raktakto Drop peer over QUIC + TLS 1.3 mTLS.
pub async fn connect_peer(endpoint: &Endpoint, addr: SocketAddr) -> Result<quinn::Connection> {
    let connecting = endpoint
        .connect(addr, "raktakto.local")
        .map_err(|e| RaktaktoError::Transport(format!("QUIC connect setup to {addr} failed: {e}")))?;
    let conn = tokio::time::timeout(Duration::from_secs(8), connecting)
        .await
        .map_err(|_| RaktaktoError::Transport(format!("connection to {addr} timed out")))?
        .map_err(|e| RaktaktoError::Transport(format!("QUIC handshake to {addr} failed: {e}")))?;
    Ok(conn)
}
