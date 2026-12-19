//! Unknown-field preservation and reporting tests.

mod common;

use std::collections::BTreeSet;
use std::fs;

use serde_json::{Value, json};

use sonora_core::{DomainError, WorkspaceId};
use sonora_store::{
    ConfigCondition, ConfigFormat, ConfigValidationError, LoadedConfig, MigrationAction,
    StoreError, UnknownField, dry_run_migration, encode_config_v1, inspect_config, load_config,
    migrate_config, validate_config,
};

use common::{
    TempDir, backups_in, copy_fixture, entry_names, fixture_bytes, fixture_text, temp_files_in,
};

const UNKNOWN_FIELDS: [&str; 7] = [
    "future_top",
    "preset.future_preset",
    "preset.limiter.future_limiter",
    "preset.bands[0].future_band",
    "preset.extras[0].future_extra",
    "pads[0].future_pad",
    "monitor.future_monitor",
];

fn unknown_path_set(fields: &[UnknownField]) -> BTreeSet<String> {
    fields.iter().map(|field| field.path.clone()).collect()
}

#[test]
fn legacy_unknown_fields_are_detected_in_inspection() {
    let dir = TempDir::new("unknown-inspect");
    let (target, bytes) = copy_fixture(&dir, "legacy-config-v0-unknown-fields.json");

    let inspection = inspect_config(&target).expect("inspect legacy with unknown fields");
    assert_eq!(inspection.condition, ConfigCondition::ValidWithWarnings);
    assert_eq!(inspection.format, Some(ConfigFormat::LegacyV0));
    assert_eq!(inspection.schema_version, None);
    assert_eq!(inspection.byte_len, Some(bytes.len() as u64));

    let found: BTreeSet<String> = inspection
        .unknown_fields
        .iter()
        .map(|field| field.path.clone())
        .collect();
    let expected: BTreeSet<String> = UNKNOWN_FIELDS
        .iter()
        .map(|path| (*path).to_owned())
        .collect();
    assert_eq!(found, expected);
    assert_eq!(inspection.warnings.len(), UNKNOWN_FIELDS.len());
    for warning in &inspection.warnings {
        assert_eq!(warning.code, "legacy_unknown_field");
        assert!(warning.message.contains("backup"), "{}", warning.message);
    }

    let by_path: std::collections::BTreeMap<&str, &Value> = inspection
        .unknown_fields
        .iter()
        .map(|field| (field.path.as_str(), &field.value))
        .collect();
    assert_eq!(
        by_path["future_top"],
        &json!({"mode": "future", "enabled": true})
    );
    assert_eq!(by_path["preset.future_preset"], &json!([1, 2, 3]));
    assert_eq!(by_path["preset.limiter.future_limiter"], &json!("keep-me"));
    assert_eq!(by_path["preset.bands[0].future_band"], &json!(42));
    assert_eq!(
        by_path["preset.extras[0].future_extra"],
        &json!({"nested": true})
    );
    assert_eq!(by_path["pads[0].future_pad"], &json!("pad-extension"));
    assert_eq!(by_path["monitor.future_monitor"], &json!(7));
}

#[test]
fn loading_legacy_with_unknown_fields_uses_typed_values_and_does_not_write() {
    let dir = TempDir::new("unknown-load");
    let (target, bytes) = copy_fixture(&dir, "legacy-config-v0-unknown-fields.json");

    let LoadedConfig::LegacyV0(config) = load_config(&target).expect("load legacy") else {
        panic!("expected V0");
    };
    assert_eq!(config.preset.name, "All Kinds");
    assert_eq!(config.preset.extras.len(), 7);
    assert_eq!(config.pads.len(), 2);
    assert_eq!(config.master, 0.8_f32);

    let report = validate_config(&target).expect("validate legacy");
    assert_eq!(report.warnings().len(), UNKNOWN_FIELDS.len());
    assert!(report.has_warnings());

    // Unknown fields are not representable in the legacy typed struct; the
    // raw source bytes are the preservation mechanism and remain untouched.
    assert_eq!(fs::read(&target).expect("source bytes"), bytes);
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
    assert!(backups_in(dir.path()).is_empty());
}

