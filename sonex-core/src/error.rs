use thiserror::Error;

/// Errors returned by the Sonex audio and networking engine.
#[derive(Debug, Error)]
pub enum SonexError {
    #[error("invalid packet: {0}")]
    InvalidPacket(String),

    #[error("network I/O error: {0}")]
    Network(#[from] std::io::Error),

    #[error("STUN error: {0}")]
    Stun(String),

    #[error("audio device error: {0}")]
    AudioDevice(String),

    #[error("stream is already running")]
    AlreadyRunning,

    #[error("stream is not running")]
    NotRunning,

    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
}

pub type Result<T> = std::result::Result<T, SonexError>;
