//! `EngineController` — the F0 bridge between QML and `sonora-engine`.
//!
//! Design rules proven by this spike:
//!
//! * No engine call happens on the Qt thread. `Engine::start`, playback, status
//!   and meter reads run on one dedicated worker thread.
//! * Data reaches QML only through `CxxQtThread::queue`, i.e. queued onto the Qt
//!   event loop, never by touching a QObject from another thread.
//! * UI → engine requests travel the other way through a channel, so the Qt
//!   thread never blocks on PipeWire, LV2 loading, decoding or config writes.

use std::{
    path::PathBuf,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;
use sonora_core::{BandKind, ExtraKind};
use sonora_engine::Engine;

/// Meter/status refresh rate. 30 Hz is enough for a level meter and keeps the
/// engine mutex traffic negligible.
const REFRESH: Duration = Duration::from_millis(33);

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// QString from the Qt core library.
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, running)]
        #[qproperty(bool, chain_loaded, cxx_name = "chainLoaded")]
        #[qproperty(bool, starting)]
        #[qproperty(i32, sample_rate, cxx_name = "sampleRate")]
        #[qproperty(QString, sink)]
        #[qproperty(QString, source)]
        #[qproperty(QString, mic)]
        #[qproperty(QString, error)]
        #[qproperty(QString, last_action, cxx_name = "lastAction")]
        #[qproperty(f64, peak_left, cxx_name = "peakLeft")]
        #[qproperty(f64, peak_right, cxx_name = "peakRight")]
        #[qproperty(f64, mic_left, cxx_name = "micLeft")]
        #[qproperty(f64, mic_right, cxx_name = "micRight")]
        #[qproperty(f64, master)]
        #[qproperty(i32, pads_count, cxx_name = "padsCount")]
        #[qproperty(f64, first_pad_id, cxx_name = "firstPadId")]
        #[qproperty(QString, preset_name, cxx_name = "presetName")]
        #[qproperty(i32, band_count, cxx_name = "bandCount")]
        #[qproperty(bool, limiter_enabled, cxx_name = "limiterEnabled")]
        #[qproperty(bool, limiter_available, cxx_name = "limiterAvailable")]
        #[qproperty(bool, limiter_active, cxx_name = "limiterActive")]
        #[qproperty(i32, extra_count, cxx_name = "extraCount")]
        #[qproperty(i32, active_effects_count, cxx_name = "activeEffectsCount")]
        #[qproperty(QString, input_device, cxx_name = "inputDevice")]
        #[qproperty(QString, output_device, cxx_name = "outputDevice")]
        #[qproperty(QString, monitor_mode, cxx_name = "monitorMode")]
        #[qproperty(QString, pads_json, cxx_name = "padsJson")]
        #[qproperty(QString, streams_json, cxx_name = "streamsJson")]
        #[qproperty(QString, devices_json, cxx_name = "devicesJson")]
        #[qproperty(QString, preset_json, cxx_name = "presetJson")]
        #[qproperty(QString, curve_json, cxx_name = "curveJson")]
        #[qproperty(QString, monitor_json, cxx_name = "monitorJson")]
        #[qproperty(i32, ticks)]
        type EngineController = super::EngineControllerRust;

        /// Emitted on the Qt thread for every meter frame.
        #[qsignal]
        #[cxx_name = "meterTick"]
        fn meter_tick(self: Pin<&mut Self>, left: f64, right: f64);

        /// Starts the audio engine on the worker thread. Safe to call twice.
        #[qinvokable]
        #[cxx_name = "startEngine"]
        fn start_engine(self: Pin<&mut Self>);

        /// Plays a short generated tone through the real soundboard mixer, so
        /// the meters show genuine audio instead of silence.
        #[qinvokable]
        #[cxx_name = "playTestClip"]
        fn play_test_clip(self: Pin<&mut Self>);

        /// Sets the engine master gain (0.0 ..= 1.0).
        #[qinvokable]
        #[cxx_name = "requestMaster"]
        fn request_master(self: Pin<&mut Self>, value: f64);

        /// Plays one real soundboard pad by id.
        #[qinvokable]
        #[cxx_name = "playPad"]
        fn play_pad(self: Pin<&mut Self>, id: f64);

        /// Plays the first pad, used by the Home quick action.
        #[qinvokable]
        #[cxx_name = "playFirstPad"]
        fn play_first_pad(self: Pin<&mut Self>);

        /// Re-applies the current preset to the live filter chain.
        #[qinvokable]
        #[cxx_name = "applyPreset"]
        fn apply_preset(self: Pin<&mut Self>);

        /// Decodes a sound file and appends it as a soundboard pad.
        #[qinvokable]
        #[cxx_name = "importPad"]
        fn import_pad(self: Pin<&mut Self>, path: QString);

        /// Removes a soundboard pad from the engine.
        #[qinvokable]
        #[cxx_name = "removePad"]
        fn remove_pad(self: Pin<&mut Self>, id: f64);

        /// Sets one pad gain (0.0 ..= 2.0).
        #[qinvokable]
        #[cxx_name = "setPadVolume"]
        fn set_pad_volume(self: Pin<&mut Self>, id: f64, volume: f64);

        /// Stops every pad that is currently playing.
        #[qinvokable]
        #[cxx_name = "stopAllPads"]
        fn stop_all_pads(self: Pin<&mut Self>);

        /// Sets one equalizer band gain in dB.
        #[qinvokable]
        #[cxx_name = "setBandGain"]
        fn set_band_gain(self: Pin<&mut Self>, index: i32, gain: f64);

        /// Enables or disables one equalizer band.
        #[qinvokable]
        #[cxx_name = "setBandEnabled"]
        fn set_band_enabled(self: Pin<&mut Self>, index: i32, enabled: bool);

        /// Changes one band filter type.
        #[qinvokable]
        #[cxx_name = "setBandKind"]
        fn set_band_kind(self: Pin<&mut Self>, index: i32, kind: QString);

        /// Moves one band in frequency.
        #[qinvokable]
        #[cxx_name = "setBandFreq"]
        fn set_band_freq(self: Pin<&mut Self>, index: i32, freq: f64);

        /// Changes one band resonance.
        #[qinvokable]
        #[cxx_name = "setBandQ"]
        fn set_band_q(self: Pin<&mut Self>, index: i32, q: f64);

        /// Flattens every band to 0 dB.
        #[qinvokable]
        #[cxx_name = "resetEq"]
        fn reset_eq(self: Pin<&mut Self>);

        /// Enables or disables the whole equalizer.
        #[qinvokable]
        #[cxx_name = "updateEq"]
        fn update_eq(self: Pin<&mut Self>, enabled: bool);

        /// Changes the global preamp gain.
        #[qinvokable]
        #[cxx_name = "updatePreamp"]
        fn update_preamp(self: Pin<&mut Self>, db: f64);

        /// Changes the output gain.
        #[qinvokable]
        #[cxx_name = "updateOutputGain"]
        fn update_output_gain(self: Pin<&mut Self>, db: f64);

        /// Changes the limiter threshold.
        #[qinvokable]
        #[cxx_name = "updateLimiterThreshold"]
        fn update_limiter_threshold(self: Pin<&mut Self>, db: f64);

        /// Changes the limiter release time.
        #[qinvokable]
        #[cxx_name = "updateLimiterRelease"]
        fn update_limiter_release(self: Pin<&mut Self>, ms: f64);

        /// Assigns a hotkey label to a pad.
        #[qinvokable]
        #[cxx_name = "setPadHotkey"]
        fn set_pad_hotkey(self: Pin<&mut Self>, id: f64, hotkey: QString);

        /// Enables or disables the brick-wall limiter.
        #[qinvokable]
        #[cxx_name = "updateLimiter"]
        fn update_limiter(self: Pin<&mut Self>, enabled: bool);

        /// Enables or disables one extra module.
        #[qinvokable]
        #[cxx_name = "updateExtra"]
        fn update_extra(self: Pin<&mut Self>, id: f64, enabled: bool);

        /// Removes one extra module from the chain.
        #[qinvokable]
        #[cxx_name = "removeExtra"]
        fn remove_extra(self: Pin<&mut Self>, id: f64);

        /// Appends an extra module; `kind` is one of the `ExtraKind` names.
        #[qinvokable]
        #[cxx_name = "addExtra"]
        fn add_extra(self: Pin<&mut Self>, kind: QString);

        /// Selects the microphone node; an empty string restores the default.
        #[qinvokable]
        #[cxx_name = "selectMicSource"]
        fn select_mic_source(self: Pin<&mut Self>, name: QString);

        /// Selects the monitoring mode: off, loopback or tone.
        #[qinvokable]
        #[cxx_name = "updateMonitor"]
        fn update_monitor(self: Pin<&mut Self>, mode: QString);

        /// Selects the monitoring sink; an empty string restores the default.
        #[qinvokable]
        #[cxx_name = "selectMonitorDevice"]
        fn select_monitor_device(self: Pin<&mut Self>, name: QString);

        /// Sets one application stream volume.
        #[qinvokable]
        #[cxx_name = "updateStreamVolume"]
        fn update_stream_volume(self: Pin<&mut Self>, id: i32, volume: f64);

        /// Mutes or unmutes one application stream.
        #[qinvokable]
        #[cxx_name = "updateStreamMute"]
        fn update_stream_mute(self: Pin<&mut Self>, id: i32, muted: bool);
    }

    impl cxx_qt::Threading for EngineController {}
    impl cxx_qt::Initialize for EngineController {}
}

