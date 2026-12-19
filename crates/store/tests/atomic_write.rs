//! Atomic write integration tests.

mod common;

use std::fs;

use sonora_store::{StoreError, atomic_write, replace_if_unchanged};

use common::{TempDir, entry_names, temp_files_in};

#[test]
fn atomic_write_creates_target_and_leaves_no_temporary_file() {
    let dir = TempDir::new("atomic-create");
    let target = dir.join("config.json");

    let outcome = atomic_write(&target, b"{\"v\":1}\n").expect("atomic create");
    assert!(outcome.created);
    assert_eq!(outcome.bytes_written, 8);
    assert_eq!(fs::read(&target).expect("read target"), b"{\"v\":1}\n");
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn atomic_write_replaces_existing_target() {
    let dir = TempDir::new("atomic-replace");
    let target = dir.join("config.json");
    fs::write(&target, b"old").expect("seed target");

    let outcome = atomic_write(&target, b"new-content").expect("atomic replace");
    assert!(!outcome.created);
    assert_eq!(outcome.bytes_written, 11);
    assert_eq!(fs::read(&target).expect("read target"), b"new-content");
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
}

#[test]
fn replace_if_unchanged_succeeds_for_matching_bytes() {
    let dir = TempDir::new("atomic-guard-ok");
    let target = dir.join("config.json");
    fs::write(&target, b"expected").expect("seed target");

    let outcome =
        replace_if_unchanged(&target, b"replacement", b"expected").expect("guarded write");
    assert!(!outcome.created);
    assert_eq!(fs::read(&target).expect("read target"), b"replacement");
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn replace_if_unchanged_rejects_changed_or_missing_target() {
    let dir = TempDir::new("atomic-guard-fail");
    let target = dir.join("config.json");
    fs::write(&target, b"changed-by-someone-else").expect("seed target");

    let error = replace_if_unchanged(&target, b"replacement", b"expected")
        .expect_err("stale precondition must fail");
    assert!(matches!(error, StoreError::ConcurrentModification(_)));
    assert_eq!(
        fs::read(&target).expect("read target"),
        b"changed-by-someone-else"
    );
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);

    let missing = dir.join("missing.json");
    let error = replace_if_unchanged(&missing, b"replacement", b"expected")
        .expect_err("missing guarded target must fail");
    assert!(matches!(error, StoreError::ConcurrentModification(_)));
    assert!(!missing.exists());
    assert!(temp_files_in(dir.path()).is_empty());
}

#[test]
fn atomic_write_refuses_directory_target() {
    let dir = TempDir::new("atomic-dir");
    let target = dir.join("config.json");
    fs::create_dir(&target).expect("create target directory");

    let error = atomic_write(&target, b"data").expect_err("directory target must fail");
    assert!(matches!(error, StoreError::NotRegularFile(_)));
    assert!(target.is_dir());
    assert!(temp_files_in(dir.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn atomic_write_refuses_symlink_target_without_following_it() {
    use std::os::unix::fs::symlink;

    let dir = TempDir::new("atomic-symlink");
    let real = dir.join("real.json");
    fs::write(&real, b"real-content").expect("seed real file");
    let link = dir.join("config.json");
    symlink(&real, &link).expect("create symlink");

    let error = atomic_write(&link, b"new-content").expect_err("symlink target must fail");
    assert!(matches!(error, StoreError::SymlinkTarget(_)));
    assert!(
        fs::symlink_metadata(&link)
            .expect("symlink metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&real).expect("read real file"), b"real-content");
    assert!(temp_files_in(dir.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn atomic_write_preserves_existing_target_permissions() {
    use common::{file_mode, set_mode};

    let dir = TempDir::new("atomic-perms");
    let target = dir.join("config.json");
    fs::write(&target, b"old").expect("seed target");
    set_mode(&target, 0o600);

    atomic_write(&target, b"new").expect("replace target");
    assert_eq!(file_mode(&target), 0o600);
    assert_eq!(fs::read(&target).expect("read target"), b"new");
}

#[cfg(unix)]
#[test]
fn atomic_write_failure_in_readonly_directory_keeps_old_target_and_cleans_temp() {
    use common::set_mode;

    let dir = TempDir::new("atomic-readonly");
    let target = dir.join("config.json");
    fs::write(&target, b"old").expect("seed target");
    set_mode(dir.path(), 0o555);

    let result = atomic_write(&target, b"new");
    set_mode(dir.path(), 0o755);
    assert!(result.is_err(), "write in read-only directory must fail");
    assert_eq!(fs::read(&target).expect("read old target"), b"old");
    assert_eq!(entry_names(dir.path()), vec!["config.json".to_owned()]);
    assert!(temp_files_in(dir.path()).is_empty());
}
