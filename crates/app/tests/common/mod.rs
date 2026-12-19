//! Shared isolated-temp-dir and fake-engine helpers for `sonora-app` tests.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sonora_app::engine_adapter::EngineBackend;
use sonora_app::error::AppError;
use sonora_app::session::AppSession;
use sonora_app::startup::{StartupObserver, StartupPhase, StartupPhaseEvent};
use sonora_app::state::StartupInspection;
use sonora_core::{
    EngineStatus, ExtraEffect, ExtraKind, Metadata, MonitorConfig, Preset, PresetDocumentV1,
    PresetId, SINK_NODE, SOURCE_NODE, SoundPad, Workspace,
};
use sonora_store::{ConfigV1, encode_config_v1};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "sonora-app-test-{label}-{}-{sequence}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create isolated temp dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn config_path(&self) -> PathBuf {
        self.path.join("config.json")
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.path)
            .expect("read temp dir")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn wait_ready(session: &AppSession) -> StartupInspection {
    session
        .wait_until_ready(Duration::from_secs(2))
        .unwrap_or_else(|failure| panic!("startup failed: {failure}"))
}

#[derive(Debug, Default)]
pub struct RecordingObserver {
    events: Mutex<Vec<(StartupPhase, StartupPhaseEvent, ThreadId)>>,
}

impl RecordingObserver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn events(&self) -> Vec<(StartupPhase, StartupPhaseEvent, ThreadId)> {
        self.events.lock().expect("lock observer events").clone()
    }

    pub fn thread_for(&self, phase: StartupPhase, event: StartupPhaseEvent) -> Option<ThreadId> {
        self.events()
            .into_iter()
            .find(|(recorded_phase, recorded_event, _)| {
                *recorded_phase == phase && *recorded_event == event
            })
            .map(|(_, _, thread_id)| thread_id)
    }

    pub fn all_threads(&self) -> Vec<ThreadId> {
        self.events()
            .into_iter()
            .map(|(_, _, thread_id)| thread_id)
            .collect()
    }
}

impl StartupObserver for RecordingObserver {
    fn on_phase(&self, phase: StartupPhase, event: StartupPhaseEvent) {
        self.events.lock().expect("lock observer events").push((
            phase,
            event,
            thread::current().id(),
        ));
    }
}

pub struct PhaseGateObserver {
    block_phase: StartupPhase,
    events: Mutex<Vec<(StartupPhase, StartupPhaseEvent, ThreadId)>>,
    entered_tx: Mutex<Option<Sender<ThreadId>>>,
    release_rx: Mutex<Receiver<()>>,
}

impl PhaseGateObserver {
    pub fn new(block_phase: StartupPhase) -> (Arc<Self>, Receiver<ThreadId>, Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        (
            Arc::new(Self {
                block_phase,
                events: Mutex::new(Vec::new()),
                entered_tx: Mutex::new(Some(entered_tx)),
                release_rx: Mutex::new(release_rx),
            }),
            entered_rx,
            release_tx,
        )
    }

    pub fn events(&self) -> Vec<(StartupPhase, StartupPhaseEvent, ThreadId)> {
        self.events.lock().expect("lock observer events").clone()
    }

    pub fn thread_for(&self, phase: StartupPhase, event: StartupPhaseEvent) -> Option<ThreadId> {
        self.events()
            .into_iter()
            .find(|(recorded_phase, recorded_event, _)| {
                *recorded_phase == phase && *recorded_event == event
            })
            .map(|(_, _, thread_id)| thread_id)
    }
}

impl StartupObserver for PhaseGateObserver {
    fn on_phase(&self, phase: StartupPhase, event: StartupPhaseEvent) {
        let thread_id = thread::current().id();
        self.events
            .lock()
            .expect("lock observer events")
            .push((phase, event, thread_id));
        if phase == self.block_phase && event == StartupPhaseEvent::Started {
            if let Some(entered_tx) = self.entered_tx.lock().expect("lock entered").take() {
                let _ = entered_tx.send(thread_id);
            }
            let _ = self.release_rx.lock().expect("lock release").recv();
        }
    }
}