/// Requests from the Qt thread to the engine worker.
enum WorkerCommand {
    PlayTestClip,
    PlayPad(u64),
    SetMaster(f64),
    ApplyPreset,
    ImportPad(String),
    RemovePad(u64),
    SetPadVolume(u64, f64),
    StopAllPads,
    SetBandGain(i32, f64),
    SetBandEnabled(i32, bool),
    SetBandKind(i32, String),
    SetBandFreq(i32, f64),
    SetBandQ(i32, f64),
    ResetEq,
    SetEqEnabled(bool),
    SetPreamp(f64),
    SetOutputGain(f64),
    SetLimiterThreshold(f64),
    SetLimiterRelease(f64),
    SetPadHotkey(u64, Option<String>),
    SetLimiter(bool),
    SetExtraEnabled(u64, bool),
    RemoveExtra(u64),
    AddExtra(ExtraKind),
    SetMicSource(Option<String>),
    SetMonitorMode(String),
    SetMonitorDevice(Option<String>),
    SetStreamVolume(u32, f64),
    SetStreamMute(u32, bool),
}

/// Facts that change rarely (preset, pads, devices). Refreshed once a second
/// instead of on every meter frame.
struct Facts {
    master: f64,
    pads_count: i32,
    first_pad_id: f64,
    preset_name: QString,
    band_count: i32,
    limiter_enabled: bool,
    limiter_available: bool,
    limiter_active: bool,
    extra_count: i32,
    active_effects_count: i32,
    input_device: QString,
    output_device: QString,
    monitor_mode: QString,
    pads_json: QString,
    streams_json: QString,
    devices_json: QString,
    preset_json: QString,
    curve_json: QString,
    monitor_json: QString,
}

