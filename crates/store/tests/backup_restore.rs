//! Backup creation, verification, naming and restore tests.

mod common;

use std::fs;

use sonora_store::{
    StoreError, create_backup, dry_run_migration, format_backup_timestamp, migrate_config,
    restore_config_backup, verify_backup,
};

use common::{TempDir, backups_in, copy_fixture, entry_names, temp_files_in, write_file};

#[test]
fn backup_is_byte_identical_and_verifies() {
    let dir = TempDir::new("backup-identical");
    let source = dir.join("config.json");
    let bytes = b"{\"preset\":\"legacy\",\"master\":1.0}\n";
    fs::write(&source, bytes).expect("seed source");

    let record = create_backup(&source).expect("create backup");
    assert_eq!(record.source, source);
    assert_eq!(record.backup, dir.join("config.json.bak"));
    assert_eq!(record.bytes, bytes.len() as u64);
    assert_eq!(fs::read(&record.backup).expect("read backup"), bytes);

    let verification = verify_backup(&source, &record.backup).expect("verify backup");
    assert!(verification.identical);
    assert_eq!(verification.source_bytes, bytes.len() as u64);
    assert_eq!(verification.backup_bytes, bytes.len() as u64);
}

#[test]
fn backups_are_unique_and_never_overwrite_existing_files() {
    let dir = TempDir::new("backup-unique");
    let source = dir.join("config.json");
    fs::write(&source, b"original").expect("seed source");

    let first = create_backup(&source).expect("first backup");
    assert_eq!(
        first.backup.file_name().and_then(|name| name.to_str()),
        Some("config.json.bak")
    );
    // Mutate the first backup to prove a later backup never reuses/overwrites it.
    fs::write(&first.backup, b"sentinel-first").expect("mutate first backup");

    fs::write(&source, b"second-version").expect("update source");
    let second = create_backup(&source).expect("second backup");
    assert_ne!(second.backup, first.backup);
    assert_eq!(
        fs::read(&first.backup).expect("first backup"),
        b"sentinel-first"
    );
    assert_eq!(
        fs::read(&second.backup).expect("second backup"),
        b"second-version"
    );
    let second_name = second.backup.file_name().unwrap().to_string_lossy();
    assert!(second_name.starts_with("config.json.bak."));
    assert_eq!(second_name.len(), "config.json.bak.".len() + 15);

    fs::write(&source, b"third-version").expect("update source again");
    let third = create_backup(&source).expect("third backup");
    assert_ne!(third.backup, first.backup);
    assert_ne!(third.backup, second.backup);
    assert_eq!(
        fs::read(&second.backup).expect("second backup"),
        b"second-version"
    );
    assert_eq!(
        fs::read(&third.backup).expect("third backup"),
        b"third-version"
    );
    let third_name = third.backup.file_name().unwrap().to_string_lossy();
    assert!(third_name.starts_with("config.json.bak."));
    assert!(third_name.ends_with(".2"));
}

#[test]
fn verify_backup_detects_byte_mismatch() {
    let dir = TempDir::new("backup-mismatch");
    let source = write_file(&dir, "config.json", b"original");
    let record = create_backup(&source).expect("create backup");
    fs::write(&source, b"changed").expect("mutate source");

    let verification = verify_backup(&source, &record.backup).expect("verify mismatch");
    assert!(!verification.identical);
    assert_eq!(verification.source_bytes, 7);
    assert_eq!(verification.backup_bytes, 8);
}

#[test]
fn backup_preserves_unknown_and_binary_bytes_verbatim() {
    let dir = TempDir::new("backup-binary");
    let source = dir.join("config.json");
    let bytes = vec![0, 1, 2, 255, b'{', b'x', 0];
    fs::write(&source, &bytes).expect("seed binary source");

    let record = create_backup(&source).expect("backup binary");
    assert_eq!(fs::read(&record.backup).expect("read backup"), bytes);
}

#[test]
fn restore_from_backup_replaces_target_atomically_and_preserves_corrupt_target() {
    let dir = TempDir::new("restore-ok");
    let (target, original) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let migration = migrate_config(&target).expect("migrate");
    let backup = migration.backup.expect("migration backup").backup;

    fs::write(&target, b"{ corrupt json").expect("corrupt V1 target");
    let outcome = restore_config_backup(&backup, &target).expect("restore backup");

    assert_eq!(outcome.backup, backup);
    assert_eq!(outcome.target, target);
    assert_eq!(outcome.bytes_restored, original.len() as u64);
    assert_eq!(fs::read(&target).expect("read target"), original);
    assert!(temp_files_in(dir.path()).is_empty());

    let safety = outcome
        .safety_backup
        .expect("safety backup of corrupt target");
    assert_ne!(safety, backup);
    assert_eq!(
        fs::read(&safety).expect("read safety backup"),
        b"{ corrupt json"
    );
    assert!(backups_in(dir.path()).len() >= 2);
}

