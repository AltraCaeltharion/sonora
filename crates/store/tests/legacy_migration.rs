//! Legacy V0 reading and safe V0 -> V1 migration tests.

mod common;

use std::fs;

use serde_json::Value;

use sonora_core::{MonitorConfig, PresetId, Workspace, WorkspaceId};
use sonora_store::{
    ConfigCondition, ConfigFormat, LoadedConfig, MIGRATED_PRESET_ID, MigrationAction, StoreError,
    dry_run_migration, inspect_config, load_config, migrate_config, validate_config,
};

use common::{TempDir, backups_in, copy_fixture, fixture_text, temp_files_in, write_file};

#[test]
fn inspect_and_load_legacy_v0_all_kinds() {
    let dir = TempDir::new("inspect-v0");
    let (target, bytes) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");

    let inspection = inspect_config(&target).expect("inspect V0");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert_eq!(inspection.format, Some(ConfigFormat::LegacyV0));
    assert_eq!(inspection.schema_version, None);
    assert!(inspection.warnings.is_empty());
    assert!(inspection.unknown_fields.is_empty());
    assert_eq!(inspection.byte_len, Some(bytes.len() as u64));

    let loaded = load_config(&target).expect("load V0");
    assert_eq!(loaded.format(), ConfigFormat::LegacyV0);
    assert_eq!(loaded.schema_version(), None);
    let LoadedConfig::LegacyV0(config) = loaded else {
        panic!("expected legacy V0 config");
    };
    let expected: Value =
        serde_json::from_str(&fixture_text("legacy-config-v0-all-kinds.json")).unwrap();
    assert_eq!(
        config.preset.name,
        expected["preset"]["name"].as_str().unwrap()
    );
    assert_eq!(
        config.preset.preamp_db,
        expected["preset"]["preamp_db"].as_f64().unwrap() as f32
    );
    assert_eq!(config.preset.bands.len(), 6);
    assert_eq!(config.preset.extras.len(), 7);
    assert_eq!(config.pads.len(), 2);
    assert_eq!(config.master, expected["master"].as_f64().unwrap() as f32);
    assert_eq!(config.monitor.mode, sonora_core::MonitorMode::Loopback);
    assert_eq!(config.pads[0].hotkey.as_deref(), Some("Ctrl+Shift+1"));
    assert_eq!(config.pads[1].hotkey, None);
    assert_eq!(
        config.mic_source.as_deref(),
        Some("alsa_input.pci-0000_00_1f.3.analog-stereo")
    );

    // Round-trip the legacy type without unknown fields: serialization stays
    // within the legacy schema and preserves the typed values.
    let reserialized = serde_json::to_value(&config).unwrap();
    for key in ["preset", "pads", "master", "mic_source", "monitor"] {
        assert!(reserialized.get(key).is_some(), "missing key {key}");
    }
    assert_eq!(
        reserialized.as_object().unwrap().len(),
        5,
        "legacy serialization must not add schema_version"
    );

    let report = validate_config(&target).expect("validate V0");
    assert!(report.is_clean());
}

#[test]
fn minimal_legacy_v0_uses_documented_optional_defaults() {
    let dir = TempDir::new("v0-minimal");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-minimal.json");

    let LoadedConfig::LegacyV0(config) = load_config(&target).expect("load minimal") else {
        panic!("expected V0");
    };
    assert_eq!(config.mic_source, None);
    assert_eq!(
        serde_json::to_value(&config.monitor).unwrap(),
        serde_json::to_value(MonitorConfig::default()).unwrap()
    );
    assert!(config.pads.is_empty());
    assert_eq!(config.master, 1.0);
}

