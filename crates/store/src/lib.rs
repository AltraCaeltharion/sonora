//! Storage, migration and backup layer for SONORA configuration.
//!
//! `sonora-store` owns XDG path resolution, configuration format detection
//! (legacy V0 and versioned V1), non-destructive validation, safe legacy
//! migration, byte-identical backups and atomic writes. It uses domain types
//! from `sonora-core` and deliberately contains no UI, DSP, PipeWire or audio
//! runtime logic.

pub mod atomic_write;
pub mod backup;
pub mod config;
pub mod error;
pub mod migration;
pub mod paths;
pub mod preset_store;
pub mod validation;

pub use atomic_write::{AtomicWriteOutcome, atomic_write, replace_if_unchanged};
pub use backup::{
    BackupRecord, BackupVerification, create_backup, format_backup_timestamp, verify_backup,
};
pub use config::{CONFIG_SCHEMA_VERSION_V1, ConfigFormat, ConfigV1, LegacyConfigV0, LoadedConfig};
pub use error::{ConfigValidationError, StoreError};
pub use migration::{
    MIGRATED_PRESET_ID, MigrationAction, MigrationReport, RestoreOutcome, convert_v0_to_v1,
    dry_run_migration, migrate_config, restore_config_backup,
};
pub use paths::{APP_DIR, CONFIG_FILE_NAME, StorePaths};
pub use preset_store::{
    ConfigCondition, InspectionReport, encode_config_v1, inspect_config, load_config,
    validate_config,
};
pub use validation::{
    UnknownField, ValidationIssue, ValidationReport, find_legacy_unknown_fields,
    validate_config_v1_values, validate_legacy_config_values,
};
