//! Corrupt, malformed, unsupported and inaccessible configuration tests.
//!
//! None of these cases may silently fall back to defaults, be rewritten, or
//! produce a backup or migrated file.

mod common;

use std::fs;

use serde_json::{Value, json};

use sonora_store::{
    ConfigCondition, ConfigFormat, LoadedConfig, StoreError, inspect_config, load_config,
    migrate_config, restore_config_backup, validate_config,
};

use common::{
    TempDir, backups_in, copy_fixture, entry_names, fixture_bytes, set_mode, temp_files_in,
    write_file,
};

fn assert_untouched(path: &std::path::Path, original: &[u8], dir: &TempDir) {
    assert_eq!(fs::read(path).expect("read source"), original);
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
    assert!(backups_in(dir.path()).is_empty());
    assert!(temp_files_in(dir.path()).is_empty());
}

fn make_valid_v1(dir: &TempDir) -> (std::path::PathBuf, Value) {
    let (target, _) = copy_fixture(dir, "legacy-config-v0-all-kinds.json");
    migrate_config(&target).expect("seed V1 through migration");
    let value: Value =
        serde_json::from_slice(&fs::read(&target).expect("read seeded V1")).expect("parse V1");
    (target, value)
}

#[test]
fn invalid_json_is_rejected_and_never_rewritten() {
    let dir = TempDir::new("corrupt-json");
    let bytes = b"{ \"preset\": {\"name\": \"Broken\", ";
    let target = write_file(&dir, "config.json", bytes);

    let error = inspect_config(&target).expect_err("inspect invalid JSON");
    assert!(matches!(error, StoreError::InvalidJson { .. }), "{error}");
    assert!(matches!(
        load_config(&target),
        Err(StoreError::InvalidJson { .. })
    ));
    assert!(matches!(
        validate_config(&target),
        Err(StoreError::InvalidJson { .. })
    ));
    assert!(matches!(
        migrate_config(&target),
        Err(StoreError::InvalidJson { .. })
    ));
    assert_untouched(&target, bytes, &dir);
}

#[test]
fn empty_and_whitespace_files_are_not_treated_as_defaults() {
    for (index, bytes) in [&b""[..], &b" \n\t\r\n"[..]].into_iter().enumerate() {
        let dir = TempDir::new(&format!("corrupt-empty-{index}"));
        let target = write_file(&dir, "config.json", bytes);

        for result in [
            inspect_config(&target).map(|_| ()),
            load_config(&target).map(|_| ()),
            validate_config(&target).map(|_| ()),
            migrate_config(&target).map(|_| ()),
        ] {
            let error = result.expect_err("empty config must fail");
            assert!(matches!(error, StoreError::EmptyConfig(_)), "{error}");
        }
        assert_untouched(&target, bytes, &dir);
    }
}

#[test]
fn truncated_legacy_file_is_rejected_as_invalid_json() {
    let dir = TempDir::new("corrupt-truncated");
    let full = fixture_bytes("legacy-config-v0-all-kinds.json");
    let truncated = &full[..full.len() / 2];
    let target = write_file(&dir, "config.json", truncated);

    let error = migrate_config(&target).expect_err("truncated file must fail");
    assert!(matches!(error, StoreError::InvalidJson { .. }), "{error}");
    assert_untouched(&target, truncated, &dir);
}

#[test]
fn missing_required_fields_are_structural_errors_not_defaults() {
    let cases: &[(&str, &[u8])] = &[
        ("empty-object", b"{}"),
        (
            "legacy-without-preset",
            br#"{"pads": [], "master": 1.0, "monitor": {"mode": "off", "gain": 0.5, "shape": "sine", "frequency": 440.0}}"#,
        ),
        (
            "v1-without-monitor",
            br#"{"schema_version": 1, "workspace": {}, "preset": {}, "pads": [], "master": 1.0}"#,
        ),
    ];

    for (label, bytes) in cases {
        let dir = TempDir::new(&format!("corrupt-missing-{label}"));
        let target = write_file(&dir, "config.json", bytes);

        let error = inspect_config(&target).expect_err("missing fields must fail");
        assert!(
            matches!(error, StoreError::InvalidStructure { .. }),
            "{label}: {error}"
        );
        let migrate_error = migrate_config(&target).expect_err("must not migrate");
        assert!(
            matches!(migrate_error, StoreError::InvalidStructure { .. }),
            "{label}: {migrate_error}"
        );
        assert_untouched(&target, bytes, &dir);
    }
}