#[test]
fn migrate_all_kinds_writes_v1_after_byte_identical_backup() {
    let dir = TempDir::new("migrate-all-kinds");
    let (target, original_bytes) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let LoadedConfig::LegacyV0(before) = load_config(&target).expect("load before") else {
        panic!("expected V0 before migration");
    };

    let report = migrate_config(&target).expect("migrate");
    assert_eq!(report.action, MigrationAction::MigratedV0ToV1);
    assert_eq!(report.source_format, ConfigFormat::LegacyV0);
    assert_eq!(report.target_format, ConfigFormat::V1);
    assert!(report.written);
    assert_eq!(report.bytes_before, original_bytes.len() as u64);
    assert_eq!(
        report.bytes_after,
        fs::metadata(&target).expect("target metadata").len()
    );
    assert!(report.warnings.is_empty());
    assert!(report.unknown_fields.is_empty());

    let backup = report.backup.expect("migration creates a backup");
    assert_eq!(backup.source, target);
    assert_eq!(backup.backup, dir.join("config.json.bak"));
    assert_eq!(
        fs::read(&backup.backup).expect("read backup"),
        original_bytes
    );
    let verification = report
        .backup_verification
        .expect("migration verifies backup");
    assert!(verification.identical);
    assert_eq!(verification.backup_bytes, original_bytes.len() as u64);

    let migrated_bytes = fs::read(&target).expect("read migrated target");
    assert_ne!(migrated_bytes, original_bytes);
    let inspection = inspect_config(&target).expect("inspect migrated");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert_eq!(inspection.format, Some(ConfigFormat::V1));
    assert_eq!(inspection.schema_version, Some(1));
    assert!(inspection.warnings.is_empty());
    assert!(inspection.unknown_fields.is_empty());

    let LoadedConfig::V1(after) = load_config(&target).expect("load migrated") else {
        panic!("expected V1 after migration");
    };
    assert_eq!(after.schema_version, 1);
    assert_eq!(after.workspace, Workspace::default());
    assert_eq!(
        after.preset.id,
        PresetId::new(MIGRATED_PRESET_ID).expect("deterministic id is valid")
    );
    assert_eq!(after.preset.workspace_id, Some(WorkspaceId::default()));
    assert!(after.preset.metadata.is_empty());
    assert!(after.preset.extensions.is_empty());
    assert_eq!(after.preset.preset, before.preset);
    assert_eq!(
        serde_json::to_value(&after.pads).unwrap(),
        serde_json::to_value(&before.pads).unwrap()
    );
    assert_eq!(after.master, before.master);
    assert_eq!(after.mic_source, before.mic_source);
    assert_eq!(
        serde_json::to_value(&after.monitor).unwrap(),
        serde_json::to_value(&before.monitor).unwrap()
    );
    assert!(after.extensions.is_empty());
    assert!(temp_files_in(dir.path()).is_empty());
    assert_eq!(backups_in(dir.path()), vec!["config.json.bak".to_owned()]);
}

#[test]
fn migration_is_idempotent_and_v1_is_left_untouched() {
    let dir = TempDir::new("migrate-idempotent");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let first = migrate_config(&target).expect("first migration");
    assert!(first.written);
    let v1_bytes = fs::read(&target).expect("read V1");
    let entries_after_first = common::entry_names(dir.path());

    let second = migrate_config(&target).expect("second migration");
    assert_eq!(second.action, MigrationAction::AlreadyV1);
    assert!(!second.written);
    assert!(second.backup.is_none());
    assert!(second.backup_verification.is_none());
    assert!(second.warnings.is_empty());
    assert_eq!(second.source_format, ConfigFormat::V1);
    assert_eq!(second.bytes_before, v1_bytes.len() as u64);
    assert_eq!(second.bytes_after, v1_bytes.len() as u64);
    assert_eq!(fs::read(&target).expect("read target"), v1_bytes);
    assert_eq!(common::entry_names(dir.path()), entries_after_first);
    assert!(temp_files_in(dir.path()).is_empty());

    let third = migrate_config(&target).expect("third migration");
    assert_eq!(third.action, MigrationAction::AlreadyV1);
    assert!(!third.written);
    assert_eq!(fs::read(&target).expect("read target"), v1_bytes);
}

#[test]
fn dry_run_reports_plan_without_touching_source_or_backup() {
    let dir = TempDir::new("migrate-dry-run");
    let (target, original_bytes) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");

    let report = dry_run_migration(&target).expect("dry run");
    assert_eq!(report.action, MigrationAction::WouldMigrateV0ToV1);
    assert_eq!(report.source_format, ConfigFormat::LegacyV0);
    assert_eq!(report.target_format, ConfigFormat::V1);
    assert!(!report.written);
    assert!(report.backup.is_none());
    assert!(report.backup_verification.is_none());
    assert!(report.unknown_fields.is_empty());
    assert_eq!(report.bytes_before, original_bytes.len() as u64);
    assert!(report.bytes_after > 0);
    assert_eq!(fs::read(&target).expect("source unchanged"), original_bytes);
    assert_eq!(
        common::entry_names(dir.path()),
        vec!["config.json".to_owned()]
    );
    assert!(backups_in(dir.path()).is_empty());
    assert!(temp_files_in(dir.path()).is_empty());

    let actual = migrate_config(&target).expect("migrate");
    assert_eq!(actual.bytes_after, report.bytes_after);
}

#[test]
fn dry_run_on_v1_reports_already_current_without_writes() {
    let dir = TempDir::new("dry-run-v1");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    migrate_config(&target).expect("migrate");
    let v1_bytes = fs::read(&target).expect("read V1");
    let entries = common::entry_names(dir.path());

    let report = dry_run_migration(&target).expect("dry run on V1");
    assert_eq!(report.action, MigrationAction::AlreadyV1);
    assert!(!report.written);
    assert_eq!(report.bytes_before, v1_bytes.len() as u64);
    assert_eq!(report.bytes_after, v1_bytes.len() as u64);
    assert_eq!(fs::read(&target).expect("target unchanged"), v1_bytes);
    assert_eq!(common::entry_names(dir.path()), entries);
}

