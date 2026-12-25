use thiserror::Error;

pub type Result<T> = std::result::Result<T, RaktaktoError>;

#[derive(Debug, Error)]
pub enum RaktaktoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("TLS / crypto error: {0}")]
    Tls(String),

    #[error("QUIC transport error: {0}")]
    Transport(String),

    #[error("Peer {0} is not trusted; pairing is required")]
    UntrustedPeer(String),

    #[error("Pairing failed: {0}")]
    Pairing(String),

    #[error("Peer {0} is not connected")]
    PeerNotConnected(String),

    #[error("Item not found: {0}")]
    ItemNotFound(String),

    #[error("Transfer error: {0}")]
    Transfer(String),

    #[error("Transfer cancelled: {0}")]
    Cancelled(String),

    #[error("Integrity verification failed: expected {expected}, got {actual}")]
    IntegrityMismatch { expected: String, actual: String },

    #[error("Invalid path or argument: {0}")]
    InvalidInput(String),

    #[error("Discovery error: {0}")]
    Discovery(String),
}
