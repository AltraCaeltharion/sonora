//! Command execution, coalescing support and debounced persistence runtime.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sonora_core::{ExtraEffect, SoundPad};
use sonora_store::{
    ConfigV1, MigrationAction, MigrationReport, RestoreOutcome, StoreError, ValidationReport,
    atomic_write, convert_v0_to_v1, dry_run_migration, encode_config_v1, inspect_config,
    load_config, migrate_config, restore_config_backup,
};

use crate::commands::{AppCommand, CoalesceKey, CommandAck, CommandId, CommandOutcome};
use crate::engine_adapter::EngineBackend;
use crate::error::AppError;
use crate::state::{AppState, StartupInspection, StateSnapshot, StoreStatus};
use crate::validation;

/// Pending coalesced command awaiting the coalescing window.
#[derive(Debug)]
pub struct PendingCommand {
    pub id: CommandId,
    pub command: AppCommand,
}

/// Last-value-wins coalescer for high-frequency parameter commands.
#[derive(Debug)]
pub struct Coalescer {
    pending: BTreeMap<CoalesceKey, PendingCommand>,
    deadline: Option<Instant>,
    window: Duration,
}

impl Coalescer {
    pub fn new(window: Duration) -> Self {
        Self {
            pending: BTreeMap::new(),
            deadline: None,
            window,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|deadline| now >= deadline)
    }

    /// Insert a coalescable command. Returns the superseded command, if any.
    pub fn push(&mut self, pending: PendingCommand, now: Instant) -> Option<PendingCommand> {
        let key = pending.command.coalesce_key()?;
        if self.deadline.is_none() {
            self.deadline = Some(now + self.window);
        }
        self.pending.insert(key, pending)
    }

    /// Drain pending commands in original command-id order.
    pub fn drain(&mut self) -> Vec<PendingCommand> {
        self.deadline = None;
        let pending = std::mem::take(&mut self.pending);
        let mut commands: Vec<PendingCommand> = pending.into_values().collect();
        commands.sort_by_key(|pending| pending.id);
        commands
    }
}

/// Session worker runtime: owns state, backend and persistence policy.
pub struct SessionRuntime {
    pub state: AppState,
    pub startup: StartupInspection,
    pub config_path: PathBuf,
    pub backend: Box<dyn EngineBackend>,
    pub state_revision: u64,
    pub persisted_revision: u64,
    pub dirty: bool,
    pub persist_deadline: Option<Instant>,
    pub persistence_error: Option<String>,
    pub options_debounce: Duration,
    backend_stopped: bool,
}

impl SessionRuntime {
    pub fn new(
        state: AppState,
        startup: StartupInspection,
        config_path: PathBuf,
        backend: Box<dyn EngineBackend>,
        debounce: Duration,
    ) -> Self {
        Self {
            state,
            startup,
            config_path,
            backend,
            state_revision: 0,
            persisted_revision: 0,
            dirty: false,
            persist_deadline: None,
            persistence_error: None,
            options_debounce: debounce,
            backend_stopped: false,
        }
    }

    /// Push loaded settings into the engine so the audio runtime matches the
    /// restored session state.
    pub fn sync_engine_from_state(&mut self) -> Result<(), AppError> {
        let preset = self.state.preset().clone();
        self.backend.apply_preset(&preset)?;
        self.backend.set_master(self.state.master)?;
        self.backend.set_monitor(&self.state.monitor)?;
        self.backend
            .select_mic_source(self.state.mic_source.clone())?;
        self.state.engine_status = self.backend.status();
        Ok(())
    }

    pub fn snapshot(&mut self) -> StateSnapshot {
        self.state.engine_status = self.backend.status();
        StateSnapshot {
            state_revision: self.state_revision,
            workspace: self.state.workspace.clone(),
            active_mode: self.state.active_mode,
            preset_document: self.state.preset_document.clone(),
            pads: self.state.pads.clone(),
            master: self.state.master,
            mic_source: self.state.mic_source.clone(),
            monitor: self.state.monitor.clone(),
            validation: self.state.validation.clone(),
            unknown_fields: self.state.unknown_fields.clone(),
            store_status: self.state.store_status,
            startup: self.startup.clone(),
            engine_status: self.state.engine_status.clone(),
            dirty: self.dirty,
            persisted_revision: self.persisted_revision,
            persistence_error: self.persistence_error.clone(),
        }
    }