pub fn legacy_v0_fixture_bytes() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../store/tests/fixtures/legacy-config-v0-minimal.json");
    fs::read(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

pub fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).expect("write fixture");
}

pub fn read_bytes(path: &Path) -> Vec<u8> {
    fs::read(path).expect("read file")
}

pub fn base_v1_config() -> ConfigV1 {
    let workspace = Workspace::default();
    let preset_id = PresetId::new("default").expect("valid preset id");
    let preset =
        PresetDocumentV1::new(preset_id, Preset::default()).associated_with(workspace.id.clone());
    ConfigV1 {
        schema_version: ConfigV1::SCHEMA_VERSION,
        workspace,
        preset,
        pads: Vec::new(),
        master: 0.8,
        mic_source: None,
        monitor: MonitorConfig::default(),
        extensions: Metadata::new(),
    }
}

pub fn v1_with_effect() -> ConfigV1 {
    let mut config = base_v1_config();
    config
        .preset
        .preset
        .extras
        .push(ExtraEffect::new(1, ExtraKind::Compressor));
    config
}

pub fn write_v1(path: &Path, config: &ConfigV1) -> Vec<u8> {
    let bytes = encode_config_v1(config).expect("encode v1 config");
    write_bytes(path, &bytes);
    bytes
}

#[derive(Debug, Default)]
pub struct FakeState {
    pub start_calls: u32,
    pub stop_calls: u32,
    pub apply_preset_calls: u32,
    pub set_effect_ir_calls: u32,
    pub set_master_calls: u32,
    pub set_mic_source_calls: u32,
    pub set_monitor_calls: u32,
    pub set_pad_volume_calls: u32,
    pub set_pad_hotkey_calls: u32,
    pub remove_pad_calls: u32,
    pub set_stream_volume_calls: u32,
    pub set_stream_mute_calls: u32,
    pub running: bool,
    pub last_preset: Option<Preset>,
    pub last_master: Option<f32>,
    pub last_mic_source: Option<Option<String>>,
    pub last_monitor: Option<MonitorConfig>,
    pub last_pad_volume: Option<(u64, f32)>,
    pub last_stream_volume: Option<(u32, f32)>,
    pub last_stream_mute: Option<(u32, bool)>,
    pub last_ir: Option<(u64, Option<String>)>,
    pub fail_start: bool,
    pub fail_master: bool,
    pub fail_apply_preset: bool,
    pub call_threads: Vec<(&'static str, ThreadId)>,
}

impl FakeState {
    pub fn threads_for(&self, method: &'static str) -> Vec<ThreadId> {
        self.call_threads
            .iter()
            .filter_map(|(recorded, thread_id)| (*recorded == method).then_some(*thread_id))
            .collect()
    }

    pub fn all_threads(&self) -> Vec<ThreadId> {
        self.call_threads
            .iter()
            .map(|(_, thread_id)| *thread_id)
            .collect()
    }
}

pub struct FakeEngine {
    shared: Arc<Mutex<FakeState>>,
}

impl FakeEngine {
    pub fn new() -> (Self, Arc<Mutex<FakeState>>) {
        let shared = Arc::new(Mutex::new(FakeState::default()));
        (
            Self {
                shared: Arc::clone(&shared),
            },
            shared,
        )
    }

    fn with_state<T>(&self, method: &'static str, f: impl FnOnce(&mut FakeState) -> T) -> T {
        let mut guard = self.shared.lock().expect("lock fake state");
        guard.call_threads.push((method, thread::current().id()));
        f(&mut guard)
    }

