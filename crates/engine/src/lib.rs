//! Sonora's audio engine.
//!
//! The engine owns three things:
//!
//! 1. The **preset** — what the user hears, mapped onto a PipeWire
//!    `filter-chain` graph.
//! 2. The **soundboard** — decoded clips mixed in real time on the audio thread.
//! 3. **Persistence** — preset and pads survive restarts.
//!
//! It deliberately knows nothing about Tauri or any UI toolkit.

mod audio;
mod dsp;
pub mod filterchain;
mod sound;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sonora_core::{
    AudioDevice, AudioStream, EngineStatus, Meters, MonitorConfig, Preset, SINK_NODE, SOURCE_NODE,
    SoundPad,
};

pub use dsp::{CURVE_MAX_HZ, CURVE_MIN_HZ, curve, curve_freq};
pub use sound::Decoded;

use audio::{AudioCmd, AudioHandle, ChainCmd, StreamCmd};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("audio engine is not running")]
    NotRunning,
    #[error("no pad with id {0}")]
    UnknownPad(u64),
    #[error("{0}")]
    Message(String),
}

impl From<String> for EngineError {
    fn from(value: String) -> Self {
        Self::Message(value)
    }
}

type Result<T> = std::result::Result<T, EngineError>;

fn lock_error() -> EngineError {
    EngineError::Message("engine state is poisoned".into())
}

#[derive(Serialize, Deserialize)]
struct PersistedConfig {
    preset: Preset,
    pads: Vec<SoundPad>,
    master: f32,
    /// `node.name` of the microphone to capture, `None` = system default.
    #[serde(default)]
    mic_source: Option<String>,
    #[serde(default)]
    monitor: MonitorConfig,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            preset: Preset::default(),
            pads: Vec::new(),
            master: 1.0,
            mic_source: None,
            monitor: MonitorConfig::default(),
        }
    }
}