#[test]
fn legacy_unknown_fields_are_reported_by_migration_and_kept_in_backup() {
    let dir = TempDir::new("unknown-migrate");
    let (target, original_bytes) = copy_fixture(&dir, "legacy-config-v0-unknown-fields.json");

    let dry = dry_run_migration(&target).expect("dry run");
    assert_eq!(dry.action, MigrationAction::WouldMigrateV0ToV1);
    assert_eq!(dry.unknown_fields.len(), UNKNOWN_FIELDS.len());
    assert_eq!(dry.warnings.len(), UNKNOWN_FIELDS.len());
    assert_eq!(
        fs::read(&target).expect("dry run untouched"),
        original_bytes
    );

    let report = migrate_config(&target).expect("migrate");
    assert_eq!(report.action, MigrationAction::MigratedV0ToV1);
    assert!(report.written);
    assert_eq!(report.unknown_fields.len(), UNKNOWN_FIELDS.len());
    assert_eq!(report.warnings.len(), UNKNOWN_FIELDS.len());
    let dry_paths = unknown_path_set(&dry.unknown_fields);
    let report_paths = unknown_path_set(&report.unknown_fields);
    assert_eq!(dry_paths, report_paths);

    let backup = report.backup.expect("backup record");
    assert_eq!(
        fs::read(&backup.backup).expect("backup bytes"),
        original_bytes
    );
    let backup_text = String::from_utf8(original_bytes.clone()).unwrap();
    for marker in [
        "future_top",
        "future_preset",
        "future_limiter",
        "future_band",
        "future_extra",
        "future_pad",
        "future_monitor",
    ] {
        assert!(backup_text.contains(marker), "backup lost {marker}");
    }

    // V1 does not invent nested legacy replacements: each unknown legacy
    // field lives only in the report, warnings and original backup bytes.
    let v1_bytes = fs::read(&target).expect("read V1");
    let v1_text = String::from_utf8(v1_bytes).unwrap();
    for marker in [
        "future_top",
        "future_preset",
        "future_limiter",
        "future_band",
        "future_extra",
        "future_pad",
        "future_monitor",
    ] {
        assert!(
            !v1_text.contains(marker),
            "V1 unexpectedly contains {marker}"
        );
    }

    let inspection = inspect_config(&target).expect("inspect V1");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert_eq!(inspection.format, Some(ConfigFormat::V1));
    let LoadedConfig::V1(config) = load_config(&target).expect("load V1") else {
        panic!("expected V1");
    };
    assert_eq!(config.preset.preset.name, "All Kinds");
    assert_eq!(config.preset.preset.extras.len(), 7);
    assert_eq!(config.pads.len(), 2);
    assert!(config.extensions.is_empty());
}

