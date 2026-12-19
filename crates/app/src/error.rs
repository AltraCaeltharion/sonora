//! Structured errors for the application orchestration layer.

use sonora_core::DomainError;
use sonora_store::StoreError;
use thiserror::Error;

/// Errors surfaced by session startup, command dispatch, validation and
/// explicit storage operations.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("non-finite value for {field}: {value}")]
    NonFinite { field: &'static str, value: f32 },

    #[error("invalid command: {0}")]
    InvalidCommand(String),

    #[error("unknown {kind}: {id}")]
    NotFound { kind: &'static str, id: String },

    #[error("{collection} index {index} is out of bounds (len {len})")]
    IndexOutOfBounds {
        collection: &'static str,
        index: usize,
        len: usize,
    },

    #[error("engine error: {0}")]
    Engine(String),

    #[error(transparent)]
    Store(#[from] StoreError),

    #[error(transparent)]
    Domain(#[from] DomainError),

    #[error("session is not ready: {0}")]
    NotReady(String),

    #[error("session worker unavailable: {0}")]
    Worker(String),
}

impl AppError {
    /// True when the error was produced by rejecting a NaN or infinite value.
    pub fn is_non_finite(&self) -> bool {
        matches!(self, Self::NonFinite { .. })
    }
}