fn json_string<T: serde::Serialize>(value: &T) -> QString {
    QString::from(
        serde_json::to_string(value)
            .unwrap_or_else(|_| "null".into())
            .as_str(),
    )
}

fn gather_facts(engine: &Engine) -> Facts {
    let preset = engine.preset();
    let pads = engine.pads();
    let streams = engine.streams();
    let monitor = engine.monitor();
    let (sinks, sources) = engine.devices();
    let mic = engine.mic_source();

    let input = match &mic {
        Some(name) => sources
            .iter()
            .find(|device| &device.name == name)
            .map(|device| device.description.clone())
            .unwrap_or_else(|| name.clone()),
        None => sources
            .iter()
            .find(|device| device.default)
            .map(|device| device.description.clone())
            .unwrap_or_else(|| "System default".to_string()),
    };

    let output = monitor
        .device
        .as_ref()
        .and_then(|name| sinks.iter().find(|device| &device.name == name))
        .map(|device| device.description.clone())
        .or_else(|| {
            sinks
                .iter()
                .find(|device| device.default)
                .map(|device| device.description.clone())
        })
        .unwrap_or_else(|| "System default".to_string());

    let limiter_available = sonora_engine::filterchain::limiter_available();
    let limiter_active = sonora_engine::filterchain::limiter_is_active(&preset);
    let extra_count = preset
        .extras
        .iter()
        .filter(|extra| sonora_engine::filterchain::extra_is_active(extra))
        .count() as i32;
    let band_count = preset.active_bands().count() as i32;
    let active_effects_count = band_count + i32::from(limiter_active) + extra_count;

    Facts {
        master: engine.master() as f64,
        pads_count: pads.len() as i32,
        first_pad_id: pads.first().map(|pad| pad.id as f64).unwrap_or(0.0),
        preset_name: QString::from(preset.name.as_str()),
        band_count,
        limiter_enabled: preset.limiter.enabled,
        limiter_available,
        limiter_active,
        extra_count,
        active_effects_count,
        input_device: QString::from(input.as_str()),
        output_device: QString::from(output.as_str()),
        monitor_mode: QString::from(format!("{:?}", monitor.mode).to_lowercase().as_str()),
        pads_json: json_string(&pads),
        streams_json: json_string(&streams),
        devices_json: json_string(&serde_json::json!({ "sinks": sinks, "sources": sources })),
        preset_json: json_string(&preset),
        curve_json: json_string(&engine.curve(240)),
        monitor_json: json_string(&monitor),
    }
}

/// State owned by the QObject. The engine itself is `Send + Sync`, so it can be
/// shared with the worker without any extra locking on the Qt side.
pub struct EngineControllerRust {
    // Q_PROPERTY storage (CXX-Qt keeps the values on the Rust struct).
    running: bool,
    chain_loaded: bool,
    starting: bool,
    sample_rate: i32,
    sink: QString,
    source: QString,
    mic: QString,
    error: QString,
    last_action: QString,
    peak_left: f64,
    peak_right: f64,
    mic_left: f64,
    mic_right: f64,
    master: f64,
    pads_count: i32,
    first_pad_id: f64,
    preset_name: QString,
    band_count: i32,
    limiter_enabled: bool,
    limiter_available: bool,
    limiter_active: bool,
    extra_count: i32,
    active_effects_count: i32,
    input_device: QString,
    output_device: QString,
    monitor_mode: QString,
    pads_json: QString,
    streams_json: QString,
    devices_json: QString,
    preset_json: QString,
    curve_json: QString,
    monitor_json: QString,
    ticks: i32,

    engine: Arc<Engine>,
    worker: Option<JoinHandle<()>>,
    commands: Option<Sender<WorkerCommand>>,
    stop: Arc<AtomicBool>,
}

