//! Configuration inspection, reads, validation and encoding.
//!
//! Reads are non-destructive: missing, corrupt, unsupported or incomplete
//! files never fall back to defaults and are never rewritten. Format
//! detection is explicit: `schema_version` selects V1, its absence selects
//! legacy V0.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::config::{
    CONFIG_SCHEMA_VERSION_V1, ConfigFormat, ConfigV1, LegacyConfigV0, LoadedConfig,
};
use crate::error::StoreError;
use crate::validation::{
    UnknownField, ValidationIssue, ValidationReport, append_unknown_field_warnings,
    find_legacy_unknown_fields, validate_config_v1_values, validate_legacy_config_values,
};

/// Condition of an inspected configuration path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigCondition {
    Missing,
    Valid,
    ValidWithWarnings,
}

/// Result of inspecting a configuration path.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectionReport {
    pub path: PathBuf,
    pub condition: ConfigCondition,
    pub format: Option<ConfigFormat>,
    pub schema_version: Option<u32>,
    pub warnings: Vec<ValidationIssue>,
    pub unknown_fields: Vec<UnknownField>,
    pub byte_len: Option<u64>,
}

pub(crate) struct ParsedConfig {
    pub format: ConfigFormat,
    pub schema_version: Option<u32>,
    pub config: LoadedConfig,
    pub warnings: Vec<ValidationIssue>,
    pub unknown_fields: Vec<UnknownField>,
}

pub(crate) fn read_config_bytes(path: &Path) -> Result<Vec<u8>, StoreError> {
    fs::read(path).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            StoreError::NotFound(path.to_path_buf())
        } else {
            StoreError::io("read configuration", path, error)
        }
    })
}

pub(crate) fn parse_config_bytes(path: &Path, bytes: &[u8]) -> Result<ParsedConfig, StoreError> {
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err(StoreError::EmptyConfig(path.to_path_buf()));
    }

    let value: Value = serde_json::from_slice(bytes).map_err(|error| StoreError::InvalidJson {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;
    let Some(root) = value.as_object() else {
        return Err(StoreError::InvalidStructure {
            path: path.to_path_buf(),
            message: "root value must be a JSON object".to_owned(),
        });
    };

    if let Some(version_value) = root.get("schema_version") {
        let Some(version) = version_value.as_u64() else {
            return Err(StoreError::InvalidSchemaVersion {
                path: path.to_path_buf(),
                message: format!(
                    "schema_version must be a non-negative integer, found {version_value}"
                ),
            });
        };
        if version != u64::from(CONFIG_SCHEMA_VERSION_V1) {
            return Err(StoreError::UnsupportedVersion {
                path: path.to_path_buf(),
                found: version,
            });
        }
        let config: ConfigV1 =
            serde_json::from_value(value).map_err(|error| StoreError::InvalidStructure {
                path: path.to_path_buf(),
                message: error.to_string(),
            })?;
        let warnings = validate_config_v1_values(&config).into_warnings();
        return Ok(ParsedConfig {
            format: ConfigFormat::V1,
            schema_version: Some(CONFIG_SCHEMA_VERSION_V1),
            config: LoadedConfig::V1(Box::new(config)),
            warnings,
            unknown_fields: Vec::new(),
        });
    }

    // No explicit schema_version: this is the legacy V0 format.
    let unknown_fields = find_legacy_unknown_fields(&value);
    let config: LegacyConfigV0 =
        serde_json::from_value(value).map_err(|error| StoreError::InvalidStructure {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
    let mut report = validate_legacy_config_values(&config);
    append_unknown_field_warnings(&mut report, &unknown_fields);
    Ok(ParsedConfig {
        format: ConfigFormat::LegacyV0,
        schema_version: None,
        config: LoadedConfig::LegacyV0(config),
        warnings: report.into_warnings(),
        unknown_fields,
    })
}

/// Inspect a configuration path without modifying it.
///
/// A missing file is reported as [`ConfigCondition::Missing`]. Corrupt,
/// unsupported or structurally invalid files return a structured error.
pub fn inspect_config(path: &Path) -> Result<InspectionReport, StoreError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(InspectionReport {
                path: path.to_path_buf(),
                condition: ConfigCondition::Missing,
                format: None,
                schema_version: None,
                warnings: Vec::new(),
                unknown_fields: Vec::new(),
                byte_len: None,
            });
        }
        Err(error) => return Err(StoreError::io("read configuration", path, error)),
    };

    let parsed = parse_config_bytes(path, &bytes)?;
    let condition = if parsed.warnings.is_empty() {
        ConfigCondition::Valid
    } else {
        ConfigCondition::ValidWithWarnings
    };
    Ok(InspectionReport {
        path: path.to_path_buf(),
        condition,
        format: Some(parsed.format),
        schema_version: parsed.schema_version,
        warnings: parsed.warnings,
        unknown_fields: parsed.unknown_fields,
        byte_len: Some(bytes.len() as u64),
    })
}

/// Read and parse a configuration file without falling back to defaults.
pub fn load_config(path: &Path) -> Result<LoadedConfig, StoreError> {
    let bytes = read_config_bytes(path)?;
    parse_config_bytes(path, &bytes).map(|parsed| parsed.config)
}

/// Validate a configuration file and return non-fatal value warnings.
pub fn validate_config(path: &Path) -> Result<ValidationReport, StoreError> {
    let bytes = read_config_bytes(path)?;
    let parsed = parse_config_bytes(path, &bytes)?;
    let mut report = ValidationReport::new();
    for warning in parsed.warnings {
        report.push(warning);
    }
    Ok(report)
}

/// Serialize a validated V1 configuration as pretty JSON with a trailing LF.
pub fn encode_config_v1(config: &ConfigV1) -> Result<Vec<u8>, StoreError> {
    config.validate()?;
    let mut text = serde_json::to_string_pretty(config)
        .map_err(|error| StoreError::Serialization(error.to_string()))?;
    text.push('\n');
    Ok(text.into_bytes())
}
