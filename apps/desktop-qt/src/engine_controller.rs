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
    }

    impl cxx_qt::Threading for EngineController {}
    impl cxx_qt::Initialize for EngineController {}
}

/// Requests from the Qt thread to the engine worker.
enum WorkerCommand {
    PlayTestClip,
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
        let action = last_action.clone();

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