impl Default for EngineControllerRust {
    fn default() -> Self {
        Self {
            running: false,
            chain_loaded: false,
            starting: true,
            sample_rate: 0,
            sink: QString::from(""),
            source: QString::from(""),
            mic: QString::from(""),
            error: QString::from(""),
            last_action: QString::from(""),
            peak_left: 0.0,
            peak_right: 0.0,
            mic_left: 0.0,
            mic_right: 0.0,
            master: 1.0,
            pads_count: 0,
            first_pad_id: 0.0,
            preset_name: QString::from("Default"),
            band_count: 0,
            limiter_enabled: false,
            limiter_available: false,
            limiter_active: false,
            extra_count: 0,
            active_effects_count: 0,
            input_device: QString::from("System default"),
            output_device: QString::from("System default"),
            monitor_mode: QString::from("off"),
            pads_json: QString::from("[]"),
            streams_json: QString::from("[]"),
            devices_json: QString::from("{\"sinks\":[],\"sources\":[]}"),
            preset_json: QString::from("null"),
            curve_json: QString::from("[]"),
            monitor_json: QString::from("null"),
            ticks: 0,
            engine: Arc::new(Engine::new()),
            worker: None,
            commands: None,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Drop for EngineControllerRust {
    fn drop(&mut self) {
        // The worker owns an `Arc<Engine>`, so it can finish its current call
        // safely; it exits at the next loop iteration. Never join here: this
        // runs on the Qt thread and must not block.
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl qobject::EngineController {
    pub fn start_engine(self: Pin<&mut Self>) {
        if self.rust().worker.is_some() {
            return;
        }

        let engine = Arc::clone(&self.rust().engine);
        let stop = Arc::clone(&self.rust().stop);
        let qt_thread = self.qt_thread();
        let (commands, receiver) = mpsc::channel();

        let spawned = thread::Builder::new()
            .name("sonora-qt-bridge".into())
            .spawn(move || run_worker(engine, qt_thread, receiver, stop));

        let mut this = self;
        this.as_mut().set_starting(true);
        match spawned {
            Ok(handle) => {
                this.as_mut().rust_mut().worker = Some(handle);
                this.as_mut().rust_mut().commands = Some(commands);
            }
            Err(err) => {
                this.as_mut().set_starting(false);
                this.as_mut().set_error(QString::from(
                    format!("bridge worker failed: {err}").as_str(),
                ));
            }
        }
    }

    pub fn play_test_clip(self: Pin<&mut Self>) {
        if let Some(commands) = &self.rust().commands {
            let _ = commands.send(WorkerCommand::PlayTestClip);
        }
    }

    pub fn request_master(self: Pin<&mut Self>, value: f64) {
        let clamped = value.clamp(0.0, 1.0);
        let mut this = self;
        this.as_mut().rust_mut().master = clamped;
        if let Some(commands) = &this.rust().commands {
            let _ = commands.send(WorkerCommand::SetMaster(clamped));
        }
    }

    pub fn play_pad(self: Pin<&mut Self>, id: f64) {
        if let Some(commands) = &self.rust().commands {
            let _ = commands.send(WorkerCommand::PlayPad(id.max(0.0) as u64));
        }
    }

    pub fn play_first_pad(self: Pin<&mut Self>) {
        let id = self.rust().first_pad_id;
        if id > 0.0 {
            self.play_pad(id);
        }
    }

    pub fn apply_preset(self: Pin<&mut Self>) {
        if let Some(commands) = &self.rust().commands {
            let _ = commands.send(WorkerCommand::ApplyPreset);
        }
    }

    fn send(self: &Pin<&mut Self>, command: WorkerCommand) {
        if let Some(commands) = &self.rust().commands {
            let _ = commands.send(command);
        }
    }

    pub fn import_pad(self: Pin<&mut Self>, path: QString) {
        self.send(WorkerCommand::ImportPad(path.to_string()));
    }

    pub fn remove_pad(self: Pin<&mut Self>, id: f64) {
        self.send(WorkerCommand::RemovePad(id.max(0.0) as u64));
    }

    pub fn set_pad_volume(self: Pin<&mut Self>, id: f64, volume: f64) {
        self.send(WorkerCommand::SetPadVolume(
            id.max(0.0) as u64,
            volume.clamp(0.0, 2.0),
        ));
    }

    pub fn stop_all_pads(self: Pin<&mut Self>) {
        self.send(WorkerCommand::StopAllPads);
    }

    pub fn set_band_gain(self: Pin<&mut Self>, index: i32, gain: f64) {
        self.send(WorkerCommand::SetBandGain(
            index.max(0),
            gain.clamp(-24.0, 24.0),
        ));
    }

    pub fn set_band_enabled(self: Pin<&mut Self>, index: i32, enabled: bool) {
        self.send(WorkerCommand::SetBandEnabled(index.max(0), enabled));
    }

    pub fn set_band_kind(self: Pin<&mut Self>, index: i32, kind: QString) {
        self.send(WorkerCommand::SetBandKind(index.max(0), kind.to_string()));
    }

    pub fn set_band_freq(self: Pin<&mut Self>, index: i32, freq: f64) {
        self.send(WorkerCommand::SetBandFreq(
            index.max(0),
            freq.clamp(20.0, 20_000.0),
        ));
    }

    pub fn set_band_q(self: Pin<&mut Self>, index: i32, q: f64) {
        self.send(WorkerCommand::SetBandQ(index.max(0), q.clamp(0.1, 18.0)));
    }

    pub fn reset_eq(self: Pin<&mut Self>) {
        self.send(WorkerCommand::ResetEq);
    }

    pub fn update_eq(self: Pin<&mut Self>, enabled: bool) {
        self.send(WorkerCommand::SetEqEnabled(enabled));
    }

    pub fn update_preamp(self: Pin<&mut Self>, db: f64) {
        self.send(WorkerCommand::SetPreamp(db.clamp(-24.0, 24.0)));
    }

    pub fn update_output_gain(self: Pin<&mut Self>, db: f64) {
        self.send(WorkerCommand::SetOutputGain(db.clamp(-24.0, 24.0)));
    }

    pub fn update_limiter_threshold(self: Pin<&mut Self>, db: f64) {
        self.send(WorkerCommand::SetLimiterThreshold(db.clamp(-24.0, 0.0)));
    }

    pub fn update_limiter_release(self: Pin<&mut Self>, ms: f64) {
        self.send(WorkerCommand::SetLimiterRelease(ms.clamp(10.0, 1000.0)));
    }

    pub fn set_pad_hotkey(self: Pin<&mut Self>, id: f64, hotkey: QString) {
        let value = hotkey.to_string();
        self.send(WorkerCommand::SetPadHotkey(
            id.max(0.0) as u64,
            if value.is_empty() { None } else { Some(value) },
        ));
    }

    pub fn update_limiter(self: Pin<&mut Self>, enabled: bool) {
        self.send(WorkerCommand::SetLimiter(enabled));
    }

    pub fn update_extra(self: Pin<&mut Self>, id: f64, enabled: bool) {
        self.send(WorkerCommand::SetExtraEnabled(id.max(0.0) as u64, enabled));
    }

    pub fn remove_extra(self: Pin<&mut Self>, id: f64) {
        self.send(WorkerCommand::RemoveExtra(id.max(0.0) as u64));
    }

    pub fn add_extra(self: Pin<&mut Self>, kind: QString) {
        let Some(kind) = parse_extra_kind(&kind.to_string()) else {
            return;
        };
        self.send(WorkerCommand::AddExtra(kind));
    }

    pub fn select_mic_source(self: Pin<&mut Self>, name: QString) {
        let value = name.to_string();
        self.send(WorkerCommand::SetMicSource(if value.is_empty() {
            None
        } else {
            Some(value)
        }));
    }

    pub fn update_monitor(self: Pin<&mut Self>, mode: QString) {
        self.send(WorkerCommand::SetMonitorMode(mode.to_string()));
    }

    pub fn select_monitor_device(self: Pin<&mut Self>, name: QString) {
        let value = name.to_string();
        self.send(WorkerCommand::SetMonitorDevice(if value.is_empty() {
            None
        } else {
            Some(value)
        }));
    }

    pub fn update_stream_volume(self: Pin<&mut Self>, id: i32, volume: f64) {
        self.send(WorkerCommand::SetStreamVolume(
            id.max(0) as u32,
            volume.clamp(0.0, 1.5),
        ));
    }

    pub fn update_stream_mute(self: Pin<&mut Self>, id: i32, muted: bool) {
        self.send(WorkerCommand::SetStreamMute(id.max(0) as u32, muted));
    }
}

impl cxx_qt::Initialize for qobject::EngineController {
    fn initialize(self: Pin<&mut Self>) {
        self.start_engine();
    }
}

fn run_worker(
    engine: Arc<Engine>,
    qt_thread: CxxQtThread<qobject::EngineController>,
    commands: Receiver<WorkerCommand>,
    stop: Arc<AtomicBool>,
) {
    // Starting PipeWire, loading the filter-chain and reading the config may
    // take tens of milliseconds; doing it here keeps the window responsive.
    let startup_error = engine.start().err().map(|err| err.to_string());
    let mut ticks: i32 = 0;
    let mut last_action = QString::from("engine started");
    let mut test_pad: Option<u64> = None;
    let mut facts = gather_facts(&engine);

    // F0 verification hooks. `SONORA_QT_SELFTEST` replays the real soundboard
    // clip once per 1.5 s so a screenshot can capture live meter values;
    // `SONORA_QT_TRACE` prints the peaks the bridge receives.
    let self_test = std::env::var_os("SONORA_QT_SELFTEST").is_some();
    let trace = std::env::var_os("SONORA_QT_TRACE").is_some();
    let mut last_play: Option<std::time::Instant> = None;

    loop {
        match commands.recv_timeout(REFRESH) {
            Ok(command) => {
                last_action =
                    QString::from(handle_command(&engine, command, &mut test_pad).as_str());
            }
            Err(RecvTimeoutError::Timeout) => {}
            // The QObject is gone; stop polling.
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if stop.load(Ordering::Relaxed) {
            break;
        }

        if self_test && last_play.is_none_or(|at| at.elapsed() > Duration::from_millis(1500)) {
            last_action = QString::from(
                handle_command(&engine, WorkerCommand::PlayTestClip, &mut test_pad).as_str(),
            );
            last_play = Some(std::time::Instant::now());
        }

        let meters = engine.meters();
        let status = engine.status();
        if trace && (meters.peak_l > 0.001 || meters.peak_r > 0.001) {
            eprintln!(
                "[bridge] peak L={:.3} R={:.3}",
                meters.peak_l, meters.peak_r
            );
        }
        let last_error = status
            .error
            .clone()
            .or_else(|| startup_error.clone())
            .unwrap_or_default();

        ticks = ticks.wrapping_add(1);
        if ticks % 30 == 0 {
            facts = gather_facts(&engine);
        }
        let action = last_action.clone();

        let master = facts.master;
        let pads_count = facts.pads_count;
        let first_pad_id = facts.first_pad_id;
        let preset_name = facts.preset_name.clone();
        let band_count = facts.band_count;
        let limiter_enabled = facts.limiter_enabled;
        let limiter_available = facts.limiter_available;
        let limiter_active = facts.limiter_active;
        let extra_count = facts.extra_count;
        let active_effects_count = facts.active_effects_count;
        let input_device = facts.input_device.clone();
        let output_device = facts.output_device.clone();
        let monitor_mode = facts.monitor_mode.clone();
        let pads_json = facts.pads_json.clone();
        let streams_json = facts.streams_json.clone();
        let devices_json = facts.devices_json.clone();
        let preset_json = facts.preset_json.clone();
        let curve_json = facts.curve_json.clone();
        let monitor_json = facts.monitor_json.clone();

        let queued = qt_thread.queue(move |mut qobject: Pin<&mut qobject::EngineController>| {
            qobject.as_mut().set_running(status.running);
            qobject.as_mut().set_chain_loaded(status.chain_loaded);
            qobject.as_mut().set_sample_rate(status.sample_rate as i32);
            qobject
                .as_mut()
                .set_sink(QString::from(status.sink.as_str()));
            qobject
                .as_mut()
                .set_source(QString::from(status.source.as_str()));
            qobject
                .as_mut()
                .set_mic(QString::from(status.mic.unwrap_or_default().as_str()));
            qobject
                .as_mut()
                .set_error(QString::from(last_error.as_str()));
            qobject.as_mut().set_last_action(action);
            qobject.as_mut().set_peak_left(f64::from(meters.peak_l));
            qobject.as_mut().set_peak_right(f64::from(meters.peak_r));
            qobject.as_mut().set_mic_left(f64::from(meters.mic_l));
            qobject.as_mut().set_mic_right(f64::from(meters.mic_r));
            qobject.as_mut().set_master(master);
            qobject.as_mut().set_pads_count(pads_count);
            qobject.as_mut().set_first_pad_id(first_pad_id);
            qobject.as_mut().set_preset_name(preset_name);
            qobject.as_mut().set_band_count(band_count);
            qobject.as_mut().set_limiter_enabled(limiter_enabled);
            qobject.as_mut().set_limiter_available(limiter_available);
            qobject.as_mut().set_limiter_active(limiter_active);
            qobject.as_mut().set_extra_count(extra_count);
            qobject
                .as_mut()
                .set_active_effects_count(active_effects_count);
            qobject.as_mut().set_input_device(input_device);
            qobject.as_mut().set_output_device(output_device);
            qobject.as_mut().set_monitor_mode(monitor_mode);
            qobject.as_mut().set_pads_json(pads_json);
            qobject.as_mut().set_streams_json(streams_json);
            qobject.as_mut().set_devices_json(devices_json);
            qobject.as_mut().set_preset_json(preset_json);
            qobject.as_mut().set_curve_json(curve_json);
            qobject.as_mut().set_monitor_json(monitor_json);
            qobject.as_mut().set_starting(false);
            qobject.as_mut().set_ticks(ticks);
            qobject
                .as_mut()
                .meter_tick(f64::from(meters.peak_l), f64::from(meters.peak_r));
        });

        if queued.is_err() {
            break;
        }
    }
}

fn handle_command(engine: &Engine, command: WorkerCommand, test_pad: &mut Option<u64>) -> String {
    match command {
        WorkerCommand::PlayPad(id) => match engine.play(id) {
            Ok(()) => format!("playing pad {id}"),
            Err(err) => format!("play pad {id} failed: {err}"),
        },
        WorkerCommand::SetMaster(value) => match engine.set_master(value as f32) {
            Ok(applied) => format!("master {:.0}%", applied * 100.0),
            Err(err) => format!("set master failed: {err}"),
        },
        WorkerCommand::ApplyPreset => match engine.apply_preset() {
            Ok(preset) => format!("applied preset {}", preset.name),
            Err(err) => format!("apply preset failed: {err}"),
        },
        WorkerCommand::ImportPad(path) => match engine.import(std::path::Path::new(&path)) {
            Ok(pad) => format!("imported pad {} ({})", pad.name, pad.id),
            Err(err) => format!("import pad failed: {err}"),
        },
        WorkerCommand::RemovePad(id) => match engine.remove_pad(id) {
            Ok(()) => format!("removed pad {id}"),
            Err(err) => format!("remove pad {id} failed: {err}"),
        },
        WorkerCommand::SetPadVolume(id, volume) => match engine.set_pad_volume(id, volume as f32) {
            Ok(()) => format!("pad {id} volume {:.0}%", volume * 100.0),
            Err(err) => format!("pad {id} volume failed: {err}"),
        },
        WorkerCommand::StopAllPads => match engine.stop_all() {
            Ok(()) => "stopped all pads".to_string(),
            Err(err) => format!("stop pads failed: {err}"),
        },
        WorkerCommand::SetBandGain(index, gain) => {
            match engine.update_preset(|preset| {
                if let Some(band) = preset.bands.get_mut(index as usize) {
                    band.gain_db = gain as f32;
                }
            }) {
                Ok(_) => format!("band {index} gain {gain:.1} dB"),
                Err(err) => format!("band {index} gain failed: {err}"),
            }
        }
        WorkerCommand::SetBandEnabled(index, enabled) => {
            match engine.update_preset(|preset| {
                if let Some(band) = preset.bands.get_mut(index as usize) {
                    band.enabled = enabled;
                }
            }) {
                Ok(_) => format!("band {index} enabled={enabled}"),
                Err(err) => format!("band {index} toggle failed: {err}"),
            }
        }
        WorkerCommand::SetBandKind(index, kind) => {
            let kind = parse_band_kind(&kind);
            match engine.update_preset(|preset| {
                if let Some(band) = preset.bands.get_mut(index as usize) {
                    band.kind = kind;
                }
            }) {
                Ok(_) => format!("band {index} type {kind:?}"),
                Err(err) => format!("band {index} type failed: {err}"),
            }
        }
        WorkerCommand::SetBandFreq(index, freq) => {
            match engine.update_preset(|preset| {
                if let Some(band) = preset.bands.get_mut(index as usize) {
                    band.freq = freq as f32;
                }
            }) {
                Ok(_) => format!("band {index} {freq:.0} Hz"),
                Err(err) => format!("band {index} frequency failed: {err}"),
            }
        }
        WorkerCommand::SetBandQ(index, q) => {
            match engine.update_preset(|preset| {
                if let Some(band) = preset.bands.get_mut(index as usize) {
                    band.q = q as f32;
                }
            }) {
                Ok(_) => format!("band {index} Q {q:.1}"),
                Err(err) => format!("band {index} Q failed: {err}"),
            }
        }
        WorkerCommand::ResetEq => match engine.update_preset(|preset| {
            for band in &mut preset.bands {
                band.gain_db = 0.0;
            }
        }) {
            Ok(_) => "equalizer flattened".to_string(),
            Err(err) => format!("reset equalizer failed: {err}"),
        },
        WorkerCommand::SetEqEnabled(enabled) => match engine.update_preset(|preset| {
            for band in &mut preset.bands {
                band.enabled = enabled;
            }
        }) {
            Ok(_) => format!("equalizer enabled={enabled}"),
            Err(err) => format!("equalizer toggle failed: {err}"),
        },
        WorkerCommand::SetPreamp(db) => {
            match engine.update_preset(|preset| preset.preamp_db = db as f32) {
                Ok(_) => format!("preamp {db:.1} dB"),
                Err(err) => format!("preamp failed: {err}"),
            }
        }
        WorkerCommand::SetOutputGain(db) => {
            match engine.update_preset(|preset| preset.output_gain_db = db as f32) {
                Ok(_) => format!("output gain {db:.1} dB"),
                Err(err) => format!("output gain failed: {err}"),
            }
        }
        WorkerCommand::SetLimiterThreshold(db) => {
            match engine.update_preset(|preset| preset.limiter.threshold_db = db as f32) {
                Ok(_) => format!("limiter threshold {db:.1} dB"),
                Err(err) => format!("limiter threshold failed: {err}"),
            }
        }
        WorkerCommand::SetLimiterRelease(ms) => {
            match engine.update_preset(|preset| preset.limiter.release_ms = ms as f32) {
                Ok(_) => format!("limiter release {ms:.0} ms"),
                Err(err) => format!("limiter release failed: {err}"),
            }
        }
        WorkerCommand::SetPadHotkey(id, hotkey) => match engine.set_pad_hotkey(id, hotkey) {
            Ok(()) => format!("pad {id} hotkey updated"),
            Err(err) => format!("pad {id} hotkey failed: {err}"),
        },
        WorkerCommand::SetLimiter(enabled) => {
            match engine.update_preset(|preset| preset.limiter.enabled = enabled) {
                Ok(_) => format!("limiter enabled={enabled}"),
                Err(err) => format!("limiter failed: {err}"),
            }
        }
        WorkerCommand::SetExtraEnabled(id, enabled) => {
            match engine.update_preset(|preset| {
                if let Some(effect) = preset.extras.iter_mut().find(|effect| effect.id == id) {
                    effect.enabled = enabled;
                }
            }) {
                Ok(_) => format!("extra {id} enabled={enabled}"),
                Err(err) => format!("extra {id} toggle failed: {err}"),
            }
        }
        WorkerCommand::RemoveExtra(id) => {
            match engine.update_preset(|preset| preset.extras.retain(|effect| effect.id != id)) {
                Ok(_) => format!("removed extra {id}"),
                Err(err) => format!("remove extra {id} failed: {err}"),
            }
        }
        WorkerCommand::AddExtra(kind) => {
            match engine.update_preset(|preset| {
                let id = preset
                    .extras
                    .iter()
                    .map(|effect| effect.id)
                    .max()
                    .unwrap_or(0)
                    + 1;
                preset.extras.push(sonora_core::ExtraEffect::new(id, kind));
            }) {
                Ok(preset) => format!(
                    "added {} ({} modules)",
                    extra_kind_name(kind),
                    preset.extras.len()
                ),
                Err(err) => format!("add {} failed: {err}", extra_kind_name(kind)),
            }
        }
        WorkerCommand::SetMicSource(name) => match engine.set_mic_source(name) {
            Ok(selected) => format!(
                "microphone {}",
                selected.unwrap_or_else(|| "default".into())
            ),
            Err(err) => format!("select microphone failed: {err}"),
        },
        WorkerCommand::SetMonitorMode(mode) => {
            let mut config = engine.monitor();
            config.mode = match mode.as_str() {
                "loopback" => sonora_core::MonitorMode::Loopback,
                "tone" => sonora_core::MonitorMode::Tone,
                _ => sonora_core::MonitorMode::Off,
            };
            match engine.set_monitor(config) {
                Ok(applied) => format!("monitor {:?}", applied.mode).to_lowercase(),
                Err(err) => format!("monitor failed: {err}"),
            }
        }
        WorkerCommand::SetMonitorDevice(name) => {
            let mut config = engine.monitor();
            config.device = name;
            match engine.set_monitor(config) {
                Ok(_) => "monitor device updated".to_string(),
                Err(err) => format!("monitor device failed: {err}"),
            }
        }
        WorkerCommand::SetStreamVolume(id, volume) => {
            match engine.set_stream_volume(id, volume as f32) {
                Ok(()) => format!("stream {id} volume {:.0}%", volume * 100.0),
                Err(err) => format!("stream {id} volume failed: {err}"),
            }
        }
        WorkerCommand::SetStreamMute(id, muted) => match engine.set_stream_mute(id, muted) {
            Ok(()) => format!("stream {id} mute={muted}"),
            Err(err) => format!("stream {id} mute failed: {err}"),
        },
        WorkerCommand::PlayTestClip => {
            if let Some(id) = *test_pad {
                let result = match engine.play(id) {
                    Ok(()) => format!("replaying test clip (pad {id})"),
                    Err(err) => format!("test clip failed: {err}"),
                };
                eprintln!("[bridge] {result}");
                return result;
            }

            let result = match write_test_clip().and_then(|path| {
                let pad = engine.import(&path).map_err(|err| err.to_string())?;
                engine.play(pad.id).map_err(|err| err.to_string())?;
                Ok(pad.id)
            }) {
                Ok(id) => {
                    *test_pad = Some(id);
                    format!("playing test clip (pad {id})")
                }
                Err(err) => format!("test clip failed: {err}"),
            };
            eprintln!("[bridge] {result}");
            result
        }
    }
}

fn parse_band_kind(value: &str) -> BandKind {
    match value {
        "low_shelf" => BandKind::LowShelf,
        "high_shelf" => BandKind::HighShelf,
        "high_pass" => BandKind::HighPass,
        "low_pass" => BandKind::LowPass,
        _ => BandKind::Peaking,
    }
}

fn parse_extra_kind(value: &str) -> Option<ExtraKind> {
    Some(match value {
        "gain" => ExtraKind::Gain,
        "convolver" => ExtraKind::Convolver,
        "compressor" => ExtraKind::Compressor,
        "limiter" => ExtraKind::Limiter,
        "reverb" => ExtraKind::Reverb,
        "noise_gate" => ExtraKind::NoiseGate,
        "dc_block" => ExtraKind::DcBlock,
        _ => return None,
    })
}

fn extra_kind_name(kind: ExtraKind) -> &'static str {
    match kind {
        ExtraKind::Gain => "gain",
        ExtraKind::Convolver => "convolver",
        ExtraKind::Compressor => "compressor",
        ExtraKind::Limiter => "limiter",
        ExtraKind::Reverb => "reverb",
        ExtraKind::NoiseGate => "noise_gate",
        ExtraKind::DcBlock => "dc_block",
    }
}

/// Writes a short 440 Hz stereo tone once, in the temp directory. Real audio is
/// then decoded and mixed by `sonora-engine`; nothing is faked in the UI.
fn write_test_clip() -> Result<PathBuf, String> {
    const RATE: u32 = 48_000;
    const SECONDS: f32 = 1.2;

    let path = std::env::temp_dir().join("sonora-qt-spike-tone.wav");
    if path.is_file() {
        return Ok(path);
    }

    let frames = (RATE as f32 * SECONDS) as u32;
    let mut samples = Vec::with_capacity(frames as usize * 4);
    for index in 0..frames {
        let time = index as f32 / RATE as f32;
        let fade = (time / 0.02)
            .min(1.0)
            .min(((SECONDS - time) / 0.02).max(0.0));
        let value = (time * 440.0 * std::f32::consts::TAU).sin() * 0.35 * fade;
        let sample = (value * i16::MAX as f32) as i16;
        samples.extend_from_slice(&sample.to_le_bytes());
        samples.extend_from_slice(&sample.to_le_bytes());
    }

    let data_len = samples.len() as u32;
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&samples);

    std::fs::write(&path, wav).map_err(|err| format!("write test clip: {err}"))?;
    Ok(path)
}
