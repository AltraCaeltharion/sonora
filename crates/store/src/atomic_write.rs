//! Atomic configuration writes.
//!
//! The implementation writes a uniquely named temporary file in the same
//! directory as the target, flushes and `fsync`s it, preserves existing target
//! permissions, renames it over the target, and best-effort `fsync`s the
//! parent directory. It refuses to follow or replace symlink targets.
//!
//! Atomicity relies on `rename(2)` on a POSIX filesystem in the same mounted
//! filesystem. A filesystem that does not provide atomic replace or durable
//! `fsync` cannot be guaranteed by this layer; those limitations are
//! documented in the Phase 2.2 evidence.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::StoreError;
use crate::paths::parent_dir;

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
const MAX_TEMP_ATTEMPTS: u32 = 256;

/// Result of a successful atomic write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtomicWriteOutcome {
    pub path: PathBuf,
    pub bytes_written: u64,
    /// `true` when the target did not exist before the write.
    pub created: bool,
}

/// Atomically create or replace `path` with `data`.
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<AtomicWriteOutcome, StoreError> {
    let mut no_fault = |_: &Path| Ok(());
    atomic_write_impl(path, data, None, &mut no_fault)
}

/// Atomically replace `path` only if its current bytes still equal `expected`.
///
/// This is a best-effort optimistic guard against overwriting a concurrent
/// modification. It compares bytes before creating the temporary file and
/// again immediately before `rename`; the final check followed by `rename` is
/// still a small race window because POSIX `rename` has no compare-and-swap.
pub fn replace_if_unchanged(
    path: &Path,
    data: &[u8],
    expected: &[u8],
) -> Result<AtomicWriteOutcome, StoreError> {
    let mut no_fault = |_: &Path| Ok(());
    atomic_write_impl(path, data, Some(expected), &mut no_fault)
}

fn atomic_write_impl(
    path: &Path,
    data: &[u8],
    expected: Option<&[u8]>,
    before_rename: &mut dyn FnMut(&Path) -> Result<(), StoreError>,
) -> Result<AtomicWriteOutcome, StoreError> {
    let file_name = path
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| StoreError::InvalidTargetPath(path.to_path_buf()))?;
    let parent = parent_dir(path);

    // Inspect the target without following a final symlink.
    let target_permissions = match fs::symlink_metadata(path) {
        Ok(metadata) => {
            let file_type = metadata.file_type();
            if file_type.is_symlink() {
                return Err(StoreError::SymlinkTarget(path.to_path_buf()));
            }
            if !file_type.is_file() {
                return Err(StoreError::NotRegularFile(path.to_path_buf()));
            }
            Some(metadata.permissions())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(StoreError::io("inspect target", path, error)),
    };
    let existed = target_permissions.is_some();

    if expected.is_some() {
        check_expected_bytes(path, expected)?;
    }

    let (temp_path, mut file) = create_temp_file(parent, file_name)?;

    let write_result = (|| -> Result<(), StoreError> {
        file.write_all(data)
            .map_err(|error| StoreError::io("write temporary file", &temp_path, error))?;
        file.flush()
            .map_err(|error| StoreError::io("flush temporary file", &temp_path, error))?;
        if let Some(permissions) = target_permissions.clone() {
            file.set_permissions(permissions).map_err(|error| {
                StoreError::io("preserve target permissions", &temp_path, error)
            })?;
        }
        file.sync_all()
            .map_err(|error| StoreError::io("sync temporary file", &temp_path, error))?;
        Ok(())
    })();
    drop(file);

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    if let Err(error) = before_rename(&temp_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    if let Err(error) = check_expected_bytes(path, expected) {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }

    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(StoreError::io(
            "rename temporary file into place",
            path,
            error,
        ));
    }

    sync_parent_directory(parent)?;

    Ok(AtomicWriteOutcome {
        path: path.to_path_buf(),
        bytes_written: data.len() as u64,
        created: !existed,
    })
}

fn create_temp_file(
    parent: &Path,
    file_name: &std::ffi::OsStr,
) -> Result<(PathBuf, File), StoreError> {
    let pid = std::process::id();
    for _ in 0..MAX_TEMP_ATTEMPTS {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let mut candidate_name = OsString::from(".");
        candidate_name.push(file_name);
        candidate_name.push(format!(".tmp.{pid}.{sequence}"));
        let candidate = parent.join(candidate_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(StoreError::io("create temporary file", candidate, error)),
        }
    }
    Err(StoreError::BackupNamingExhausted(parent.join(file_name)))
}

fn check_expected_bytes(path: &Path, expected: Option<&[u8]>) -> Result<(), StoreError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    match fs::read(path) {
        Ok(current) if current == expected => Ok(()),
        Ok(_) => Err(StoreError::ConcurrentModification(path.to_path_buf())),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Err(StoreError::ConcurrentModification(path.to_path_buf()))
        }
        Err(error) => Err(StoreError::io(
            "read target for concurrency check",
            path,
            error,
        )),
    }
}

pub(crate) fn sync_parent_directory(parent: &Path) -> Result<(), StoreError> {
    let directory = File::open(parent)
        .map_err(|error| StoreError::io("open parent directory for sync", parent, error))?;
    match directory.sync_all() {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::InvalidInput | ErrorKind::Unsupported
            ) =>
        {
            // Some filesystems do not support syncing directories.
            Ok(())
        }
        Err(error) => Err(StoreError::io("sync parent directory", parent, error)),
    }
}

/// Permissions helper used by tests and available for callers that inspect
/// preserved permissions without duplicating platform imports.
#[cfg(unix)]
pub fn file_permissions(path: &Path) -> Result<Permissions, StoreError> {
    fs::metadata(path)
        .map(|metadata| metadata.permissions())
        .map_err(|error| StoreError::io("read file permissions", path, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "sonora-store-atomic-unit-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn temp_entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .expect("read temp dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn failure_before_rename_cleans_temp_and_keeps_old_target() {
        let dir = temp_dir("fault");
        let target = dir.join("config.json");
        std::fs::write(&target, b"old-content").expect("seed target");

        let mut failing = |_temp: &Path| -> Result<(), StoreError> {
            Err(StoreError::ConcurrentModification(target.clone()))
        };
        let result = atomic_write_impl(&target, b"new-content", None, &mut failing);
        assert!(matches!(result, Err(StoreError::ConcurrentModification(_))));
        assert_eq!(std::fs::read(&target).expect("read target"), b"old-content");
        assert_eq!(temp_entries(&dir), vec!["config.json".to_owned()]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normal_replace_leaves_no_temporary_file() {
        let dir = temp_dir("normal");
        let target = dir.join("config.json");
        std::fs::write(&target, b"old").expect("seed target");
        let outcome = atomic_write(&target, b"new").expect("atomic write");
        assert!(!outcome.created);
        assert_eq!(std::fs::read(&target).expect("read target"), b"new");
        assert_eq!(temp_entries(&dir), vec!["config.json".to_owned()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
