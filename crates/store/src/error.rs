//! Structured error types for configuration storage and migration.

use std::path::PathBuf;

use sonora_core::DomainError;
use thiserror::Error;

/// Errors produced when validating a versioned configuration value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigValidationError {
    #[error("unsupported configuration schema_version {found} (supported: 1)")]
    UnsupportedSchemaVersion { found: u32 },
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("config extension key {0:?} collides with a reserved config field")]
    ReservedExtensionKey(String),
    #[error("invalid config metadata key {0:?}")]
    InvalidMetadataKey(String),
}

/// Errors produced by the storage, backup and migration layer.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("I/O error during {operation} at {path}: {source}")]
    Io {
        operation: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("configuration file not found: {0}")]
    NotFound(PathBuf),
    #[error("configuration file is empty: {0}")]
    EmptyConfig(PathBuf),
    #[error("invalid JSON in {path}: {message}")]
    InvalidJson { path: PathBuf, message: String },
    #[error("invalid configuration structure in {path}: {message}")]
    InvalidStructure { path: PathBuf, message: String },
    #[error("unsupported configuration schema_version {found} in {path} (supported: 1)")]
    UnsupportedVersion { path: PathBuf, found: u64 },
    #[error("invalid schema_version in {path}: {message}")]
    InvalidSchemaVersion { path: PathBuf, message: String },
    #[error("invalid configuration: {0}")]
    ConfigValidation(#[from] ConfigValidationError),
    #[error("path is not a regular file: {0}")]
    NotRegularFile(PathBuf),
    #[error("refusing to write through symlink target: {0}")]
    SymlinkTarget(PathBuf),
    #[error("concurrent modification detected at {0}; target left unchanged")]
    ConcurrentModification(PathBuf),
    #[error("cannot resolve storage paths: HOME is not set and XDG fallback is required")]
    MissingHomeDirectory,
    #[error("backup name candidates exhausted for {0}")]
    BackupNamingExhausted(PathBuf),
    #[error("backup verification failed: {backup} does not match {source_path} byte-for-byte")]
    BackupVerificationFailed {
        source_path: PathBuf,
        backup: PathBuf,
    },
    #[error("backup {path} is corrupt and cannot be restored: {reason}")]
    CorruptBackup { path: PathBuf, reason: String },
    #[error(
        "migration verification failed for {path}: {reason} (restored from backup: {restored_from_backup})"
    )]
    MigrationVerificationFailed {
        path: PathBuf,
        reason: String,
        restored_from_backup: bool,
    },
    #[error(
        "restore verification failed for {path}: {reason} (previous target restored: {previous_target_restored})"
    )]
    RestoreVerificationFailed {
        path: PathBuf,
        reason: String,
        previous_target_restored: bool,
    },
    #[error("serialization failed: {0}")]
    Serialization(String),
    #[error("invalid file name or parent for atomic write: {0}")]
    InvalidTargetPath(PathBuf),
}

impl StoreError {
    pub(crate) fn io(
        operation: &'static str,
        path: impl Into<PathBuf>,
        source: std::io::Error,
    ) -> Self {
        Self::Io {
            operation,
            path: path.into(),
            source,
        }
    }
}