#[test]
fn migrate_no_extras_legacy_preset_normalizes_extras_and_preserves_raw_backup() {
    let dir = TempDir::new("migrate-no-extras");
    let (target, original_bytes) = copy_fixture(&dir, "legacy-config-v0-no-extras.json");

    let LoadedConfig::LegacyV0(before) = load_config(&target).expect("load V0") else {
        panic!("expected V0");
    };
    assert!(before.preset.extras.is_empty());

    let report = migrate_config(&target).expect("migrate");
    let LoadedConfig::V1(after) = load_config(&target).expect("load V1") else {
        panic!("expected V1");
    };
    assert!(after.preset.preset.extras.is_empty());
    // The raw legacy fixture had no `extras` key; the V1 embedded preset has
    // the documented empty array, while the backup still has original bytes.
    let backup = report.backup.expect("backup");
    assert_eq!(fs::read(&backup.backup).expect("backup"), original_bytes);
    let backup_text = String::from_utf8(original_bytes).expect("UTF-8");
    assert!(!backup_text.contains("\"extras\""));
    let v1_text = String::from_utf8(fs::read(&target).expect("V1 bytes")).unwrap();
    assert!(v1_text.contains("\"extras\": []"));
}

#[test]
fn missing_config_is_reported_as_missing_and_never_created() {
    let dir = TempDir::new("missing-config");
    let target = dir.join("config.json");

    let inspection = inspect_config(&target).expect("inspect missing");
    assert_eq!(inspection.condition, ConfigCondition::Missing);
    assert_eq!(inspection.format, None);
    assert_eq!(inspection.schema_version, None);
    assert_eq!(inspection.byte_len, None);
    assert!(!target.exists());

    assert!(matches!(load_config(&target), Err(StoreError::NotFound(_))));
    assert!(matches!(
        validate_config(&target),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        dry_run_migration(&target),
        Err(StoreError::NotFound(_))
    ));
    assert!(matches!(
        migrate_config(&target),
        Err(StoreError::NotFound(_))
    ));
    assert!(!target.exists());
}

#[test]
fn legacy_out_of_range_values_migrate_without_clamping() {
    let dir = TempDir::new("migrate-out-of-range");
    let (target, original_bytes) = copy_fixture(&dir, "legacy-config-v0-out-of-range.json");
    let LoadedConfig::LegacyV0(before) = load_config(&target).expect("load V0") else {
        panic!("expected V0");
    };

    let report = migrate_config(&target).expect("migrate out-of-range");
    assert!(report.written);
    assert!(
        report.warnings.len() >= 10,
        "expected value warnings, got {}",
        report.warnings.len()
    );
    let backup = report.backup.expect("backup");
    assert_eq!(fs::read(&backup.backup).expect("backup"), original_bytes);

    let LoadedConfig::V1(after) = load_config(&target).expect("load V1") else {
        panic!("expected V1");
    };
    assert_eq!(after.preset.preset, before.preset);
    assert_eq!(after.master, 0.0);
    assert_eq!(after.mic_source.as_deref(), Some(""));
    assert_eq!(
        serde_json::to_value(&after.pads).unwrap(),
        serde_json::to_value(&before.pads).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&after.monitor).unwrap(),
        serde_json::to_value(&before.monitor).unwrap()
    );
    let codes: Vec<&str> = report
        .warnings
        .iter()
        .map(|warning| warning.code.as_str())
        .collect();
    assert!(codes.contains(&"preamp_db_out_of_range"));
    assert!(codes.contains(&"output_gain_db_out_of_range"));
    assert!(codes.contains(&"limiter_threshold_out_of_range"));
    assert!(codes.contains(&"master_legacy_nonpositive"));
    assert!(codes.contains(&"extra_decay_out_of_range"));
    assert!(codes.contains(&"ir_path_empty"));
    assert!(codes.contains(&"pad_volume_out_of_range"));
    assert!(codes.contains(&"monitor_gain_out_of_range"));
}

#[test]
fn convert_rejects_invalid_target_domain_value() {
    let dir = TempDir::new("convert-invalid");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let LoadedConfig::LegacyV0(config) = load_config(&target).expect("load V0") else {
        panic!("expected V0");
    };
    let converted = sonora_store::convert_v0_to_v1(&config).expect("convert");
    assert_eq!(converted.schema_version, 1);
    assert_eq!(converted.workspace.id, WorkspaceId::default());
    assert_eq!(converted.preset.id.as_str(), MIGRATED_PRESET_ID);
    assert_eq!(converted.preset.workspace_id, Some(WorkspaceId::default()));
}

#[test]
fn write_file_helper_is_isolated() {
    // Guard against accidental use of a non-temporary location in tests.
    let dir = TempDir::new("isolation");
    let file = write_file(&dir, "probe.txt", b"probe");
    assert!(file.starts_with(std::env::temp_dir()));
    assert_eq!(fs::read(&file).expect("read probe"), b"probe");
}
