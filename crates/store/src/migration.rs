//! Safe legacy-to-V1 migration and explicit backup restore.
//!
//! Migration never overwrites a corrupt or changed source: parsing and V1
//! validation happen in memory first, then a byte-identical backup is
//! created, and only then is the source replaced atomically with a guard
//! against concurrent modification. V1 files are left untouched and reported
//! as already current, making the operation idempotent.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use sonora_core::{Metadata, PresetDocumentV1, PresetId, Workspace};

use crate::atomic_write::{atomic_write, replace_if_unchanged};
use crate::backup::{BackupRecord, BackupVerification, create_backup, verify_backup};
use crate::config::{ConfigFormat, ConfigV1, LegacyConfigV0, LoadedConfig};
use crate::error::{ConfigValidationError, StoreError};
use crate::preset_store::{encode_config_v1, parse_config_bytes, read_config_bytes};
use crate::validation::{UnknownField, ValidationIssue};

/// Deterministic preset identity assigned to the preset migrated from V0.
pub const MIGRATED_PRESET_ID: &str = "legacy-default";

/// Action taken or proposed by a migration call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationAction {
    /// The file is already V1; nothing was written.
    AlreadyV1,
    /// A dry-run determined that V0 would be migrated to V1.
    WouldMigrateV0ToV1,
    /// The file was migrated from V0 to V1 and written atomically.
    MigratedV0ToV1,
}

/// Report describing inspection, dry-run or actual migration results.
#[derive(Debug, Clone, PartialEq)]
pub struct MigrationReport {
    pub source_path: PathBuf,
    pub source_format: ConfigFormat,
    pub target_format: ConfigFormat,
    pub action: MigrationAction,
    pub written: bool,
    pub backup: Option<BackupRecord>,
    pub backup_verification: Option<BackupVerification>,
    pub warnings: Vec<ValidationIssue>,
    pub unknown_fields: Vec<UnknownField>,
    pub bytes_before: u64,
    pub bytes_after: u64,
}

/// Result of an explicit restore from a validated backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreOutcome {
    pub backup: PathBuf,
    pub target: PathBuf,
    /// Backup of the target contents that existed before restore, if any.
    pub safety_backup: Option<PathBuf>,
    pub bytes_restored: u64,
}

/// Convert a legacy V0 configuration into a validated V1 configuration.
///
/// The legacy preset is embedded unchanged in [`PresetDocumentV1`] with the
/// deterministic id [`MIGRATED_PRESET_ID`], associated with the default
/// workspace. Pads, master, microphone source and monitor settings are copied
/// without clamping. Unknown legacy fields are not invented into V1; they are
/// preserved by the backup and listed in the migration report.
pub fn convert_v0_to_v1(v0: &LegacyConfigV0) -> Result<ConfigV1, StoreError> {
    let workspace = Workspace::default();
    let preset_id = PresetId::new(MIGRATED_PRESET_ID).map_err(ConfigValidationError::Domain)?;
    let preset =
        PresetDocumentV1::new(preset_id, v0.preset.clone()).associated_with(workspace.id.clone());
    let config = ConfigV1 {
        schema_version: ConfigV1::SCHEMA_VERSION,
        workspace,
        preset,
        pads: v0.pads.clone(),
        master: v0.master,
        mic_source: v0.mic_source.clone(),
        monitor: v0.monitor.clone(),
        extensions: Metadata::new(),
    };
    config.validate()?;
    Ok(config)
}

