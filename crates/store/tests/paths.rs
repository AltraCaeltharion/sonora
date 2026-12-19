//! XDG path resolution tests; no process environment is mutated.

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use sonora_store::{StoreError, StorePaths};

fn resolved(entries: &[(&str, &str)]) -> Result<StorePaths, StoreError> {
    let map: BTreeMap<String, OsString> = entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), OsString::from(value)))
        .collect();
    StorePaths::from_env(move |key| map.get(key).cloned())
}

#[test]
fn xdg_environment_variables_are_used_and_mapped_distinctly() {
    let paths = resolved(&[
        ("XDG_CONFIG_HOME", "/tmp/xdg-config"),
        ("XDG_DATA_HOME", "/tmp/xdg-data"),
        ("XDG_STATE_HOME", "/tmp/xdg-state"),
        ("HOME", "/tmp/home"),
    ])
    .expect("resolve paths");

    assert_eq!(paths.config_dir, PathBuf::from("/tmp/xdg-config/sonora"));
    assert_eq!(paths.data_dir, PathBuf::from("/tmp/xdg-data/sonora"));
    assert_eq!(paths.state_dir, PathBuf::from("/tmp/xdg-state/sonora"));
    assert_ne!(paths.config_dir, paths.data_dir);
    assert_ne!(paths.config_dir, paths.state_dir);
    assert_ne!(paths.data_dir, paths.state_dir);
    assert_eq!(
        paths.config_file(),
        PathBuf::from("/tmp/xdg-config/sonora/config.json")
    );
}

#[test]
fn missing_xdg_variables_fall_back_to_home_defaults() {
    let paths = resolved(&[("HOME", "/home/tester")]).expect("resolve fallback");
    assert_eq!(
        paths.config_dir,
        PathBuf::from("/home/tester/.config/sonora")
    );
    assert_eq!(
        paths.data_dir,
        PathBuf::from("/home/tester/.local/share/sonora")
    );
    assert_eq!(
        paths.state_dir,
        PathBuf::from("/home/tester/.local/state/sonora")
    );
}

#[test]
fn relative_and_empty_xdg_variables_are_ignored() {
    let paths = resolved(&[
        ("XDG_CONFIG_HOME", "relative/config"),
        ("XDG_DATA_HOME", ""),
        ("XDG_STATE_HOME", "relative/state"),
        ("HOME", "/home/tester"),
    ])
    .expect("resolve fallback");

    assert_eq!(
        paths.config_dir,
        PathBuf::from("/home/tester/.config/sonora")
    );
    assert_eq!(
        paths.data_dir,
        PathBuf::from("/home/tester/.local/share/sonora")
    );
    assert_eq!(
        paths.state_dir,
        PathBuf::from("/home/tester/.local/state/sonora")
    );
}

#[test]
fn missing_home_errors_only_when_fallback_is_needed() {
    let error = resolved(&[]).expect_err("HOME is required for fallback");
    assert!(matches!(error, StoreError::MissingHomeDirectory));

    let paths = resolved(&[
        ("XDG_CONFIG_HOME", "/tmp/c"),
        ("XDG_DATA_HOME", "/tmp/d"),
        ("XDG_STATE_HOME", "/tmp/s"),
    ])
    .expect("absolute XDG dirs do not require HOME");
    assert_eq!(paths.config_dir, PathBuf::from("/tmp/c/sonora"));
    assert_eq!(paths.data_dir, PathBuf::from("/tmp/d/sonora"));
    assert_eq!(paths.state_dir, PathBuf::from("/tmp/s/sonora"));
}

#[test]
fn partial_xdg_configuration_fills_only_missing_slots_from_home() {
    let paths = resolved(&[
        ("XDG_CONFIG_HOME", "/tmp/custom-config"),
        ("HOME", "/home/tester"),
    ])
    .expect("partial fallback");

    assert_eq!(paths.config_dir, PathBuf::from("/tmp/custom-config/sonora"));
    assert_eq!(
        paths.data_dir,
        PathBuf::from("/home/tester/.local/share/sonora")
    );
    assert_eq!(
        paths.state_dir,
        PathBuf::from("/home/tester/.local/state/sonora")
    );
}