    fn status_from(state: &FakeState) -> EngineStatus {
        EngineStatus {
            running: state.running,
            chain_loaded: state.running,
            sample_rate: if state.running { 48_000 } else { 0 },
            sink: SINK_NODE.into(),
            source: SOURCE_NODE.into(),
            mic: state.last_mic_source.clone().flatten(),
            error: None,
        }
    }
}

impl EngineBackend for FakeEngine {
    fn start(&mut self) -> Result<EngineStatus, AppError> {
        self.with_state("start", |state| {
            state.start_calls += 1;
            if state.fail_start {
                return Err(AppError::Engine("fake start failure".into()));
            }
            state.running = true;
            Ok(Self::status_from(state))
        })
    }

    fn stop(&mut self) -> Result<(), AppError> {
        self.with_state("stop", |state| {
            state.stop_calls += 1;
            state.running = false;
            Ok(())
        })
    }

    fn status(&mut self) -> EngineStatus {
        self.with_state("status", |state| Self::status_from(state))
    }

    fn apply_preset(&mut self, preset: &Preset) -> Result<(), AppError> {
        self.with_state("apply_preset", |state| {
            state.apply_preset_calls += 1;
            if state.fail_apply_preset {
                return Err(AppError::Engine("fake apply failure".into()));
            }
            state.last_preset = Some(preset.clone());
            Ok(())
        })
    }

    fn set_effect_ir(&mut self, id: u64, path: Option<String>) -> Result<(), AppError> {
        self.with_state("set_effect_ir", |state| {
            state.set_effect_ir_calls += 1;
            state.last_ir = Some((id, path));
            Ok(())
        })
    }

    fn set_master(&mut self, master: f32) -> Result<(), AppError> {
        self.with_state("set_master", |state| {
            state.set_master_calls += 1;
            if state.fail_master {
                return Err(AppError::Engine("fake master failure".into()));
            }
            state.last_master = Some(master);
            Ok(())
        })
    }

    fn select_mic_source(&mut self, source: Option<String>) -> Result<(), AppError> {
        self.with_state("select_mic_source", |state| {
            state.set_mic_source_calls += 1;
            state.last_mic_source = Some(source);
            Ok(())
        })
    }

    fn set_monitor(&mut self, monitor: &MonitorConfig) -> Result<(), AppError> {
        self.with_state("set_monitor", |state| {
            state.set_monitor_calls += 1;
            state.last_monitor = Some(monitor.clone());
            Ok(())
        })
    }

    fn set_pad_volume(&mut self, id: u64, volume: f32) -> Result<(), AppError> {
        self.with_state("set_pad_volume", |state| {
            state.set_pad_volume_calls += 1;
            state.last_pad_volume = Some((id, volume));
            Ok(())
        })
    }

    fn set_pad_hotkey(&mut self, id: u64, hotkey: Option<String>) -> Result<(), AppError> {
        self.with_state("set_pad_hotkey", |state| {
            state.set_pad_hotkey_calls += 1;
            let _ = (id, hotkey);
            Ok(())
        })
    }

    fn remove_pad(&mut self, id: u64) -> Result<(), AppError> {
        self.with_state("remove_pad", |state| {
            state.remove_pad_calls += 1;
            let _ = id;
            Ok(())
        })
    }

    fn set_stream_volume(&mut self, id: u32, volume: f32) -> Result<(), AppError> {
        self.with_state("set_stream_volume", |state| {
            state.set_stream_volume_calls += 1;
            state.last_stream_volume = Some((id, volume));
            Ok(())
        })
    }

    fn set_stream_mute(&mut self, id: u32, muted: bool) -> Result<(), AppError> {
        self.with_state("set_stream_mute", |state| {
            state.set_stream_mute_calls += 1;
            state.last_stream_mute = Some((id, muted));
            Ok(())
        })
    }
}

pub fn pad_fixture(id: u64) -> SoundPad {
    SoundPad {
        id,
        name: "Pad One".into(),
        path: "/tmp/pad-one.wav".into(),
        volume: 0.75,
        duration_s: 1.5,
        slot: 1,
        hotkey: Some("Ctrl+1".into()),
    }
}
