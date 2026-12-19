//! Session state: workspace, mode, preset document, pads, routing settings,
//! validation report, store/migration status and engine status.

use sonora_core::{
    EngineStatus, Metadata, Mode, MonitorConfig, Preset, PresetDocumentV1, PresetId, SoundPad,
    Workspace,
};
use sonora_store::{
    ConfigFormat, ConfigV1, LoadedConfig, UnknownField, ValidationIssue, ValidationReport,
    convert_v0_to_v1,
};

use crate::error::AppError;
use crate::validation;

/// Storage/migration state of the configuration backing this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreStatus {
    /// No configuration file existed at startup; defaults are in memory only.
    Missing,
    /// Legacy V0 file is loaded read-only; it is never auto-migrated or
    /// overwritten by debounced persistence.
    LegacyV0ReadOnly,
    /// Current versioned V1 file is loaded and writable.
    VersionedV1,
    /// The legacy file was explicitly migrated to V1 by this session.
    MigratedToV1,
    /// The configuration was explicitly restored from a V1 backup.
    RestoredV1,
    /// The configuration was explicitly restored from a legacy V0 backup and
    /// remains read-only until an explicit migration.
    RestoredLegacyV0ReadOnly,
}

impl StoreStatus {
    /// Only V1 (or absent -> new V1) configurations may be written by
    /// debounced persistence.
    pub fn is_persistable(self) -> bool {
        matches!(
            self,
            Self::Missing | Self::VersionedV1 | Self::MigratedToV1 | Self::RestoredV1
        )
    }
}

/// Classification of the configuration presented at startup.
#[derive(Debug, Clone, PartialEq)]
pub enum StartupInspection {
    Missing,
    LegacyV0ReadOnly {
        warnings: Vec<ValidationIssue>,
        unknown_fields: Vec<UnknownField>,
    },
    VersionedV1,
    ValidWithWarnings {
        format: ConfigFormat,
        warnings: Vec<ValidationIssue>,
        unknown_fields: Vec<UnknownField>,
    },
}

/// Mutable state owned by the session worker thread.
#[derive(Debug, Clone)]
pub struct AppState {
    pub workspace: Workspace,
    pub active_mode: Mode,
    pub preset_document: PresetDocumentV1,
    pub pads: Vec<SoundPad>,
    pub master: f32,
    pub mic_source: Option<String>,
    pub monitor: MonitorConfig,
    pub validation: ValidationReport,
    pub unknown_fields: Vec<UnknownField>,
    pub config_extensions: Metadata,
    pub store_status: StoreStatus,
    pub engine_status: EngineStatus,
}

impl AppState {
    pub fn preset(&self) -> &Preset {
        &self.preset_document.preset
    }

    pub fn preset_mut(&mut self) -> &mut Preset {
        &mut self.preset_document.preset
    }

    /// Fresh defaults for a missing configuration file. Nothing is written to
    /// disk until a user command marks V1 state dirty.
    pub fn missing() -> Result<Self, AppError> {
        let workspace = Workspace::default();
        let preset_id = PresetId::new("default").map_err(AppError::Domain)?;
        let preset_document = PresetDocumentV1::new(preset_id, Preset::default())
            .associated_with(workspace.id.clone());
        Ok(Self {
            active_mode: workspace.active_mode,
            workspace,
            preset_document,
            pads: Vec::new(),
            master: 1.0,
            mic_source: None,
            monitor: MonitorConfig::default(),
            validation: ValidationReport::new(),
            unknown_fields: Vec::new(),
            config_extensions: Metadata::new(),
            store_status: StoreStatus::Missing,
            engine_status: EngineStatus::stopped(),
        })
    }

    /// Build runtime-safe state from an already parsed configuration. Values
    /// are clamped through the unified contract while the original warnings
    /// from storage validation remain attached for diagnostics.
    pub fn from_loaded(
        loaded: LoadedConfig,
        validation: ValidationReport,
        unknown_fields: Vec<UnknownField>,
        status: StoreStatus,
    ) -> Result<Self, AppError> {
        let mut config = match loaded {
            LoadedConfig::V1(config) => *config,
            LoadedConfig::LegacyV0(v0) => convert_v0_to_v1(&v0)?,
        };
        validation::clamp_config_v1(&mut config)?;
        Ok(Self::from_config_v1(
            config,
            validation,
            unknown_fields,
            status,
        ))
    }

    pub fn from_config_v1(
        config: ConfigV1,
        validation: ValidationReport,
        unknown_fields: Vec<UnknownField>,
        status: StoreStatus,
    ) -> Self {
        let ConfigV1 {
            workspace,
            preset,
            pads,
            master,
            mic_source,
            monitor,
            extensions,
            ..
        } = config;
        let active_mode = workspace.active_mode;
        Self {
            workspace,
            active_mode,
            preset_document: preset,
            pads,
            master,
            mic_source,
            monitor,
            validation,
            unknown_fields,
            config_extensions: extensions,
            store_status: status,
            engine_status: EngineStatus::stopped(),
        }
    }

    /// Project current state into a validated V1 configuration for atomic
    /// persistence through `sonora-store`.
    pub fn to_config_v1(&self) -> Result<ConfigV1, AppError> {
        let mut workspace = self.workspace.clone();
        workspace.active_mode = self.active_mode;
        let mut preset = self.preset_document.clone();
        if preset.workspace_id.is_none() {
            preset.workspace_id = Some(workspace.id.clone());
        }
        let config = ConfigV1 {
            schema_version: ConfigV1::SCHEMA_VERSION,
            workspace,
            preset,
            pads: self.pads.clone(),
            master: self.master,
            mic_source: self.mic_source.clone(),
            monitor: self.monitor.clone(),
            extensions: self.config_extensions.clone(),
        };
        config
            .validate()
            .map_err(|error| AppError::InvalidCommand(error.to_string()))?;
        Ok(config)
    }

    /// Inspect whether the loaded configuration had a specific format.
    pub fn loaded_format(status: StoreStatus) -> Option<ConfigFormat> {
        match status {
            StoreStatus::Missing => None,
            StoreStatus::LegacyV0ReadOnly | StoreStatus::RestoredLegacyV0ReadOnly => {
                Some(ConfigFormat::LegacyV0)
            }
            StoreStatus::VersionedV1 | StoreStatus::MigratedToV1 | StoreStatus::RestoredV1 => {
                Some(ConfigFormat::V1)
            }
        }
    }
}

/// Cloneable state snapshot returned to UI/controller callers.
#[derive(Debug, Clone)]
pub struct StateSnapshot {
    pub state_revision: u64,
    pub workspace: Workspace,
    pub active_mode: Mode,
    pub preset_document: PresetDocumentV1,
    pub pads: Vec<SoundPad>,
    pub master: f32,
    pub mic_source: Option<String>,
    pub monitor: MonitorConfig,
    pub validation: ValidationReport,
    pub unknown_fields: Vec<UnknownField>,
    pub store_status: StoreStatus,
    pub startup: StartupInspection,
    pub engine_status: EngineStatus,
    pub dirty: bool,
    pub persisted_revision: u64,
    pub persistence_error: Option<String>,
}

impl StateSnapshot {
    pub fn preset(&self) -> &Preset {
        &self.preset_document.preset
    }
}
