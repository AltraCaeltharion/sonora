//! Engine adapter boundary.
//!
//! The session worker talks to audio through [`EngineBackend`] so tests and
//! headless tooling can use deterministic fakes without PipeWire. The
//! production adapter wraps `sonora_engine::Engine`.

use sonora_core::{EngineStatus, MonitorConfig, Preset};
use sonora_engine::{Engine, EngineError};

use crate::error::AppError;

/// Narrow engine surface consumed by the session worker.
pub trait EngineBackend: Send + 'static {
    fn start(&mut self) -> Result<EngineStatus, AppError>;
    fn stop(&mut self) -> Result<(), AppError>;
    fn status(&mut self) -> EngineStatus;
    fn apply_preset(&mut self, preset: &Preset) -> Result<(), AppError>;
    fn set_effect_ir(&mut self, id: u64, path: Option<String>) -> Result<(), AppError>;
    fn set_master(&mut self, master: f32) -> Result<(), AppError>;
    fn select_mic_source(&mut self, source: Option<String>) -> Result<(), AppError>;
    fn set_monitor(&mut self, monitor: &MonitorConfig) -> Result<(), AppError>;
    fn set_pad_volume(&mut self, id: u64, volume: f32) -> Result<(), AppError>;
    fn set_pad_hotkey(&mut self, id: u64, hotkey: Option<String>) -> Result<(), AppError>;
    fn remove_pad(&mut self, id: u64) -> Result<(), AppError>;
    fn set_stream_volume(&mut self, id: u32, volume: f32) -> Result<(), AppError>;
    fn set_stream_mute(&mut self, id: u32, muted: bool) -> Result<(), AppError>;
}

fn map_engine_error(error: EngineError) -> AppError {
    AppError::Engine(error.to_string())
}

/// Adapter around the real `sonora-engine` audio runtime.
///
/// Note: `Engine` still owns legacy persistence inside its own mutation
/// methods. Phase 2.3 keeps this adapter at the boundary without modifying
/// engine behavior; reconciling engine-side legacy persistence is a Phase 2.4
/// integration task documented in the evidence.
pub struct LiveEngineBackend {
    engine: Engine,
}

impl LiveEngineBackend {
    pub fn new() -> Self {
        Self {
            engine: Engine::new(),
        }
    }

    pub fn from_engine(engine: Engine) -> Self {
        Self { engine }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}

impl Default for LiveEngineBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineBackend for LiveEngineBackend {
    fn start(&mut self) -> Result<EngineStatus, AppError> {
        self.engine.start().map_err(map_engine_error)?;
        Ok(self.engine.status())
    }

    fn stop(&mut self) -> Result<(), AppError> {
        match self.engine.stop_chain() {
            Ok(()) | Err(EngineError::NotRunning) => Ok(()),
            Err(error) => Err(map_engine_error(error)),
        }
    }

    fn status(&mut self) -> EngineStatus {
        self.engine.status()
    }

    fn apply_preset(&mut self, preset: &Preset) -> Result<(), AppError> {
        let target = preset.clone();
        self.engine
            .update_preset(move |current| *current = target)
            .map_err(map_engine_error)?;
        Ok(())
    }

    fn set_effect_ir(&mut self, id: u64, path: Option<String>) -> Result<(), AppError> {
        self.engine
            .set_effect_ir(id, path)
            .map_err(map_engine_error)?;
        Ok(())
    }

    fn set_master(&mut self, master: f32) -> Result<(), AppError> {
        self.engine.set_master(master).map_err(map_engine_error)?;
        Ok(())
    }

    fn select_mic_source(&mut self, source: Option<String>) -> Result<(), AppError> {
        self.engine
            .set_mic_source(source)
            .map_err(map_engine_error)?;
        Ok(())
    }

    fn set_monitor(&mut self, monitor: &MonitorConfig) -> Result<(), AppError> {
        self.engine
            .set_monitor(monitor.clone())
            .map_err(map_engine_error)?;
        Ok(())
    }

    fn set_pad_volume(&mut self, id: u64, volume: f32) -> Result<(), AppError> {
        self.engine
            .set_pad_volume(id, volume)
            .map_err(map_engine_error)
    }

    fn set_pad_hotkey(&mut self, id: u64, hotkey: Option<String>) -> Result<(), AppError> {
        self.engine
            .set_pad_hotkey(id, hotkey)
            .map_err(map_engine_error)
    }

    fn remove_pad(&mut self, id: u64) -> Result<(), AppError> {
        self.engine.remove_pad(id).map_err(map_engine_error)
    }

    fn set_stream_volume(&mut self, id: u32, volume: f32) -> Result<(), AppError> {
        self.engine
            .set_stream_volume(id, volume)
            .map_err(map_engine_error)
    }

    fn set_stream_mute(&mut self, id: u32, muted: bool) -> Result<(), AppError> {
        self.engine
            .set_stream_mute(id, muted)
            .map_err(map_engine_error)
    }
}
