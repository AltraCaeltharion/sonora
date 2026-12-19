//! Byte-identical configuration backups.
//!
//! Backup names are deterministic candidates derived from the source file
//! name: `<name>.bak`, then `<name>.bak.<UTC timestamp>`, then additional
//! numeric suffixes to avoid collisions. Files are opened with `create_new`
//! so an existing backup is never overwritten. Partial backup files are
//! removed if writing or verification fails.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::atomic_write::sync_parent_directory;
use crate::error::StoreError;
use crate::paths::parent_dir;

const MAX_BACKUP_CANDIDATES: usize = 10_000;

/// Metadata of a newly created backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRecord {
    pub source: PathBuf,
    pub backup: PathBuf,
    pub bytes: u64,
}

/// Result of comparing a source file with a backup file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupVerification {
    pub identical: bool,
    pub source_bytes: u64,
    pub backup_bytes: u64,
}

/// Create a new byte-identical backup next to `source`.
pub fn create_backup(source: &Path) -> Result<BackupRecord, StoreError> {
    let bytes = fs::read(source).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            StoreError::NotFound(source.to_path_buf())
        } else {
            StoreError::io("read source for backup", source, error)
        }
    })?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let stamp = format_backup_timestamp(now);
    let file_name = source
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| StoreError::InvalidTargetPath(source.to_path_buf()))?;
    let parent = parent_dir(source);

    for index in 0..MAX_BACKUP_CANDIDATES {
        let candidate = parent.join(backup_candidate_name(file_name, &stamp, index));
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(StoreError::io("create backup", candidate, error)),
        };

        let write_result = (|| -> Result<(), StoreError> {
            file.write_all(&bytes)
                .map_err(|error| StoreError::io("write backup", &candidate, error))?;
            file.flush()
                .map_err(|error| StoreError::io("flush backup", &candidate, error))?;
            file.sync_all()
                .map_err(|error| StoreError::io("sync backup", &candidate, error))?;
            Ok(())
        })();
        drop(file);

        if let Err(error) = write_result {
            let _ = fs::remove_file(&candidate);
            return Err(error);
        }

        let stored = fs::read(&candidate)
            .map_err(|error| StoreError::io("verify backup readback", &candidate, error))?;
        if stored != bytes {
            let _ = fs::remove_file(&candidate);
            return Err(StoreError::BackupVerificationFailed {
                source_path: source.to_path_buf(),
                backup: candidate,
            });
        }

        sync_parent_directory(parent)?;
        return Ok(BackupRecord {
            source: source.to_path_buf(),
            backup: candidate,
            bytes: bytes.len() as u64,
        });
    }

    Err(StoreError::BackupNamingExhausted(source.to_path_buf()))
}

/// Compare a source and backup file byte-for-byte.
pub fn verify_backup(source: &Path, backup: &Path) -> Result<BackupVerification, StoreError> {
    let source_bytes = fs::read(source)
        .map_err(|error| StoreError::io("read source for verification", source, error))?;
    let backup_bytes = fs::read(backup)
        .map_err(|error| StoreError::io("read backup for verification", backup, error))?;
    Ok(BackupVerification {
        identical: source_bytes == backup_bytes,
        source_bytes: source_bytes.len() as u64,
        backup_bytes: backup_bytes.len() as u64,
    })
}

/// Format Unix seconds as `YYYYMMDDTHHMMSS` in UTC without external crates.
pub fn format_backup_timestamp(unix_seconds: u64) -> String {
    let days = (unix_seconds / 86_400) as i64;
    let second_of_day = unix_seconds % 86_400;
    let hour = second_of_day / 3_600;
    let minute = (second_of_day % 3_600) / 60;
    let second = second_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    // Howard Hinnant's proleptic Gregorian calendar conversion.
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn backup_candidate_name(file_name: &OsStr, stamp: &str, index: usize) -> OsString {
    let mut name = OsString::from(file_name);
    name.push(".bak");
    match index {
        0 => {}
        1 => {
            name.push(".");
            name.push(stamp);
        }
        counter => {
            name.push(".");
            name.push(stamp);
            name.push(".");
            name.push(counter.to_string());
        }
    }
    name
}