pub struct Engine {
    preset: Mutex<Preset>,
    pads: Mutex<Vec<SoundPad>>,
    decoded: Mutex<HashMap<u64, Arc<[f32]>>>,
    rates: Mutex<HashMap<u64, u32>>,
    next_pad_id: AtomicU64,
    handle: Mutex<Option<AudioHandle>>,
    master: Mutex<f32>,
    mic_source: Mutex<Option<String>>,
    monitor: Mutex<MonitorConfig>,
    config_path: PathBuf,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        let mut engine = Self {
            preset: Mutex::new(Preset::default()),
            pads: Mutex::new(Vec::new()),
            decoded: Mutex::new(HashMap::new()),
            rates: Mutex::new(HashMap::new()),
            next_pad_id: AtomicU64::new(1),
            handle: Mutex::new(None),
            master: Mutex::new(1.0),
            mic_source: Mutex::new(std::env::var("SONORA_MIC").ok().filter(|s| !s.is_empty())),
            monitor: Mutex::new(MonitorConfig::default()),
            config_path: config_dir().join("config.json"),
        };
        engine.load_config();
        engine
    }

    // -- lifecycle ---------------------------------------------------------

    /// Start the audio threads and push the current preset into the graph.
    pub fn start(&self) -> Result<()> {
        if self.handle.lock().map_err(|_| lock_error())?.is_some() {
            return Ok(());
        }

        let handle = audio::spawn(
            audio::StreamConfig {
                mic_source: self.mic_source(),
                monitor_device: self.monitor().device,
            },
            self.monitor(),
        )?;
        let preset = self.preset();
        let master = self.master();

        *self.handle.lock().map_err(|_| lock_error())? = Some(handle);

        self.reload_chain(&preset)?;
        self.set_master(master)?;
        Ok(())
    }

    pub fn status(&self) -> EngineStatus {
        let Ok(guard) = self.handle.lock() else {
            return EngineStatus::stopped();
        };
        let Some(handle) = guard.as_ref() else {
            return EngineStatus::stopped();
        };
        EngineStatus {
            running: handle.status.running(),
            chain_loaded: handle.status.chain_loaded(),
            sample_rate: handle.status.rate(),
            sink: SINK_NODE.into(),
            source: SOURCE_NODE.into(),
            mic: handle.status.mic(),
            error: handle.status.error(),
        }
    }

    fn sample_rate(&self) -> u32 {
        let rate = self.status().sample_rate;
        if rate > 0 { rate } else { audio::SAMPLE_RATE }
    }

    // -- preset ------------------------------------------------------------

    pub fn preset(&self) -> Preset {
        self.preset.lock().map(|p| p.clone()).unwrap_or_default()
    }

    /// Mutate the preset, rebuild the graph and persist.
    pub fn update_preset<F>(&self, edit: F) -> Result<Preset>
    where
        F: FnOnce(&mut Preset),
    {
        let snapshot = {
            let mut preset = self.preset.lock().map_err(|_| lock_error())?;
            edit(&mut preset);
            preset.clone()
        };

        self.reload_chain(&snapshot)?;
        self.persist();
        Ok(snapshot)
    }

    /// Point a convolver at an impulse response, or clear it.
    ///
    /// The kernel is decoded once to compute an energy-normalisation factor, so
    /// a loud impulse response cannot slam the chain into clipping.
    pub fn set_effect_ir(&self, id: u64, path: Option<String>) -> Result<Preset> {
        let path = path.filter(|path| !path.trim().is_empty());
        let norm = match path.as_deref() {
            Some(path) => ir_energy_norm(&sound::decode(Path::new(path))?.samples),
            None => 1.0,
        };
        self.update_preset(|preset| {
            if let Some(effect) = preset.extras.iter_mut().find(|effect| effect.id == id) {
                effect.ir = path;
                effect.ir_norm = norm;
            }
        })
    }

    /// Push the current preset to the graph without changing it.
    pub fn apply_preset(&self) -> Result<Preset> {
        let preset = self.preset();
        self.reload_chain(&preset)?;
        Ok(preset)
    }

    /// Tear the virtual devices down (used when quitting or switching backend).
    pub fn stop_chain(&self) -> Result<()> {
        let guard = self.handle.lock().map_err(|_| lock_error())?;
        let Some(handle) = guard.as_ref() else {
            return Err(EngineError::NotRunning);
        };
        handle
            .chain_cmds
            .push(ChainCmd::Unload)
            .map_err(|_| EngineError::Message("chain command queue is full".into()))
    }

    fn reload_chain(&self, preset: &Preset) -> Result<()> {
        let guard = self.handle.lock().map_err(|_| lock_error())?;
        let Some(handle) = guard.as_ref() else {
            return Err(EngineError::NotRunning);
        };
        handle
            .chain_cmds
            .push(ChainCmd::Load(preset.clone()))
            .map_err(|_| EngineError::Message("chain command queue is full".into()))
    }

    /// Frequency response of the current preset, in dB.
    pub fn curve(&self, points: usize) -> Vec<f32> {
        dsp::curve(&self.preset(), self.sample_rate() as f32, points)
    }

    // -- microphone --------------------------------------------------------

    /// Node name the engine captures as its microphone (`None` = system default).
    pub fn mic_source(&self) -> Option<String> {
        self.mic_source
            .lock()
            .ok()
            .and_then(|mic| mic.clone())
            .filter(|mic| !mic.is_empty())
    }

    /// Pick the microphone. Rebuilds the capture stream in place, keeping the
    /// effects chain and the soundboard untouched.
    pub fn set_mic_source(&self, target: Option<String>) -> Result<Option<String>> {
        let target = target.filter(|mic| !mic.is_empty());
        *self.mic_source.lock().map_err(|_| lock_error())? = target.clone();
        if let Ok(guard) = self.handle.lock() {
            if let Some(handle) = guard.as_ref() {
                if let Ok(mut cfg) = handle.stream_cfg.lock() {
                    cfg.mic_source = target.clone();
                }
                handle.request_restart();
            }
        }
        self.persist();
        Ok(target)
    }

    // -- devices / monitoring ----------------------------------------------

    /// PipeWire nodes currently available, split into sinks and sources.
    pub fn devices(&self) -> (Vec<AudioDevice>, Vec<AudioDevice>) {
        let guard = self.handle.lock().ok();
        let list = guard
            .as_ref()
            .and_then(|h| h.as_ref())
            .and_then(|h| h.devices.lock().ok().map(|d| d.clone()))
            .unwrap_or_default();
        if list.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut sinks = Vec::new();
        let mut sources = Vec::new();
        for device in list {
            if device.sink {
                sinks.push(device);
            } else {
                sources.push(device);
            }
        }
        (sinks, sources)
    }

    pub fn monitor(&self) -> MonitorConfig {
        self.monitor.lock().map(|m| m.clone()).unwrap_or_default()
    }

    // -- client streams ----------------------------------------------------

    /// Applications currently playing into or recording from the graph.
    ///
    /// Only streams with a live link to one of Sonora's own virtual devices are
    /// returned, mirroring what EasyEffects calls Players and Recorders.
    pub fn streams(&self) -> Vec<AudioStream> {
        let handle = self.handle.lock().ok();
        let Some(handle) = handle.as_ref().and_then(|h| h.as_ref()) else {
            return Vec::new();
        };
        let list = handle.streams.lock().map(|s| s.clone()).unwrap_or_default();
        if list.is_empty() {
            return list;
        }
        let (sink, source) = handle
            .graph
            .lock()
            .map(|g| (g.sink, g.source))
            .unwrap_or((None, None));
        let links = handle.links.lock().map(|l| l.clone()).unwrap_or_default();
        list.into_iter()
            .filter(|stream| {
                if stream.playback {
                    sink.is_some_and(|sink| {
                        links
                            .iter()
                            .any(|(output, input)| *output == stream.id && *input == sink)
                    })
                } else {
                    source.is_some_and(|source| {
                        links
                            .iter()
                            .any(|(output, input)| *output == source && *input == stream.id)
                    })
                }
            })
            .collect()
    }

    /// Change one application stream's volume (linear, 1.0 is unity). The
    /// stream is matched by its PipeWire global id.
    pub fn set_stream_volume(&self, id: u32, volume: f32) -> Result<()> {
        let handle = self.handle.lock().map_err(|_| lock_error())?;
        if let Some(handle) = handle.as_ref() {
            handle
                .stream_cmds
                .push(StreamCmd::Volume {
                    id,
                    volume: volume.clamp(0.0, 1.5),
                })
                .map_err(|_| EngineError::Message("stream command queue is full".into()))?;
        }
        Ok(())
    }

    pub fn set_stream_mute(&self, id: u32, muted: bool) -> Result<()> {
        let handle = self.handle.lock().map_err(|_| lock_error())?;
        if let Some(handle) = handle.as_ref() {
            handle
                .stream_cmds
                .push(StreamCmd::Mute { id, muted })
                .map_err(|_| EngineError::Message("stream command queue is full".into()))?;
        }
        Ok(())
    }

    /// Update monitoring / test-signal settings. Gain, waveform and frequency
    /// apply immediately; switching the output device rebuilds the streams.
    pub fn set_monitor(&self, config: MonitorConfig) -> Result<MonitorConfig> {
        let previous = self.monitor();
        {
            let mut slot = self.monitor.lock().map_err(|_| lock_error())?;
            *slot = config.clone();
        }
        if let Ok(guard) = self.handle.lock() {
            if let Some(handle) = guard.as_ref() {
                handle.live.apply(&config);
                if previous.device != config.device {
                    if let Ok(mut cfg) = handle.stream_cfg.lock() {
                        cfg.monitor_device = config.device.clone();
                    }
                    handle.request_restart();
                }
            }
        }
        self.persist();
        Ok(config)
    }

    /// Peak level of the microphone tap, before the effects chain.
    pub fn mic_meters(&self) -> Meters {
        self.handle
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|h| h.mic_level()))
            .unwrap_or_default()
    }

    /// Assign (or clear) the in-app shortcut of a pad.
    pub fn set_pad_hotkey(&self, id: u64, hotkey: Option<String>) -> Result<()> {
        let hotkey = hotkey
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty());
        {
            let mut pads = self.pads.lock().map_err(|_| lock_error())?;
            let pad = pads
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or(EngineError::UnknownPad(id))?;
            pad.hotkey = hotkey;
        }
        self.persist();
        Ok(())
    }

    // -- master / meters ---------------------------------------------------

    pub fn master(&self) -> f32 {
        *self.master.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_master(&self, value: f32) -> Result<f32> {
        let value = value.clamp(0.0, 2.0);
        *self.master.lock().map_err(|_| lock_error())? = value;
        if let Ok(guard) = self.handle.lock() {
            if let Some(handle) = guard.as_ref() {
                let _ = handle.audio_cmds.push(AudioCmd::Master(value));
            }
        }
        self.persist();
        Ok(value)
    }

    pub fn meters(&self) -> Meters {
        let mut meters = self
            .handle
            .lock()
            .ok()
            .and_then(|g| {
                g.as_ref().map(|h| {
                    let mut snapshot = h.meters.snapshot();
                    let mic = h.mic_level();
                    snapshot.mic_l = mic.peak_l;
                    snapshot.mic_r = mic.peak_r;
                    snapshot
                })
            })
            .unwrap_or_default();
        meters.mic_l = meters.mic_l.max(0.0);
        meters.mic_r = meters.mic_r.max(0.0);
        meters
    }

    // -- soundboard --------------------------------------------------------

    pub fn pads(&self) -> Vec<SoundPad> {
        self.pads.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn import(&self, path: &Path) -> Result<SoundPad> {
        let decoded = sound::decode(path)?;
        let id = self.next_pad_id.fetch_add(1, Ordering::Relaxed);

        let pad = SoundPad {
            id,
            name: sound::display_name(path),
            path: path.to_string_lossy().into_owned(),
            volume: 1.0,
            duration_s: decoded.duration_s,
            slot: (id % 6) as u8,
            hotkey: None,
        };

        self.decoded
            .lock()
            .map_err(|_| lock_error())?
            .insert(id, decoded.samples);
        self.rates
            .lock()
            .map_err(|_| lock_error())?
            .insert(id, decoded.rate);
        self.pads
            .lock()
            .map_err(|_| lock_error())?
            .push(pad.clone());
        self.persist();
        Ok(pad)
    }

    pub fn remove_pad(&self, id: u64) -> Result<()> {
        self.pads
            .lock()
            .map_err(|_| lock_error())?
            .retain(|p| p.id != id);
        self.decoded.lock().map_err(|_| lock_error())?.remove(&id);
        self.rates.lock().map_err(|_| lock_error())?.remove(&id);
        self.persist();
        Ok(())
    }

    pub fn set_pad_volume(&self, id: u64, volume: f32) -> Result<()> {
        {
            let mut pads = self.pads.lock().map_err(|_| lock_error())?;
            if let Some(pad) = pads.iter_mut().find(|p| p.id == id) {
                pad.volume = volume.clamp(0.0, 2.0);
            }
        }
        self.persist();
        Ok(())
    }

    /// Decode a pad on demand (pads restored from disk have no samples yet).
    fn ensure_decoded(&self, pad: &SoundPad) -> Result<(Arc<[f32]>, u32)> {
        let cached = {
            let decoded = self.decoded.lock().map_err(|_| lock_error())?;
            let rate = self.rates.lock().ok().and_then(|r| r.get(&pad.id).copied());
            decoded.get(&pad.id).cloned().zip(rate)
        };
        if let Some((samples, rate)) = cached {
            return Ok((samples, rate));
        }

        let decoded = sound::decode(Path::new(&pad.path))?;
        let samples = decoded.samples.clone();
        let rate = decoded.rate;
        self.decoded
            .lock()
            .map_err(|_| lock_error())?
            .insert(pad.id, samples.clone());
        self.rates
            .lock()
            .map_err(|_| lock_error())?
            .insert(pad.id, rate);
        Ok((samples, rate))
    }

    pub fn play(&self, id: u64) -> Result<()> {
        let pad = self
            .pads
            .lock()
            .map_err(|_| lock_error())?
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| EngineError::Message("unknown pad".into()))?;

        let (data, rate) = self.ensure_decoded(&pad)?;

        let guard = self.handle.lock().map_err(|_| lock_error())?;
        let Some(handle) = guard.as_ref() else {
            return Err(EngineError::NotRunning);
        };
        handle
            .audio_cmds
            .push(AudioCmd::Play {
                id,
                data,
                rate,
                channels: 2,
                gain: pad.volume,
            })
            .map_err(|_| EngineError::Message("audio command queue is full".into()))
    }

    pub fn stop(&self, id: u64) -> Result<()> {
        if let Ok(guard) = self.handle.lock() {
            if let Some(handle) = guard.as_ref() {
                let _ = handle.audio_cmds.push(AudioCmd::Stop { id });
            }
        }
        Ok(())
    }

    pub fn stop_all(&self) -> Result<()> {
        if let Ok(guard) = self.handle.lock() {
            if let Some(handle) = guard.as_ref() {
                let _ = handle.audio_cmds.push(AudioCmd::StopAll);
            }
        }
        Ok(())
    }

    // -- persistence -------------------------------------------------------

    fn load_config(&mut self) {
        let Ok(raw) = std::fs::read_to_string(&self.config_path) else {
            return;
        };
        let Ok(config) = serde_json::from_str::<PersistedConfig>(&raw) else {
            log::warn!(
                "config at {} is unreadable, starting fresh",
                self.config_path.display()
            );
            return;
        };

        self.next_pad_id.store(
            config.pads.iter().map(|p| p.id).max().unwrap_or(0) + 1,
            Ordering::Relaxed,
        );
        *self.master.get_mut().unwrap_or_else(|e| e.into_inner()) = if config.master > 0.0 {
            config.master
        } else {
            1.0
        };
        if let Some(mic) = config.mic_source.clone() {
            *self.mic_source.get_mut().unwrap_or_else(|e| e.into_inner()) = Some(mic);
        }
        *self.monitor.get_mut().unwrap_or_else(|e| e.into_inner()) = config.monitor.clone();
        *self.preset.get_mut().unwrap_or_else(|e| e.into_inner()) = config.preset;
        *self.pads.get_mut().unwrap_or_else(|e| e.into_inner()) = config.pads;
    }

    pub fn persist(&self) {
        let config = PersistedConfig {
            preset: self.preset(),
            pads: self.pads(),
            master: self.master(),
            mic_source: self.mic_source(),
            monitor: self.monitor(),
        };
        if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&config) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&self.config_path, json) {
                    log::warn!("cannot write config: {err}");
                }
            }
            Err(err) => log::warn!("cannot serialize config: {err}"),
        }
    }
}

/// Unity-gain factor for a convolution kernel: `1 / sqrt(sum(h^2))` on one
/// channel, clamped so a near-silent impulse can still be heard.
fn ir_energy_norm(samples: &[f32]) -> f32 {
    let energy: f64 = samples
        .iter()
        .step_by(2)
        .map(|sample| (sample * sample) as f64)
        .sum();
    if energy < 1e-12 {
        return 1.0;
    }
    (1.0 / energy.sqrt()).clamp(0.0, 4.0) as f32
}

fn config_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("sonora");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("sonora");
    }
    PathBuf::from(".sonora")
}