/// Inspect what migration would do without creating backups or writing files.
pub fn dry_run_migration(path: &Path) -> Result<MigrationReport, StoreError> {
    let source_bytes = read_config_bytes(path)?;
    let parsed = parse_config_bytes(path, &source_bytes)?;
    let bytes_before = source_bytes.len() as u64;

    match parsed.config {
        LoadedConfig::V1(_) => Ok(MigrationReport {
            source_path: path.to_path_buf(),
            source_format: ConfigFormat::V1,
            target_format: ConfigFormat::V1,
            action: MigrationAction::AlreadyV1,
            written: false,
            backup: None,
            backup_verification: None,
            warnings: parsed.warnings,
            unknown_fields: Vec::new(),
            bytes_before,
            bytes_after: bytes_before,
        }),
        LoadedConfig::LegacyV0(v0) => {
            let config_v1 = convert_v0_to_v1(&v0)?;
            let new_bytes = encode_config_v1(&config_v1)?;
            verify_v1_payload(path, &new_bytes)?;
            Ok(MigrationReport {
                source_path: path.to_path_buf(),
                source_format: ConfigFormat::LegacyV0,
                target_format: ConfigFormat::V1,
                action: MigrationAction::WouldMigrateV0ToV1,
                written: false,
                backup: None,
                backup_verification: None,
                warnings: parsed.warnings,
                unknown_fields: parsed.unknown_fields,
                bytes_before,
                bytes_after: new_bytes.len() as u64,
            })
        }
    }
}

/// Migrate a legacy V0 configuration to V1, or leave an existing V1 untouched.
///
/// Order of operations: parse/validate source, convert and validate V1 in
/// memory, create byte-identical backup, verify backup, atomic guarded write,
/// then read back and verify the stored V1. If stored verification fails the
/// backup is used to restore the source bytes.
pub fn migrate_config(path: &Path) -> Result<MigrationReport, StoreError> {
    let source_bytes = read_config_bytes(path)?;
    let parsed = parse_config_bytes(path, &source_bytes)?;
    let bytes_before = source_bytes.len() as u64;

    match parsed.config {
        LoadedConfig::V1(_) => Ok(MigrationReport {
            source_path: path.to_path_buf(),
            source_format: ConfigFormat::V1,
            target_format: ConfigFormat::V1,
            action: MigrationAction::AlreadyV1,
            written: false,
            backup: None,
            backup_verification: None,
            warnings: parsed.warnings,
            unknown_fields: Vec::new(),
            bytes_before,
            bytes_after: bytes_before,
        }),
        LoadedConfig::LegacyV0(v0) => {
            let config_v1 = convert_v0_to_v1(&v0)?;
            let new_bytes = encode_config_v1(&config_v1)?;
            verify_v1_payload(path, &new_bytes)?;

            let backup = create_backup(path)?;
            let verification = verify_backup(path, &backup.backup)?;
            if !verification.identical {
                return Err(StoreError::BackupVerificationFailed {
                    source_path: path.to_path_buf(),
                    backup: backup.backup,
                });
            }

            let outcome = replace_if_unchanged(path, &new_bytes, &source_bytes)?;

            if let Err(reason) = verify_stored_v1(path, &new_bytes) {
                let restored = restore_original_bytes(path, &backup.backup, &source_bytes);
                return Err(StoreError::MigrationVerificationFailed {
                    path: path.to_path_buf(),
                    reason,
                    restored_from_backup: restored,
                });
            }

            Ok(MigrationReport {
                source_path: path.to_path_buf(),
                source_format: ConfigFormat::LegacyV0,
                target_format: ConfigFormat::V1,
                action: MigrationAction::MigratedV0ToV1,
                written: true,
                backup: Some(backup),
                backup_verification: Some(verification),
                warnings: parsed.warnings,
                unknown_fields: parsed.unknown_fields,
                bytes_before,
                bytes_after: outcome.bytes_written,
            })
        }
    }
}