#[test]
fn v1_extensions_and_preset_metadata_round_trip_stably() {
    let dir = TempDir::new("unknown-v1-ext");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    migrate_config(&target).expect("seed V1");

    let mut value: Value =
        serde_json::from_slice(&fs::read(&target).expect("read V1")).expect("parse V1");
    value["future_top"] = json!({"flag": true, "list": [1, "two", null]});
    value["preset"]["future_preset_ext"] = json!("keep-preset-extension");
    value["preset"]["metadata"] = json!({"origin": "phase2.2", "tags": ["a", "b"]});
    value["workspace"]["metadata"] = json!({"label": "primary"});
    let raw_bytes = serde_json::to_vec_pretty(&value).unwrap();
    fs::write(&target, &raw_bytes).expect("write V1 with extensions");

    let inspection = inspect_config(&target).expect("inspect V1 extensions");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert_eq!(inspection.format, Some(ConfigFormat::V1));
    assert_eq!(inspection.schema_version, Some(1));
    assert!(inspection.warnings.is_empty());

    let LoadedConfig::V1(config) = load_config(&target).expect("load V1 extensions") else {
        panic!("expected V1");
    };
    assert_eq!(
        config.extensions.get("future_top"),
        Some(&json!({"flag": true, "list": [1, "two", null]}))
    );
    assert_eq!(
        config.preset.extensions.get("future_preset_ext"),
        Some(&json!("keep-preset-extension"))
    );
    assert_eq!(
        config.preset.metadata.get("origin"),
        Some(&json!("phase2.2"))
    );
    assert_eq!(
        config.workspace.metadata.get("label"),
        Some(&json!("primary"))
    );

    let first_bytes = encode_config_v1(&config).expect("encode V1");
    let again = match load_config(&target).expect("reload") {
        LoadedConfig::V1(config) => config,
        LoadedConfig::LegacyV0(_) => panic!("expected V1"),
    };
    let second_bytes = encode_config_v1(&again).expect("encode V1 again");
    assert_eq!(first_bytes, second_bytes, "encode must be stable");

    fs::write(&target, &first_bytes).expect("persist encoded V1");
    let reloaded = match load_config(&target).expect("reload encoded V1") {
        LoadedConfig::V1(config) => config,
        LoadedConfig::LegacyV0(_) => panic!("expected V1"),
    };
    assert_eq!(reloaded.extensions, config.extensions);
    assert_eq!(reloaded.preset.extensions, config.preset.extensions);
    assert_eq!(reloaded.preset.metadata, config.preset.metadata);
    assert_eq!(reloaded.workspace.metadata, config.workspace.metadata);
    let reencoded = encode_config_v1(&reloaded).expect("re-encode V1");
    assert_eq!(reencoded, first_bytes);

    let report = migrate_config(&target).expect("migrate V1 is no-op");
    assert_eq!(report.action, MigrationAction::AlreadyV1);
    assert!(!report.written);
    assert_eq!(fs::read(&target).expect("V1 untouched"), first_bytes);
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn v1_extension_keys_and_workspace_association_are_validated() {
    let dir = TempDir::new("unknown-v1-validation");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    migrate_config(&target).expect("seed V1");
    let base = match load_config(&target).expect("load V1") {
        LoadedConfig::V1(config) => config,
        LoadedConfig::LegacyV0(_) => panic!("expected V1"),
    };

    let mut reserved = base.clone();
    reserved.extensions.insert("master".to_owned(), json!(0.5));
    let error = reserved.validate().expect_err("reserved extension key");
    assert_eq!(
        error,
        ConfigValidationError::ReservedExtensionKey("master".to_owned())
    );
    assert!(matches!(
        encode_config_v1(&reserved),
        Err(StoreError::ConfigValidation(
            ConfigValidationError::ReservedExtensionKey(_)
        ))
    ));

    let mut invalid_key = base.clone();
    invalid_key
        .extensions
        .insert("bad\nkey".to_owned(), json!(1));
    let error = invalid_key.validate().expect_err("invalid extension key");
    assert_eq!(
        error,
        ConfigValidationError::InvalidMetadataKey("bad\nkey".to_owned())
    );

    let mut mismatch = base.clone();
    mismatch.preset = mismatch
        .preset
        .associated_with(WorkspaceId::new("another-workspace").expect("valid workspace id"));
    let error = mismatch.validate().expect_err("association mismatch");
    assert_eq!(
        error,
        ConfigValidationError::Domain(DomainError::WorkspaceAssociationMismatch {
            document: WorkspaceId::new("another-workspace").unwrap(),
            workspace: WorkspaceId::default(),
        })
    );
    assert!(matches!(
        encode_config_v1(&mismatch),
        Err(StoreError::ConfigValidation(_))
    ));

    let mut bad_version = base;
    bad_version.schema_version = 2;
    assert!(matches!(
        bad_version.validate(),
        Err(ConfigValidationError::UnsupportedSchemaVersion { found: 2 })
    ));
}

#[test]
fn v1_reserved_key_collision_in_raw_json_is_rejected() {
    // A top-level extension cannot shadow a reserved V1 key because the JSON
    // document contains that key only once; if the required field is missing
    // the document fails structurally rather than being reinterpreted.
    let dir = TempDir::new("unknown-v1-collision");
    let (target, mut value) = {
        let (t, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
        migrate_config(&t).expect("seed V1");
        let v: Value = serde_json::from_slice(&fs::read(&t).unwrap()).unwrap();
        (t, v)
    };
    value.as_object_mut().unwrap().remove("master");
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&target, &bytes).expect("write V1 without master");
    let error = inspect_config(&target).expect_err("missing required field");
    assert!(
        matches!(error, StoreError::InvalidStructure { .. }),
        "{error}"
    );
    assert_eq!(fs::read(&target).unwrap(), bytes);
}

#[test]
fn legacy_preset_inner_unknown_fields_remain_lossy_per_contract() {
    // Documented limitation: unknown fields *inside* the legacy `preset`
    // object are dropped by the legacy `Preset` serde contract. The store
    // detects and reports them and keeps the raw source in its backup.
    let dir = TempDir::new("unknown-legacy-body");
    let (target, original) = copy_fixture(&dir, "legacy-config-v0-unknown-fields.json");
    let text = fixture_text("legacy-config-v0-unknown-fields.json");
    assert!(text.contains("future_preset"));

    let report = migrate_config(&target).expect("migrate");
    let backup = report.backup.expect("backup");
    assert_eq!(fs::read(&backup.backup).expect("backup bytes"), original);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.path == "preset.future_preset")
    );
    let v1_text = String::from_utf8(fs::read(&target).unwrap()).unwrap();
    assert!(!v1_text.contains("future_preset"));
    assert_eq!(report.action, MigrationAction::MigratedV0ToV1);
}

#[test]
fn legacy_fixture_without_unknown_fields_has_no_unknown_reports() {
    let dir = TempDir::new("unknown-none");
    let (target, _) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let inspection = inspect_config(&target).expect("inspect");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert!(inspection.unknown_fields.is_empty());
    assert!(inspection.warnings.is_empty());
    let bytes = fixture_bytes("legacy-config-v0-all-kinds.json");
    assert!(!bytes.is_empty());
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
}