    fn applied(&self, id: CommandId) -> CommandAck {
        CommandAck {
            id,
            outcome: CommandOutcome::Applied,
            state_revision: self.state_revision,
        }
    }

    fn rejected(&self, id: CommandId, error: AppError) -> CommandAck {
        CommandAck {
            id,
            outcome: CommandOutcome::Rejected(error),
            state_revision: self.state_revision,
        }
    }

    fn finish(
        &mut self,
        id: CommandId,
        changed: bool,
        config_dirty: bool,
        now: Instant,
    ) -> CommandAck {
        if changed {
            self.state_revision += 1;
            if config_dirty && self.state.store_status.is_persistable() {
                self.dirty = true;
                self.persist_deadline = Some(now + self.options_debounce);
            }
        }
        self.state.engine_status = self.backend.status();
        self.applied(id)
    }

    fn commit_preset(
        &mut self,
        id: CommandId,
        new_preset: sonora_core::Preset,
        now: Instant,
    ) -> CommandAck {
        if *self.state.preset() == new_preset {
            return self.applied(id);
        }
        if let Err(error) = self.backend.apply_preset(&new_preset) {
            return self.rejected(id, error);
        }
        self.state.preset_document.preset = new_preset;
        self.finish(id, true, true, now)
    }

    /// Execute one command transactionally. Backend failure leaves state
    /// untouched and returns `Rejected`.
    pub fn execute_command(
        &mut self,
        id: CommandId,
        command: AppCommand,
        now: Instant,
    ) -> CommandAck {
        match command {
            AppCommand::SetPresetName { name } => {
                if name.trim().is_empty() || name.chars().any(char::is_control) {
                    return self.rejected(
                        id,
                        AppError::InvalidCommand("preset name must be non-empty".into()),
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.name = name;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEffectGain {
                id: effect_id,
                gain_db,
            } => {
                let gain_db = match validation::clamp_effect_gain(gain_db) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let Some(index) = self
                    .state
                    .preset()
                    .extras
                    .iter()
                    .position(|effect| effect.id == effect_id)
                else {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "effect",
                            id: effect_id.to_string(),
                        },
                    );
                };
                let mut preset = self.state.preset().clone();
                preset.extras[index].gain_db = gain_db;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEffectParam {
                id: effect_id,
                name,
                value,
            } => {
                let Some(index) = self
                    .state
                    .preset()
                    .extras
                    .iter()
                    .position(|effect| effect.id == effect_id)
                else {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "effect",
                            id: effect_id.to_string(),
                        },
                    );
                };
                let mut preset = self.state.preset().clone();
                if let Err(error) =
                    validation::apply_extra_param(&mut preset.extras[index], &name, value)
                {
                    return self.rejected(id, error);
                }
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEffectIr {
                id: effect_id,
                path,
            } => {
                let path = path.filter(|path| !path.trim().is_empty());
                let Some(index) = self
                    .state
                    .preset()
                    .extras
                    .iter()
                    .position(|effect| effect.id == effect_id)
                else {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "effect",
                            id: effect_id.to_string(),
                        },
                    );
                };
                if self.state.preset().extras[index].ir == path
                    && self.state.preset().extras[index].ir_norm == 1.0
                {
                    return self.applied(id);
                }
                if let Err(error) = self.backend.set_effect_ir(effect_id, path.clone()) {
                    return self.rejected(id, error);
                }
                let effect: &mut ExtraEffect = &mut self.state.preset_mut().extras[index];
                effect.ir = path;
                effect.ir_norm = 1.0;
                self.finish(id, true, true, now)
            }
            AppCommand::SetMonitorGain { gain } => {
                let gain = match validation::clamp_monitor_gain(gain) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                if self.state.monitor.gain == gain {
                    return self.applied(id);
                }
                let mut monitor = self.state.monitor.clone();
                monitor.gain = gain;
                if let Err(error) = self.backend.set_monitor(&monitor) {
                    return self.rejected(id, error);
                }
                self.state.monitor = monitor;
                self.finish(id, true, true, now)
            }
            AppCommand::SetMonitorShape { shape } => {
                if self.state.monitor.shape == shape {
                    return self.applied(id);
                }
                let mut monitor = self.state.monitor.clone();
                monitor.shape = shape;
                if let Err(error) = self.backend.set_monitor(&monitor) {
                    return self.rejected(id, error);
                }
                self.state.monitor = monitor;
                self.finish(id, true, true, now)
            }
            AppCommand::SetMonitorFrequency { frequency } => {
                let frequency = match validation::clamp_monitor_frequency(frequency) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                if self.state.monitor.frequency == frequency {
                    return self.applied(id);
                }
                let mut monitor = self.state.monitor.clone();
                monitor.frequency = frequency;
                if let Err(error) = self.backend.set_monitor(&monitor) {
                    return self.rejected(id, error);
                }
                self.state.monitor = monitor;
                self.finish(id, true, true, now)
            }
            AppCommand::SetMaster { master } => {
                let master = match validation::clamp_master(master) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                if self.state.master == master {
                    return self.applied(id);
                }
                if let Err(error) = self.backend.set_master(master) {
                    return self.rejected(id, error);
                }
                self.state.master = master;
                self.finish(id, true, true, now)
            }
            AppCommand::SetEqBandGain { index, gain_db } => {
                let gain_db = match validation::clamp_band_gain(gain_db) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let len = self.state.preset().bands.len();
                if index >= len {
                    return self.rejected(
                        id,
                        AppError::IndexOutOfBounds {
                            collection: "eq bands",
                            index,
                            len,
                        },
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.bands[index].gain_db = gain_db;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEqBandFreq { index, freq } => {
                let freq = match validation::clamp_band_freq(freq) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let len = self.state.preset().bands.len();
                if index >= len {
                    return self.rejected(
                        id,
                        AppError::IndexOutOfBounds {
                            collection: "eq bands",
                            index,
                            len,
                        },
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.bands[index].freq = freq;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEqBandQ { index, q } => {
                let q = match validation::clamp_band_q(q) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let len = self.state.preset().bands.len();
                if index >= len {
                    return self.rejected(
                        id,
                        AppError::IndexOutOfBounds {
                            collection: "eq bands",
                            index,
                            len,
                        },
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.bands[index].q = q;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEqBandEnabled { index, enabled } => {
                let len = self.state.preset().bands.len();
                if index >= len {
                    return self.rejected(
                        id,
                        AppError::IndexOutOfBounds {
                            collection: "eq bands",
                            index,
                            len,
                        },
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.bands[index].enabled = enabled;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetEqBandKind { index, kind } => {
                let len = self.state.preset().bands.len();
                if index >= len {
                    return self.rejected(
                        id,
                        AppError::IndexOutOfBounds {
                            collection: "eq bands",
                            index,
                            len,
                        },
                    );
                }
                let mut preset = self.state.preset().clone();
                preset.bands[index].kind = kind;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetLimiterEnabled { enabled } => {
                let mut preset = self.state.preset().clone();
                preset.limiter.enabled = enabled;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetLimiterThreshold { threshold_db } => {
                let threshold_db = match validation::clamp_limiter_threshold(threshold_db) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let mut preset = self.state.preset().clone();
                preset.limiter.threshold_db = threshold_db;
                self.commit_preset(id, preset, now)
            }
            AppCommand::SetLimiterRelease { release_ms } => {
                let release_ms = match validation::clamp_limiter_release(release_ms) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let mut preset = self.state.preset().clone();
                preset.limiter.release_ms = release_ms;
                self.commit_preset(id, preset, now)
            }
            AppCommand::AddPad {
                id: pad_id,
                name,
                path,
                volume,
                duration_s,
                slot,
                hotkey,
            } => {
                if self.state.pads.iter().any(|pad| pad.id == pad_id) {
                    return self.rejected(
                        id,
                        AppError::InvalidCommand(format!("pad id {pad_id} already exists")),
                    );
                }
                if name.trim().is_empty() || path.trim().is_empty() {
                    return self.rejected(
                        id,
                        AppError::InvalidCommand("pad name and path must be non-empty".into()),
                    );
                }
                let volume = match validation::clamp_pad_volume(volume) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let duration_s = match validation::clamp_pad_duration(duration_s) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let hotkey = normalize_hotkey(hotkey);
                self.state.pads.push(SoundPad {
                    id: pad_id,
                    name,
                    path,
                    volume,
                    duration_s,
                    slot,
                    hotkey,
                });
                self.finish(id, true, true, now)
            }
            AppCommand::RemovePad { id: pad_id } => {
                if !self.state.pads.iter().any(|pad| pad.id == pad_id) {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "pad",
                            id: pad_id.to_string(),
                        },
                    );
                }
                if let Err(error) = self.backend.remove_pad(pad_id) {
                    return self.rejected(id, error);
                }
                self.state.pads.retain(|pad| pad.id != pad_id);
                self.finish(id, true, true, now)
            }
            AppCommand::SetPadHotkey { id: pad_id, hotkey } => {
                let hotkey = normalize_hotkey(hotkey);
                let Some(index) = self.state.pads.iter().position(|pad| pad.id == pad_id) else {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "pad",
                            id: pad_id.to_string(),
                        },
                    );
                };
                if self.state.pads[index].hotkey == hotkey {
                    return self.applied(id);
                }
                if let Err(error) = self.backend.set_pad_hotkey(pad_id, hotkey.clone()) {
                    return self.rejected(id, error);
                }
                self.state.pads[index].hotkey = hotkey;
                self.finish(id, true, true, now)
            }
            AppCommand::SetPadVolume { id: pad_id, volume } => {
                let volume = match validation::clamp_pad_volume(volume) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                let Some(index) = self.state.pads.iter().position(|pad| pad.id == pad_id) else {
                    return self.rejected(
                        id,
                        AppError::NotFound {
                            kind: "pad",
                            id: pad_id.to_string(),
                        },
                    );
                };
                if self.state.pads[index].volume == volume {
                    return self.applied(id);
                }
                if let Err(error) = self.backend.set_pad_volume(pad_id, volume) {
                    return self.rejected(id, error);
                }
                self.state.pads[index].volume = volume;
                self.finish(id, true, true, now)
            }
            AppCommand::SelectMicSource { source } => {
                let source = source.filter(|source| !source.trim().is_empty());
                if self.state.mic_source == source {
                    return self.applied(id);
                }
                if let Err(error) = self.backend.select_mic_source(source.clone()) {
                    return self.rejected(id, error);
                }
                self.state.mic_source = source;
                self.finish(id, true, true, now)
            }
            AppCommand::SetStreamVolume { stream_id, volume } => {
                let volume = match validation::clamp_stream_volume(volume) {
                    Ok(value) => value,
                    Err(error) => return self.rejected(id, error),
                };
                if let Err(error) = self.backend.set_stream_volume(stream_id, volume) {
                    return self.rejected(id, error);
                }
                self.finish(id, true, false, now)
            }
            AppCommand::SetStreamMute { stream_id, muted } => {
                if let Err(error) = self.backend.set_stream_mute(stream_id, muted) {
                    return self.rejected(id, error);
                }
                self.finish(id, true, false, now)
            }
            AppCommand::SwitchMode { mode } => {
                if self.state.active_mode == mode {
                    return self.applied(id);
                }
                let mut workspace = self.state.workspace.clone();
                workspace.active_mode = mode;
                if let Err(error) = workspace.validate() {
                    return self.rejected(id, AppError::Domain(error));
                }
                self.state.workspace = workspace;
                self.state.active_mode = mode;
                self.finish(id, true, true, now)
            }
        }
    }

    /// Persist dirty V1 state atomically through `sonora-store`.
    ///
    /// Legacy V0 read-only state is never written; returns `Ok(false)`.
    pub fn persist_now(&mut self, now: Instant) -> Result<bool, AppError> {
        if !self.dirty {
            return Ok(false);
        }
        if !self.state.store_status.is_persistable() {
            self.dirty = false;
            self.persist_deadline = None;
            return Ok(false);
        }
        let result = (|| -> Result<bool, AppError> {
            let config = self.state.to_config_v1()?;
            let bytes = encode_config_v1(&config)?;
            atomic_write(&self.config_path, &bytes)?;
            Ok(true)
        })();
        match result {
            Ok(persisted) => {
                self.dirty = false;
                self.persist_deadline = None;
                self.persistence_error = None;
                self.persisted_revision = self.state_revision;
                if self.state.store_status == StoreStatus::Missing {
                    self.state.store_status = StoreStatus::VersionedV1;
                }
                Ok(persisted)
            }
            Err(error) => {
                self.persistence_error = Some(error.to_string());
                self.persist_deadline = Some(now + self.options_debounce);
                Err(error)
            }
        }
    }

    pub fn dry_run_migration(&self) -> Result<MigrationReport, AppError> {
        Ok(dry_run_migration(&self.config_path)?)
    }

    fn reload_from_disk(&mut self, status: StoreStatus) -> Result<(), AppError> {
        let inspection = inspect_config(&self.config_path)?;
        if inspection.format.is_none() {
            return Err(AppError::Store(StoreError::NotFound(
                self.config_path.clone(),
            )));
        }
        let loaded = load_config(&self.config_path)?;
        let mut report = ValidationReport::new();
        for warning in inspection.warnings {
            report.push(warning);
        }
        let unknown_fields = inspection.unknown_fields;
        let new_state = AppState::from_loaded(loaded, report, unknown_fields, status)?;
        self.state = new_state;
        self.state.engine_status = self.backend.status();
        self.state_revision += 1;
        self.persisted_revision = self.state_revision;
        self.dirty = false;
        self.persist_deadline = None;
        self.persistence_error = None;
        Ok(())
    }

    pub fn migrate_config(&mut self) -> Result<MigrationReport, AppError> {
        let report = migrate_config(&self.config_path)?;
        match report.action {
            MigrationAction::MigratedV0ToV1 => {
                self.reload_from_disk(StoreStatus::MigratedToV1)?;
                self.sync_engine_from_state()?;
            }
            MigrationAction::AlreadyV1 => {
                if !self.state.store_status.is_persistable() {
                    self.reload_from_disk(StoreStatus::VersionedV1)?;
                    self.sync_engine_from_state()?;
                }
            }
            MigrationAction::WouldMigrateV0ToV1 => {
                return Err(AppError::InvalidCommand(
                    "migrate_config returned a dry-run action".into(),
                ));
            }
        }
        Ok(report)
    }

    pub fn restore_backup(&mut self, backup_path: &Path) -> Result<RestoreOutcome, AppError> {
        let outcome = restore_config_backup(backup_path, &self.config_path)?;
        let inspection = inspect_config(&self.config_path)?;
        let status = match inspection.format {
            Some(sonora_store::ConfigFormat::V1) => StoreStatus::RestoredV1,
            Some(sonora_store::ConfigFormat::LegacyV0) => StoreStatus::RestoredLegacyV0ReadOnly,
            None => StoreStatus::Missing,
        };
        self.reload_from_disk(status)?;
        self.sync_engine_from_state()?;
        Ok(outcome)
    }

    /// Stop the backend once, ignoring stop errors during teardown.
    pub fn stop_backend(&mut self) {
        if !self.backend_stopped {
            self.backend_stopped = true;
            let _ = self.backend.stop();
        }
    }
}

impl Drop for SessionRuntime {
    fn drop(&mut self) {
        self.stop_backend();
    }
}

fn normalize_hotkey(hotkey: Option<String>) -> Option<String> {
    hotkey.and_then(|hotkey| {
        let trimmed = hotkey.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

/// Keep the legacy conversion symbol linked in this module's public contract
/// for callers building state from raw V0 configs in tests.
pub fn convert_legacy_config(config: &sonora_store::LegacyConfigV0) -> Result<ConfigV1, AppError> {
    Ok(convert_v0_to_v1(config)?)
}