/// Explicitly restore a target from a backup file.
///
/// The backup must parse and validate as either legacy V0 or V1 before the
/// target is touched. A corrupt backup is rejected with `CorruptBackup`. If a
/// target already exists it is first saved as a new safety backup, then
/// replaced atomically and verified. Existing backup files are never deleted.
pub fn restore_config_backup(
    backup_path: &Path,
    target_path: &Path,
) -> Result<RestoreOutcome, StoreError> {
    let backup_bytes = match fs::read(backup_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(StoreError::NotFound(backup_path.to_path_buf()));
        }
        Err(error) => {
            return Err(StoreError::io(
                "read backup for restore",
                backup_path,
                error,
            ));
        }
    };
    parse_config_bytes(backup_path, &backup_bytes).map_err(|error| StoreError::CorruptBackup {
        path: backup_path.to_path_buf(),
        reason: error.to_string(),
    })?;

    let existing_bytes = match fs::symlink_metadata(target_path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(StoreError::SymlinkTarget(target_path.to_path_buf()));
            }
            if !metadata.file_type().is_file() {
                return Err(StoreError::NotRegularFile(target_path.to_path_buf()));
            }
            Some(
                fs::read(target_path)
                    .map_err(|error| StoreError::io("read current target", target_path, error))?,
            )
        }
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(StoreError::io("inspect restore target", target_path, error)),
    };

    let safety_backup = if existing_bytes.is_some() {
        Some(create_backup(target_path)?)
    } else {
        None
    };

    match &existing_bytes {
        Some(expected) => {
            replace_if_unchanged(target_path, &backup_bytes, expected)?;
        }
        None => {
            atomic_write(target_path, &backup_bytes)?;
        }
    }

    let stored = match fs::read(target_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let reason = format!("cannot read restored target: {error}");
            let restored = restore_previous_target(target_path, existing_bytes.as_deref());
            return Err(StoreError::RestoreVerificationFailed {
                path: target_path.to_path_buf(),
                reason,
                previous_target_restored: restored,
            });
        }
    };
    if stored != backup_bytes {
        let reason = format!(
            "restored bytes ({} bytes) do not match backup ({} bytes)",
            stored.len(),
            backup_bytes.len()
        );
        let restored = restore_previous_target(target_path, existing_bytes.as_deref());
        return Err(StoreError::RestoreVerificationFailed {
            path: target_path.to_path_buf(),
            reason,
            previous_target_restored: restored,
        });
    }

    Ok(RestoreOutcome {
        backup: backup_path.to_path_buf(),
        target: target_path.to_path_buf(),
        safety_backup: safety_backup.map(|record| record.backup),
        bytes_restored: backup_bytes.len() as u64,
    })
}

fn verify_v1_payload(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let decoded = parse_config_bytes(path, bytes)?;
    if decoded.format != ConfigFormat::V1 {
        return Err(StoreError::Serialization(format!(
            "generated migration payload parsed as {} instead of v1",
            decoded.format
        )));
    }
    Ok(())
}

fn verify_stored_v1(path: &Path, expected: &[u8]) -> Result<(), String> {
    let stored = fs::read(path).map_err(|error| format!("read stored configuration: {error}"))?;
    if stored != expected {
        return Err(format!(
            "stored payload ({} bytes) differs from intended V1 ({} bytes)",
            stored.len(),
            expected.len()
        ));
    }
    let parsed = parse_config_bytes(path, &stored)
        .map_err(|error| format!("stored V1 payload is invalid: {error}"))?;
    if parsed.format != ConfigFormat::V1 {
        return Err(format!(
            "stored configuration format is {} instead of v1",
            parsed.format
        ));
    }
    Ok(())
}

fn restore_original_bytes(target: &Path, backup_path: &Path, original: &[u8]) -> bool {
    let backup_bytes = match fs::read(backup_path) {
        Ok(bytes) => bytes,
        Err(_) => return false,
    };
    if backup_bytes != original {
        return false;
    }
    if atomic_write(target, &backup_bytes).is_err() {
        return false;
    }
    matches!(fs::read(target), Ok(current) if current == backup_bytes)
}

fn restore_previous_target(target: &Path, previous: Option<&[u8]>) -> bool {
    let Some(previous) = previous else {
        return fs::remove_file(target).is_ok();
    };
    if atomic_write(target, previous).is_err() {
        return false;
    }
    matches!(fs::read(target), Ok(current) if current == previous)
}