#[test]
fn wrong_field_types_are_structural_errors() {
    let dir = TempDir::new("corrupt-types");
    let mut value: Value =
        serde_json::from_slice(&fixture_bytes("legacy-config-v0-minimal.json")).unwrap();
    value["master"] = json!("loud");
    let bytes = serde_json::to_vec(&value).unwrap();
    let target = write_file(&dir, "config.json", &bytes);

    let error = load_config(&target).expect_err("wrong master type must fail");
    match error {
        StoreError::InvalidStructure { path, message } => {
            assert_eq!(path, target);
            assert!(
                message.contains("master") || message.contains("invalid type"),
                "{message}"
            );
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_untouched(&target, &bytes, &dir);

    let dir_v1 = TempDir::new("corrupt-types-v1");
    let (target_v1, mut v1_value) = make_valid_v1(&dir_v1);
    v1_value["pads"] = json!("none");
    let v1_bytes = serde_json::to_vec(&v1_value).unwrap();
    fs::write(&target_v1, &v1_bytes).expect("write bad V1");
    let error = load_config(&target_v1).expect_err("wrong pads type must fail");
    assert!(
        matches!(error, StoreError::InvalidStructure { .. }),
        "{error}"
    );
    assert_eq!(fs::read(&target_v1).unwrap(), v1_bytes);
}

#[test]
fn unsupported_and_invalid_schema_versions_are_structured_errors() {
    let cases: &[(&str, Value, u64)] = &[
        ("future", json!({"schema_version": 2}), 2),
        ("far-future", json!({"schema_version": 99}), 99),
        ("zero", json!({"schema_version": 0}), 0),
    ];
    for (label, value, found) in cases {
        let dir = TempDir::new(&format!("corrupt-version-{label}"));
        let bytes = serde_json::to_vec(value).unwrap();
        let target = write_file(&dir, "config.json", &bytes);

        let error = inspect_config(&target).expect_err("unsupported version");
        match error {
            StoreError::UnsupportedVersion { found: got, .. } => assert_eq!(got, *found),
            other => panic!("{label}: unexpected error: {other}"),
        }
        assert!(matches!(
            migrate_config(&target),
            Err(StoreError::UnsupportedVersion { .. })
        ));
        assert_untouched(&target, &bytes, &dir);
    }

    let invalid: &[(&str, Value)] = &[
        ("negative", json!({"schema_version": -1})),
        ("string", json!({"schema_version": "1"})),
        ("float", json!({"schema_version": 1.5})),
        ("boolean", json!({"schema_version": true})),
        ("null", json!({"schema_version": null})),
        ("array", json!({"schema_version": [1]})),
    ];
    for (label, value) in invalid {
        let dir = TempDir::new(&format!("corrupt-version-invalid-{label}"));
        let bytes = serde_json::to_vec(value).unwrap();
        let target = write_file(&dir, "config.json", &bytes);

        let error = inspect_config(&target).expect_err("invalid version type");
        assert!(
            matches!(error, StoreError::InvalidSchemaVersion { .. }),
            "{label}: {error}"
        );
        assert_untouched(&target, &bytes, &dir);
    }
}

#[test]
fn root_value_must_be_a_json_object() {
    for (label, bytes) in [
        ("array", b"[]".as_slice()),
        ("string", b"\"config\""),
        ("null", b"null"),
    ] {
        let dir = TempDir::new(&format!("corrupt-root-{label}"));
        let target = write_file(&dir, "config.json", bytes);
        let error = inspect_config(&target).expect_err("non-object root");
        match error {
            StoreError::InvalidStructure { message, .. } => {
                assert!(message.contains("object"), "{label}: {message}");
            }
            other => panic!("{label}: unexpected error: {other}"),
        }
        assert_untouched(&target, bytes, &dir);
    }
}

#[test]
fn invalid_v1_domain_values_are_rejected_before_any_write() {
    let dir = TempDir::new("corrupt-v1-domain");
    let (target, mut value) = make_valid_v1(&dir);
    value["workspace"]["name"] = json!("   ");
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&target, &bytes).expect("write invalid workspace");

    let error = inspect_config(&target).expect_err("invalid workspace name");
    match error {
        StoreError::InvalidStructure { message, .. } => {
            assert!(
                message.contains("workspace") || message.contains("name"),
                "{message}"
            );
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(fs::read(&target).unwrap(), bytes);

    let dir_mismatch = TempDir::new("corrupt-v1-mismatch");
    let (target_mismatch, mut value) = make_valid_v1(&dir_mismatch);
    value["preset"]["workspace_id"] = json!("another-workspace");
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&target_mismatch, &bytes).expect("write mismatched association");
    let error = inspect_config(&target_mismatch).expect_err("workspace mismatch");
    assert!(
        matches!(error, StoreError::InvalidStructure { .. }),
        "{error}"
    );
    assert_eq!(fs::read(&target_mismatch).unwrap(), bytes);

    let dir_preset = TempDir::new("corrupt-v1-preset-version");
    let (target_preset, mut value) = make_valid_v1(&dir_preset);
    value["preset"]["schema_version"] = json!(2);
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&target_preset, &bytes).expect("write invalid preset document version");
    let error = inspect_config(&target_preset).expect_err("preset version mismatch");
    assert!(
        matches!(error, StoreError::InvalidStructure { .. }),
        "{error}"
    );
    assert_eq!(fs::read(&target_preset).unwrap(), bytes);
}

#[test]
fn v1_without_top_level_schema_version_is_not_silently_downgraded() {
    let dir = TempDir::new("corrupt-v1-no-version");
    let (target, mut value) = make_valid_v1(&dir);
    let root = value.as_object_mut().expect("V1 object");
    root.remove("schema_version");
    let bytes = serde_json::to_vec(&value).unwrap();
    fs::write(&target, &bytes).expect("write versionless V1");

    let error = inspect_config(&target).expect_err("versionless V1 must not parse as valid V0");
    assert!(
        matches!(error, StoreError::InvalidStructure { .. }),
        "{error}"
    );
    assert_eq!(fs::read(&target).unwrap(), bytes);
    assert!(
        backups_in(dir.path()).len() <= 1,
        "only the seed backup exists"
    );
}

#[cfg(unix)]
#[test]
fn permission_denied_is_reported_and_never_rewritten() {
    let dir = TempDir::new("corrupt-permission");
    let (target, original) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    set_mode(&target, 0o000);

    let error = load_config(&target).expect_err("unreadable file must fail");
    match error {
        StoreError::Io {
            operation,
            path,
            source,
        } => {
            assert_eq!(operation, "read configuration");
            assert_eq!(path, target);
            assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
        }
        other => panic!("unexpected error: {other}"),
    }
    let error = migrate_config(&target).expect_err("unreadable file cannot migrate");
    assert!(matches!(error, StoreError::Io { .. }), "{error}");

    set_mode(&target, 0o644);
    assert_eq!(fs::read(&target).expect("read source"), original);
    assert!(backups_in(dir.path()).is_empty());
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn directory_in_place_of_config_is_an_io_error() {
    let dir = TempDir::new("corrupt-directory");
    let target = dir.join("config.json");
    fs::create_dir(&target).expect("create directory target");

    let error = inspect_config(&target).expect_err("directory is not a file");
    match error {
        StoreError::Io {
            operation, path, ..
        } => {
            assert_eq!(operation, "read configuration");
            assert_eq!(path, target);
        }
        other => panic!("unexpected error: {other}"),
    }
    assert!(matches!(
        migrate_config(&target),
        Err(StoreError::Io { .. })
    ));
    assert!(target.is_dir());
    assert!(backups_in(dir.path()).is_empty());
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn recovery_path_is_explicit_and_corrupt_target_is_preserved() {
    let dir = TempDir::new("corrupt-recovery");
    let original = fixture_bytes("legacy-config-v0-minimal.json");
    let backup = write_file(&dir, "config.json.bak", &original);
    let corrupt = b"{ definitely not json";
    let target = write_file(&dir, "config.json", corrupt);

    let outcome = restore_config_backup(&backup, &target).expect("restore explicit backup");
    assert_eq!(fs::read(&target).expect("restored target"), original);
    let safety = outcome
        .safety_backup
        .expect("corrupt target backed up first");
    assert_eq!(fs::read(&safety).expect("safety backup"), corrupt);
    assert_eq!(
        fs::read(&backup).expect("source backup untouched"),
        original
    );

    let inspection = inspect_config(&target).expect("inspect restored");
    assert_eq!(inspection.condition, ConfigCondition::Valid);
    assert_eq!(inspection.format, Some(ConfigFormat::LegacyV0));
    let LoadedConfig::LegacyV0(loaded) = load_config(&target).expect("load restored") else {
        panic!("expected V0 after restore");
    };
    assert_eq!(loaded.preset.name, "Default");
    assert_eq!(backups_in(dir.path()).len(), 2);
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn empty_backup_is_reported_as_corrupt_backup() {
    let dir = TempDir::new("corrupt-empty-backup");
    let target = write_file(&dir, "config.json", b"{\"keep\": true}\n");
    let backup = write_file(&dir, "config.json.bak", b"");

    let error = restore_config_backup(&backup, &target).expect_err("empty backup must fail");
    match error {
        StoreError::CorruptBackup { path, reason } => {
            assert_eq!(path, backup);
            assert!(reason.contains("empty"), "{reason}");
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(fs::read(&target).unwrap(), b"{\"keep\": true}\n");
    assert!(temp_files_in(dir.path()).is_empty());
    assert_eq!(
        entry_names(dir.path()),
        vec!["config.json", "config.json.bak"]
    );
}