#[test]
fn restore_accepts_valid_v1_backup() {
    let dir = TempDir::new("restore-v1");
    let (target, _original) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    let backup = migrate_config(&target)
        .expect("migrate")
        .backup
        .expect("backup")
        .backup;
    let v1_bytes = fs::read(&target).expect("read v1 target");
    let v1_copy = write_file(&dir, "v1-copy.json", &v1_bytes);

    let outcome = restore_config_backup(&v1_copy, &target).expect("restore v1 backup");
    let safety = outcome.safety_backup.expect("safety backup");
    assert_eq!(fs::read(&safety).expect("safety"), v1_bytes);
    assert_eq!(fs::read(&target).expect("target"), v1_bytes);
    assert!(backup.exists());
}

#[test]
fn restore_rejects_corrupt_backup_without_touching_target() {
    let dir = TempDir::new("restore-corrupt");
    let target = write_file(&dir, "config.json", b"{\"still\":\"here\"}");
    let corrupt = dir.join("config.json.bak");
    fs::write(&corrupt, b"{not-json").expect("write corrupt backup");

    let error = restore_config_backup(&corrupt, &target).expect_err("corrupt backup must fail");
    assert!(matches!(error, StoreError::CorruptBackup { .. }));
    assert_eq!(
        fs::read(&target).expect("target intact"),
        b"{\"still\":\"here\"}"
    );
    assert_eq!(
        entry_names(dir.path()),
        vec!["config.json", "config.json.bak"]
    );
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn restore_rejects_missing_backup_without_touching_target() {
    let dir = TempDir::new("restore-missing");
    let target = write_file(&dir, "config.json", b"target");
    let missing = dir.join("config.json.bak");

    let error = restore_config_backup(&missing, &target).expect_err("missing backup must fail");
    assert!(matches!(error, StoreError::NotFound(_)));
    assert_eq!(fs::read(&target).expect("target intact"), b"target");
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn corrupt_backup_is_structured_and_never_written_into_target() {
    let dir = TempDir::new("restore-bad-version");
    let target = write_file(&dir, "config.json", b"target-content");
    let backup = write_file(
        &dir,
        "config.json.bak",
        b"{\"schema_version\":99,\"workspace\":{}}",
    );

    let error = restore_config_backup(&backup, &target).expect_err("unsupported backup version");
    match error {
        StoreError::CorruptBackup { path, reason } => {
            assert_eq!(path, backup);
            assert!(reason.contains("unsupported") || reason.contains("schema_version"));
        }
        other => panic!("unexpected error: {other}"),
    }
    assert_eq!(fs::read(&target).expect("target intact"), b"target-content");
}

#[test]
fn backup_timestamp_formatter_is_utc_and_deterministic() {
    assert_eq!(format_backup_timestamp(0), "19700101T000000");
    assert_eq!(format_backup_timestamp(946_684_800), "20000101T000000");
    assert_eq!(format_backup_timestamp(1_797_595_200), "20261218T120000");
    assert_eq!(format_backup_timestamp(951_782_400), "20000229T000000");
}

#[cfg(unix)]
#[test]
fn backup_failure_aborts_migration_before_touching_source() {
    use common::{file_mode, set_mode};

    let dir = TempDir::new("backup-failure");
    let (target, original) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");
    set_mode(dir.path(), 0o555);

    let result = migrate_config(&target);
    set_mode(dir.path(), 0o755);

    assert!(result.is_err(), "backup failure must stop migration");
    assert_eq!(fs::read(&target).expect("source intact"), original);
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
    assert!(backups_in(dir.path()).is_empty());
    assert!(temp_files_in(dir.path()).is_empty());
    assert_eq!(file_mode(&target), 0o644);
}

#[test]
fn dry_run_never_creates_backups() {
    let dir = TempDir::new("backup-dry-run");
    let (target, original) = copy_fixture(&dir, "legacy-config-v0-all-kinds.json");

    let report = dry_run_migration(&target).expect("dry run");
    assert!(!report.written);
    assert!(report.backup.is_none());
    assert_eq!(fs::read(&target).expect("source intact"), original);
    assert!(backups_in(dir.path()).is_empty());
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
}
