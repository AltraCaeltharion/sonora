//! Versioned configuration types.
//!
//! `LegacyConfigV0` mirrors the legacy engine `PersistedConfig` JSON shape
//! exactly (no version field). `ConfigV1` is the explicit versioned envelope
//! built on the Phase 2.1 domain types from `sonora-core`.

use std::fmt;

use serde::{Deserialize, Serialize};

use sonora_core::{Metadata, MonitorConfig, Preset, PresetDocumentV1, SoundPad, Workspace};

use crate::error::ConfigValidationError;

/// Explicit schema version of [`ConfigV1`].
pub const CONFIG_SCHEMA_VERSION_V1: u32 = 1;

const RESERVED_CONFIG_V1_KEYS: [&str; 7] = [
    "schema_version",
    "workspace",
    "preset",
    "pads",
    "master",
    "mic_source",
    "monitor",
];

/// Legacy engine configuration (V0) without a schema version.
///
/// Field names, defaults and ordering mirror the legacy private
/// `PersistedConfig` in `crates/engine/src/lib.rs`. Unknown fields are
/// accepted by serde and dropped on reserialization exactly like the legacy
/// engine; the store reports them separately and creates a byte-identical
/// backup before any migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LegacyConfigV0 {
    pub preset: Preset,
    pub pads: Vec<SoundPad>,
    pub master: f32,
    #[serde(default)]
    pub mic_source: Option<String>,
    #[serde(default)]
    pub monitor: MonitorConfig,
}

/// Detected on-disk configuration format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigFormat {
    /// Legacy V0 configuration without `schema_version`.
    LegacyV0,
    /// Versioned V1 configuration with `schema_version: 1`.
    V1,
}

impl fmt::Display for ConfigFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LegacyV0 => formatter.write_str("legacy-v0"),
            Self::V1 => formatter.write_str("v1"),
        }
    }
}

/// Parsed configuration of either supported format.
#[derive(Debug, Clone)]
pub enum LoadedConfig {
    LegacyV0(LegacyConfigV0),
    V1(Box<ConfigV1>),
}

impl LoadedConfig {
    pub fn format(&self) -> ConfigFormat {
        match self {
            Self::LegacyV0(_) => ConfigFormat::LegacyV0,
            Self::V1(_) => ConfigFormat::V1,
        }
    }

    pub fn schema_version(&self) -> Option<u32> {
        match self {
            Self::LegacyV0(_) => None,
            Self::V1(config) => Some(config.schema_version),
        }
    }
}

/// Versioned configuration envelope (V1).
///
/// V1 embeds the Phase 2.1 [`Workspace`] and [`PresetDocumentV1`] without
/// redefining domain types. `extensions` captures unknown top-level fields
/// and re-emits them during serialization so newer writers do not lose data
/// when an older reader rewrites the file.
#[derive(Debug, Clone)]
pub struct ConfigV1 {
    pub schema_version: u32,
    pub workspace: Workspace,
    pub preset: PresetDocumentV1,
    pub pads: Vec<SoundPad>,
    pub master: f32,
    pub mic_source: Option<String>,
    pub monitor: MonitorConfig,
    pub extensions: Metadata,
}

impl ConfigV1 {
    /// Schema version written by this type.
    pub const SCHEMA_VERSION: u32 = CONFIG_SCHEMA_VERSION_V1;

    /// Validate version, domain invariants, workspace association and keys.
    pub fn validate(&self) -> Result<(), ConfigValidationError> {
        if self.schema_version != Self::SCHEMA_VERSION {
            return Err(ConfigValidationError::UnsupportedSchemaVersion {
                found: self.schema_version,
            });
        }
        self.workspace.validate()?;
        self.preset.validate_against_workspace(&self.workspace)?;
        for key in self.extensions.keys() {
            validate_metadata_key_local(key)?;
            if RESERVED_CONFIG_V1_KEYS.contains(&key.as_str()) {
                return Err(ConfigValidationError::ReservedExtensionKey(key.clone()));
            }
        }
        Ok(())
    }
}

fn validate_metadata_key_local(key: &str) -> Result<(), ConfigValidationError> {
    if key.trim().is_empty() || key.chars().any(char::is_control) {
        Err(ConfigValidationError::InvalidMetadataKey(key.to_owned()))
    } else {
        Ok(())
    }
}

impl Serialize for ConfigV1 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.validate().map_err(serde::ser::Error::custom)?;

        #[derive(Serialize)]
        struct Wire<'a> {
            schema_version: u32,
            workspace: &'a Workspace,
            preset: &'a PresetDocumentV1,
            pads: &'a [SoundPad],
            master: f32,
            #[serde(skip_serializing_if = "Option::is_none")]
            mic_source: &'a Option<String>,
            monitor: &'a MonitorConfig,
            #[serde(flatten)]
            extensions: &'a Metadata,
        }

        Wire {
            schema_version: self.schema_version,
            workspace: &self.workspace,
            preset: &self.preset,
            pads: &self.pads,
            master: self.master,
            mic_source: &self.mic_source,
            monitor: &self.monitor,
            extensions: &self.extensions,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ConfigV1 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Wire {
            schema_version: u32,
            workspace: Workspace,
            preset: PresetDocumentV1,
            pads: Vec<SoundPad>,
            master: f32,
            #[serde(default)]
            mic_source: Option<String>,
            monitor: MonitorConfig,
            #[serde(flatten)]
            extensions: Metadata,
        }

        let wire = Wire::deserialize(deserializer)?;
        let config = Self {
            schema_version: wire.schema_version,
            workspace: wire.workspace,
            preset: wire.preset,
            pads: wire.pads,
            master: wire.master,
            mic_source: wire.mic_source,
            monitor: wire.monitor,
            extensions: wire.extensions,
        };
        config.validate().map_err(serde::de::Error::custom)?;
        Ok(config)
    }
}
