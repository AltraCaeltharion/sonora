//! XDG Base Directory resolution for SONORA data.
//!
//! Paths are resolved from environment values; no host-specific directory is
//! hardcoded and no directory is created on resolution. Tests use the
//! injectable [`StorePaths::from_env`] so they never depend on or modify the
//! real user configuration.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::StoreError;

/// Application directory name below the XDG base directories.
pub const APP_DIR: &str = "sonora";

/// Legacy configuration file name inside the SONORA config directory.
pub const CONFIG_FILE_NAME: &str = "config.json";

/// Resolved XDG directories owned by SONORA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub state_dir: PathBuf,
}

impl StorePaths {
    /// Resolve paths from the current process environment.
    pub fn discover() -> Result<Self, StoreError> {
        Self::from_env(|key| std::env::var_os(key))
    }

    /// Resolve paths from an arbitrary environment lookup.
    ///
    /// Per the XDG Base Directory specification, empty or relative XDG
    /// variables are ignored and the corresponding `$HOME` fallback is used.
    /// The fallbacks are:
    ///
    /// - config: `$HOME/.config/sonora`
    /// - data: `$HOME/.local/share/sonora`
    /// - state: `$HOME/.local/state/sonora`
    ///
    /// If a fallback is needed and `HOME` is missing or empty, resolution
    /// fails instead of silently picking a working-directory-relative path.
    pub fn from_env<F>(lookup: F) -> Result<Self, StoreError>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let home = lookup("HOME").filter(|value| !value.is_empty());
        let xdg = |key: &str| -> Option<PathBuf> {
            let value = lookup(key)?;
            let path = PathBuf::from(value);
            if path.as_os_str().is_empty() || !path.is_absolute() {
                None
            } else {
                Some(path)
            }
        };

        let home_base = |suffix: &[&str]| -> Result<PathBuf, StoreError> {
            let home = home.as_ref().ok_or(StoreError::MissingHomeDirectory)?;
            let mut base = PathBuf::from(home);
            for part in suffix {
                base.push(part);
            }
            Ok(base)
        };

        let config_home = match xdg("XDG_CONFIG_HOME") {
            Some(path) => path,
            None => home_base(&[".config"])?,
        };
        let data_home = match xdg("XDG_DATA_HOME") {
            Some(path) => path,
            None => home_base(&[".local", "share"])?,
        };
        let state_home = match xdg("XDG_STATE_HOME") {
            Some(path) => path,
            None => home_base(&[".local", "state"])?,
        };

        Ok(Self {
            config_dir: config_home.join(APP_DIR),
            data_dir: data_home.join(APP_DIR),
            state_dir: state_home.join(APP_DIR),
        })
    }

    /// Path of the legacy-compatible `config.json` file.
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join(CONFIG_FILE_NAME)
    }
}

/// Whether the XDG variable name is one of the three supported variables.
pub fn is_xdg_variable(name: &str) -> bool {
    matches!(name, "XDG_CONFIG_HOME" | "XDG_DATA_HOME" | "XDG_STATE_HOME")
}

/// Return the parent directory of `path`, or `.` for a bare file name.
pub(crate) fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}
