//! The real-time side of Sonora.
//!
//! Two threads, two PipeWire contexts:
//!
//! * **streams** — owns the soundboard playback stream and the level-meter
//!   capture stream. Mixing happens in the `process` callback, which only pops
//!   from a lock-free queue and touches pre-allocated voices.
//! * **chain** — owns the context that hosts `libpipewire-module-filter-chain`.
//!   Modules can only be (un)loaded from the thread that owns their context, so
//!   a 80 ms timer drains a command queue there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_queue::ArrayQueue;
use pipewire as pw;
use pw::properties::PropertiesBox;
use pw::spa;

use sonora_core::{
    AudioDevice, AudioStream, Meters, MonitorConfig, MonitorMode, Preset, SINK_NODE, SOURCE_NODE,
    ToneShape,
};

use crate::filterchain;

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;
const QUEUE_CAP: usize = 512;
/// One second of stereo frames; the consumer keeps it shallow, this is only the
/// hard ceiling so a stalled callback cannot grow memory.
const MIC_QUEUE_CAP: usize = SAMPLE_RATE as usize * CHANNELS;
/// Monitoring loop: capture tap -> monitor playback.
const MONITOR_QUEUE_CAP: usize = SAMPLE_RATE as usize * CHANNELS;
/// Devices whose name starts with this prefix are ours and never offered.
pub const SELF_PREFIX: &str = "sonora.";

/// Messages from the UI thread to the playback stream.
pub enum AudioCmd {
    Play {
        id: u64,
        data: Arc<[f32]>,
        rate: u32,
        channels: usize,
        gain: f32,
    },
    Stop {
        id: u64,
    },
    StopAll,
    Master(f32),
}

/// Messages from the UI thread to the filter-chain host.
pub enum ChainCmd {
    Load(Preset),
    Unload,
}

/// Per-stream volume/mute changes. Node proxies may only be touched from the
/// thread that owns their loop, so the UI queues these and a timer applies them.
pub enum StreamCmd {
    Volume { id: u32, volume: f32 },
    Mute { id: u32, muted: bool },
}

/// A stream node bound to a proxy so its volume can be read and written.
struct BoundStream {
    node: pw::node::Node,
    _listener: pw::node::NodeListener,
}

/// Global ids of Sonora's own virtual sink and source, learned from the
/// registry. Client streams are only shown when a link connects them to one of
/// these, which is what "routed through Sonora" actually means.
#[derive(Default)]
pub struct GraphNodes {
    pub sink: Option<u32>,
    pub source: Option<u32>,
}

/// Peak levels shared between the audio callbacks and the UI.
#[derive(Default)]
pub struct SharedMeters {
    left: AtomicU32,
    right: AtomicU32,
}

impl SharedMeters {
    pub fn snapshot(&self) -> Meters {
        let peak_l = f32::from_bits(self.left.load(Ordering::Relaxed));
        let peak_r = f32::from_bits(self.right.load(Ordering::Relaxed));
        Meters {
            peak_l,
            peak_r,
            mic_l: 0.0,
            mic_r: 0.0,
        }
    }

    fn push(&self, left: f32, right: f32) {
        // Light ballistic release so the UI meter falls back smoothly instead
        // of flickering at buffer rate.
        let previous_l = f32::from_bits(self.left.load(Ordering::Relaxed)) * 0.86;
        let previous_r = f32::from_bits(self.right.load(Ordering::Relaxed)) * 0.86;
        self.left
            .store(left.max(previous_l).to_bits(), Ordering::Relaxed);
        self.right
            .store(right.max(previous_r).to_bits(), Ordering::Relaxed);
    }
}

/// Status flags shared with the UI.
#[derive(Default)]
pub struct SharedStatus {
    running: AtomicBool,
    chain_loaded: AtomicBool,
    rate: AtomicU32,
    mic: Mutex<Option<String>>,
    error: Mutex<Option<String>>,
}

impl SharedStatus {
    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn chain_loaded(&self) -> bool {
        self.chain_loaded.load(Ordering::Relaxed)
    }

    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }

    fn set_error(&self, message: impl Into<String>) {
        let message = message.into();
        log::error!("audio: {message}");
        if let Ok(mut slot) = self.error.lock() {
            *slot = Some(message);
        }
    }

    fn set_mic(&self, target: Option<String>) {
        if let Ok(mut slot) = self.mic.lock() {
            *slot = target;
        }
    }

    pub fn mic(&self) -> Option<String> {
        self.mic.lock().ok().and_then(|m| m.clone())
    }

    fn clear_error(&self) {
        if let Ok(mut slot) = self.error.lock() {
            *slot = None;
        }
    }
}

struct Voice {
    id: u64,
    data: Arc<[f32]>,
    channels: usize,
    frames: f64,
    position: f64,
    step: f64,
    gain: f32,
    active: bool,
}

struct Mixer {
    cmds: Arc<ArrayQueue<AudioCmd>>,
    meters: Arc<SharedMeters>,
    voices: Vec<Voice>,
    master: f32,
    /// Mono/stereo frames captured from the microphone, pushed by the capture
    /// callback and drained here so mic and pads share one playback stream.
    mic: Option<Arc<ArrayQueue<f32>>>,
}

impl Mixer {
    fn new(
        cmds: Arc<ArrayQueue<AudioCmd>>,
        meters: Arc<SharedMeters>,
        mic: Arc<ArrayQueue<f32>>,
    ) -> Self {
        Self {
            cmds,
            meters,
            voices: Vec::new(),
            master: 1.0,
            mic: Some(mic),
        }
    }

    fn drain_commands(&mut self) {
        while let Some(cmd) = self.cmds.pop() {
            match cmd {
                AudioCmd::Play {
                    id,
                    data,
                    rate,
                    channels,
                    gain,
                } => {
                    self.voices.retain(|v| v.id != id);
                    self.voices.push(Voice {
                        id,
                        frames: (data.len() / channels) as f64,
                        data,
                        channels,
                        position: 0.0,
                        step: rate as f64 / SAMPLE_RATE as f64,
                        gain,
                        active: true,
                    });
                }
                AudioCmd::Stop { id } => self.voices.retain(|v| v.id != id),
                AudioCmd::StopAll => self.voices.clear(),
                AudioCmd::Master(gain) => self.master = gain.clamp(0.0, 4.0),
            }
        }
    }

    fn render(&mut self, out: &mut [f32]) {
        self.drain_commands();
        out.fill(0.0);

        let frames = out.len() / CHANNELS;
        let mut any_active = false;

        for voice in self.voices.iter_mut() {
            if !voice.active {
                continue;
            }
            let mut position = voice.position;
            for frame in 0..frames {
                if position >= voice.frames {
                    voice.active = false;
                    break;
                }
                any_active = true;

                let index = position as usize;
                let frac = (position - index as f64) as f32;
                let base = index * voice.channels;
                let left = voice.data[base];
                let right = if voice.channels > 1 {
                    voice.data[base + 1]
                } else {
                    left
                };

                let next_base = (index + 1) * voice.channels;
                let (next_left, next_right) = if index + 1 < voice.frames as usize {
                    let nl = voice.data[next_base];
                    let nr = if voice.channels > 1 {
                        voice.data[next_base + 1]
                    } else {
                        nl
                    };
                    (nl, nr)
                } else {
                    (left, right)
                };

                let gain = voice.gain;
                out[frame * CHANNELS] += (left + (next_left - left) * frac) * gain;
                out[frame * CHANNELS + 1] += (right + (next_right - right) * frac) * gain;

                position += voice.step;
            }
            voice.position = position;
        }

        self.voices.retain(|v| v.active);

        let need = frames * CHANNELS;
        for sample in out.iter_mut().take(need) {
            *sample *= self.master;
        }

        let mut mic_active = false;
        if let Some(mic) = &self.mic {
            // Keep the queue shallow so the mic does not drift into a delay
            // line; drop the oldest frames when the producer runs ahead.
            let budget = need * 3;
            let excess = mic.len().saturating_sub(budget);
            for _ in 0..excess {
                mic.pop();
            }
            for sample in out.iter_mut().take(need) {
                match mic.pop() {
                    Some(value) => {
                        *sample += value;
                        mic_active = true;
                    }
                    None => break,
                }
            }
        }

        if !any_active && !mic_active {
            // Nothing playing: still decay the meters so they fall to zero.
            self.meters.push(0.0, 0.0);
            return;
        }

        let mut peak_left = 0.0f32;
        let mut peak_right = 0.0f32;
        for frame in out.chunks_exact_mut(CHANNELS) {
            // Soft clip instead of hard clipping when voices stack up.
            let left = frame[0].tanh();
            let right = frame[1].tanh();
            frame[0] = left;
            frame[1] = right;
            peak_left = peak_left.max(left.abs());
            peak_right = peak_right.max(right.abs());
        }
        self.meters.push(peak_left, peak_right);
    }
}

/// Settings that need the stream thread to be rebuilt when they change.
#[derive(Clone, Default, Debug)]
pub struct StreamConfig {
    pub mic_source: Option<String>,
    pub monitor_device: Option<String>,
}

/// Tuning the audio callbacks can observe without restarting any stream.
pub struct LiveMonitor {
    mode: AtomicU8,
    shape: AtomicU8,
    gain: AtomicU32,
    freq: AtomicU32,
}

impl LiveMonitor {
    fn new(cfg: &MonitorConfig) -> Self {
        let live = Self {
            mode: AtomicU8::new(0),
            shape: AtomicU8::new(0),
            gain: AtomicU32::new(0.5f32.to_bits()),
            freq: AtomicU32::new(440.0f32.to_bits()),
        };
        live.apply(cfg);
        live
    }

    pub fn apply(&self, cfg: &MonitorConfig) {
        self.mode.store(mode_code(cfg.mode), Ordering::Relaxed);
        self.shape.store(shape_code(cfg.shape), Ordering::Relaxed);
        self.gain
            .store(cfg.gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
        self.freq.store(
            cfg.frequency.clamp(20.0, 20_000.0).to_bits(),
            Ordering::Relaxed,
        );
    }

    fn mode(&self) -> MonitorMode {
        mode_from_code(self.mode.load(Ordering::Relaxed))
    }

    fn shape(&self) -> ToneShape {
        shape_from_code(self.shape.load(Ordering::Relaxed))
    }

    fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Relaxed))
    }

    fn freq(&self) -> f32 {
        f32::from_bits(self.freq.load(Ordering::Relaxed))
    }
}

fn mode_code(mode: MonitorMode) -> u8 {
    match mode {
        MonitorMode::Off => 0,
        MonitorMode::Loopback => 1,
        MonitorMode::Tone => 2,
    }
}

fn mode_from_code(code: u8) -> MonitorMode {
    match code {
        1 => MonitorMode::Loopback,
        2 => MonitorMode::Tone,
        _ => MonitorMode::Off,
    }
}

fn shape_code(shape: ToneShape) -> u8 {
    match shape {
        ToneShape::Sine => 0,
        ToneShape::White => 1,
        ToneShape::Pink => 2,
    }
}

fn shape_from_code(code: u8) -> ToneShape {
    match code {
        1 => ToneShape::White,
        2 => ToneShape::Pink,
        _ => ToneShape::Sine,
    }
}

/// Everything the audio threads share with the engine.
pub struct AudioHandle {
    pub audio_cmds: Arc<ArrayQueue<AudioCmd>>,
    pub chain_cmds: Arc<ArrayQueue<ChainCmd>>,
    pub meters: Arc<SharedMeters>,
    pub mic_meters: Arc<SharedMeters>,
    pub status: Arc<SharedStatus>,
    pub devices: Arc<Mutex<Vec<AudioDevice>>>,
    pub streams: Arc<Mutex<Vec<AudioStream>>>,
    pub stream_cmds: Arc<ArrayQueue<StreamCmd>>,
    pub graph: Arc<Mutex<GraphNodes>>,
    /// `(output node, input node)` pairs for every live link.
    pub links: Arc<Mutex<Vec<(u32, u32)>>>,
    pub live: Arc<LiveMonitor>,
    pub stream_cfg: Arc<Mutex<StreamConfig>>,
    restart: Arc<AtomicBool>,
    mic_queue: Arc<ArrayQueue<f32>>,
    monitor_queue: Arc<ArrayQueue<f32>>,
}

impl AudioHandle {
    /// Ask the stream thread to drop its streams and build them again from
    /// [`StreamConfig`]. Used when the input or monitor device changes.
    pub fn request_restart(&self) {
        self.restart.store(true, Ordering::Relaxed);
    }

    pub fn mic_level(&self) -> Meters {
        self.mic_meters.snapshot()
    }
}

impl Clone for AudioHandle {
    fn clone(&self) -> Self {
        Self {
            audio_cmds: self.audio_cmds.clone(),
            chain_cmds: self.chain_cmds.clone(),
            meters: self.meters.clone(),
            mic_meters: self.mic_meters.clone(),
            status: self.status.clone(),
            devices: self.devices.clone(),
            streams: self.streams.clone(),
            stream_cmds: self.stream_cmds.clone(),
            graph: self.graph.clone(),
            links: self.links.clone(),
            live: self.live.clone(),
            stream_cfg: self.stream_cfg.clone(),
            restart: self.restart.clone(),
            mic_queue: self.mic_queue.clone(),
            monitor_queue: self.monitor_queue.clone(),
        }
    }
}

/// Output stage that either feeds the processed signal to a speaker
/// (input monitoring) or generates a test tone for device checks.
struct MonitorOut {
    queue: Arc<ArrayQueue<f32>>,
    live: Arc<LiveMonitor>,
    phase: f32,
    noise: u32,
    lowpass: f32,
}

impl MonitorOut {
    fn new(queue: Arc<ArrayQueue<f32>>, live: Arc<LiveMonitor>) -> Self {
        Self {
            queue,
            live,
            phase: 0.0,
            noise: 0x1234_5678,
            lowpass: 0.0,
        }
    }

    fn next_noise(&mut self) -> f32 {
        self.noise = self
            .noise
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        ((self.noise >> 8) as f32 / 8_388_608.0) - 1.0
    }

    fn render(&mut self, out: &mut [f32]) {
        let gain = self.live.gain();
        match self.live.mode() {
            MonitorMode::Off => out.fill(0.0),
            MonitorMode::Loopback => {
                // Keep the queue shallow so monitoring does not turn into a delay.
                let excess = self.queue.len().saturating_sub(out.len() * 3);
                for _ in 0..excess {
                    self.queue.pop();
                }
                for sample in out.iter_mut() {
                    *sample = self.queue.pop().unwrap_or(0.0) * gain;
                }
            }
            MonitorMode::Tone => {
                let shape = self.live.shape();
                let step = std::f32::consts::TAU * self.live.freq() / SAMPLE_RATE as f32;
                for frame in out.chunks_exact_mut(CHANNELS) {
                    let value = match shape {
                        ToneShape::Sine => {
                            self.phase += step;
                            if self.phase > std::f32::consts::TAU {
                                self.phase -= std::f32::consts::TAU;
                            }
                            self.phase.sin() * 0.4
                        }
                        ToneShape::White => self.next_noise() * 0.22,
                        ToneShape::Pink => {
                            let white = self.next_noise();
                            self.lowpass += (white - self.lowpass) * 0.09;
                            self.lowpass * 1.6
                        }
                    } * gain;
                    frame[0] = value;
                    frame[1] = value;
                }
            }
        }
    }
}

/// Start the audio threads. `mic_source` is a PipeWire node name
/// (`node.name`), or `None` to capture whatever the system default is.
pub fn spawn(config: StreamConfig, monitor: MonitorConfig) -> Result<AudioHandle, String> {
    let handle = AudioHandle {
        audio_cmds: Arc::new(ArrayQueue::new(QUEUE_CAP)),
        chain_cmds: Arc::new(ArrayQueue::new(64)),
        meters: Arc::new(SharedMeters::default()),
        mic_meters: Arc::new(SharedMeters::default()),
        status: Arc::new(SharedStatus::default()),
        devices: Arc::new(Mutex::new(Vec::new())),
        streams: Arc::new(Mutex::new(Vec::new())),
        stream_cmds: Arc::new(ArrayQueue::new(64)),
        graph: Arc::new(Mutex::new(GraphNodes::default())),
        links: Arc::new(Mutex::new(Vec::new())),
        live: Arc::new(LiveMonitor::new(&monitor)),
        stream_cfg: Arc::new(Mutex::new(config)),
        restart: Arc::new(AtomicBool::new(false)),
        mic_queue: Arc::new(ArrayQueue::new(MIC_QUEUE_CAP)),
        monitor_queue: Arc::new(ArrayQueue::new(MONITOR_QUEUE_CAP)),
    };

    let streams = handle.clone();
    std::thread::Builder::new()
        .name("sonora-streams".into())
        .spawn(move || {
            loop {
                let config = streams
                    .stream_cfg
                    .lock()
                    .map(|c| c.clone())
                    .unwrap_or_default();
                if let Err(err) = run_streams(&streams, config) {
                    streams.status.set_error(err);
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;

    let chain_cmds = handle.chain_cmds.clone();
    let status = handle.status.clone();
    std::thread::Builder::new()
        .name("sonora-chain".into())
        .spawn(move || run_chain(chain_cmds, status))
        .map_err(|e| e.to_string())?;

    Ok(handle)
}

fn audio_format() -> spa::param::audio::AudioInfoRaw {
    let mut info = spa::param::audio::AudioInfoRaw::new();
    info.set_format(spa::param::audio::AudioFormat::F32LE);
    info.set_rate(SAMPLE_RATE);
    info.set_channels(CHANNELS as u32);
    let mut position = [0; spa::param::audio::MAX_CHANNELS];
    position[0] = spa::sys::SPA_AUDIO_CHANNEL_FL;
    position[1] = spa::sys::SPA_AUDIO_CHANNEL_FR;
    info.set_position(position);
    info
}

fn format_pod(info: &spa::param::audio::AudioInfoRaw) -> Vec<u8> {
    let value = spa::pod::Value::Object(spa::pod::Object {
        type_: spa::sys::SPA_TYPE_OBJECT_Format,
        id: spa::sys::SPA_PARAM_EnumFormat,
        properties: (*info).into(),
    });
    spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &value)
        .expect("audio format serialization cannot fail")
        .0
        .into_inner()
}

fn base_properties(category: &str, role: &str, node: &str) -> PropertiesBox {
    let mut props = PropertiesBox::new();
    props.insert(*pw::keys::MEDIA_TYPE, "Audio");
    props.insert(*pw::keys::MEDIA_CATEGORY, category);
    props.insert(*pw::keys::MEDIA_ROLE, role);
    props.insert(*pw::keys::AUDIO_CHANNELS, "2");
    props.insert(*pw::keys::NODE_NAME, node);
    props
}

fn connect_params() -> Result<Vec<u8>, String> {
    let info = audio_format();
    let values = format_pod(&info);
    if spa::pod::Pod::from_bytes(&values).is_none() {
        return Err("invalid audio format pod".into());
    }
    Ok(values)
}

/// Push volume and mute to a stream node as a single Props object. PipeWire
/// keeps the properties that are not present, so other flags survive.
fn write_stream_props(node: &pw::node::Node, volume: f32, muted: bool) {
    let value = spa::pod::Value::Object(spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamProps.as_raw(),
        id: spa::param::ParamType::Props.as_raw(),
        properties: vec![
            spa::pod::Property {
                key: spa::sys::SPA_PROP_volume,
                flags: spa::pod::PropertyFlags::empty(),
                value: spa::pod::Value::Float(volume.clamp(0.0, 1.5)),
            },
            spa::pod::Property {
                key: spa::sys::SPA_PROP_mute,
                flags: spa::pod::PropertyFlags::empty(),
                value: spa::pod::Value::Bool(muted),
            },
        ],
    });
    let Ok((cursor, _)) =
        spa::pod::serialize::PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &value)
    else {
        return;
    };
    let bytes = cursor.into_inner();
    if let Some(pod) = spa::pod::Pod::from_bytes(&bytes) {
        node.set_param(spa::param::ParamType::Props, 0, pod);
    }
}

fn run_streams(shared: &AudioHandle, config: StreamConfig) -> Result<(), String> {
    pw::init();

    let main_loop = pw::main_loop::MainLoopBox::new(None).map_err(|e| e.to_string())?;
    let context =
        pw::context::ContextBox::new(main_loop.loop_(), None).map_err(|e| e.to_string())?;
    let core = context.connect(None).map_err(|e| e.to_string())?;

    // --- Devices and client streams, kept up to date by the registry --------
    let devices = shared.devices.clone();
    let stream_list = shared.streams.clone();
    let ids: Arc<Mutex<HashMap<u32, String>>> = Arc::new(Mutex::new(HashMap::new()));
    let by_name: Arc<Mutex<HashMap<String, u32>>> = Arc::new(Mutex::new(HashMap::new()));
    let bound: Rc<RefCell<HashMap<u32, BoundStream>>> = Rc::new(RefCell::new(HashMap::new()));
    // Bound nodes can only be touched from this thread, so the registry is kept
    // in an `Rc` and shared by the listener closures.
    //
    // SAFETY: `RegistryBox` only carries the parent `Core` borrow in a
    // `PhantomData`; the registry itself owns its proxy. It is created here and
    // dropped after `main_loop.run()`, so it really does outlive every closure
    // below (which only run while the loop is on the stack).
    let registry = Rc::new(unsafe {
        std::mem::transmute::<pw::registry::RegistryBox<'_>, pw::registry::RegistryBox<'static>>(
            core.get_registry().map_err(|e| e.to_string())?,
        )
    });
    let registry_add = registry.clone();
    let devices_add = devices.clone();
    let ids_add = ids.clone();
    let ids_remove = ids.clone();
    let devices_remove = devices.clone();
    let by_name_add = by_name.clone();
    let by_name_remove = by_name.clone();
    let stream_list_add = stream_list.clone();
    let stream_list_param = stream_list.clone();
    let stream_list_remove = stream_list.clone();
    let graph_add = shared.graph.clone();
    let links_add = shared.links.clone();
    let links_remove = shared.links.clone();
    let link_ids: Arc<Mutex<HashMap<u32, (u32, u32)>>> = Arc::new(Mutex::new(HashMap::new()));
    let link_ids_add = link_ids.clone();
    let link_ids_remove = link_ids;
    let bound_add = bound.clone();
    let bound_remove = bound.clone();
    let _registry_listener = registry
        .add_listener_local()
        .global(move |global| {
            let Some(props) = global.props else { return };

            // Links tell us which client stream is actually routed through
            // Sonora; everything else is another app's business.
            if global.type_ == pw::types::ObjectType::Link {
                let output = props
                    .get("link.output.node")
                    .and_then(|v| v.parse::<u32>().ok());
                let input = props
                    .get("link.input.node")
                    .and_then(|v| v.parse::<u32>().ok());
                if let (Some(output), Some(input)) = (output, input) {
                    if let Ok(mut ids) = link_ids_add.lock() {
                        ids.insert(global.id, (output, input));
                    }
                    if let Ok(mut links) = links_add.lock() {
                        if !links.contains(&(output, input)) {
                            links.push((output, input));
                        }
                    }
                }
                return;
            }

            if global.type_ != pw::types::ObjectType::Node {
                return;
            }
            let class = props.get("media.class").unwrap_or_default();

            // Applications playing into a sink or recording from a source.
            let playback = match class {
                "Stream/Output/Audio" => Some(true),
                "Stream/Input/Audio" => Some(false),
                _ => None,
            };
            if let Some(playback) = playback {
                let name = props.get("node.name").unwrap_or_default().to_string();
                // Sonora's own streams are not clients the user should tweak.
                if name.is_empty() || name.starts_with(SELF_PREFIX) {
                    return;
                }
                let app = props
                    .get("application.name")
                    .or_else(|| props.get("application.process.binary"))
                    .unwrap_or("Application")
                    .to_string();
                let title = props
                    .get("media.name")
                    .or_else(|| props.get("node.description"))
                    .unwrap_or(&name)
                    .to_string();
                let id = global.id;
                if let Ok(mut list) = stream_list_add.lock() {
                    list.retain(|s| s.id != id);
                    list.push(AudioStream {
                        id,
                        name,
                        app,
                        title,
                        playback,
                        volume: 1.0,
                        muted: false,
                    });
                    list.sort_by(|a, b| {
                        b.playback
                            .cmp(&a.playback)
                            .then_with(|| a.app.to_lowercase().cmp(&b.app.to_lowercase()))
                    });
                }

                // Bind the node so its Props parameter (volume, mute) can be
                // read and written. Permissions come from the session manager.
                let Ok(node) = registry_add.bind::<pw::node::Node, _>(global) else {
                    return;
                };
                let params = stream_list_param.clone();
                let listener = node
                    .add_listener_local()
                    .param(move |_seq, param_type, _index, _next, param| {
                        if param_type != spa::param::ParamType::Props {
                            return;
                        }
                        let Some(param) = param else { return };
                        let parsed = spa::pod::deserialize::PodDeserializer::deserialize_any_from(
                            param.as_bytes(),
                        );
                        let Ok((_, spa::pod::Value::Object(object))) = parsed else {
                            return;
                        };
                        let mut volume = None;
                        let mut muted = None;
                        for property in object.properties {
                            match property.key {
                                spa::sys::SPA_PROP_volume => match property.value {
                                    spa::pod::Value::Float(v) => volume = Some(v),
                                    spa::pod::Value::Double(v) => volume = Some(v as f32),
                                    _ => {}
                                },
                                spa::sys::SPA_PROP_mute => {
                                    if let spa::pod::Value::Bool(v) = property.value {
                                        muted = Some(v);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if volume.is_none() && muted.is_none() {
                            return;
                        }
                        if let Ok(mut list) = params.lock() {
                            if let Some(entry) = list.iter_mut().find(|s| s.id == id) {
                                if let Some(v) = volume {
                                    entry.volume = v.clamp(0.0, 4.0);
                                }
                                if let Some(m) = muted {
                                    entry.muted = m;
                                }
                            }
                        }
                    })
                    .register();
                node.subscribe_params(&[spa::param::ParamType::Props]);
                node.enum_params(0, Some(spa::param::ParamType::Props), 0, u32::MAX);
                bound_add.borrow_mut().insert(
                    id,
                    BoundStream {
                        node,
                        _listener: listener,
                    },
                );
                return;
            }

            // Physical and virtual devices offered as inputs and outputs.
            let sink = class == "Audio/Sink";
            if !sink && class != "Audio/Source" {
                return;
            }
            let name = props.get("node.name").unwrap_or_default().to_string();
            if name == SINK_NODE || name == SOURCE_NODE {
                if let Ok(mut graph) = graph_add.lock() {
                    if name == SINK_NODE {
                        graph.sink = Some(global.id);
                    } else {
                        graph.source = Some(global.id);
                    }
                }
            }
            // Sonora's own devices must never be offered as an input or output.
            if name.is_empty() || name.starts_with(SELF_PREFIX) {
                return;
            }
            let description = props
                .get("node.description")
                .or_else(|| props.get("node.nick"))
                .unwrap_or(&name)
                .to_string();
            let device = AudioDevice {
                name: name.clone(),
                description,
                sink,
                monitor: name.ends_with(".monitor"),
                default: false,
            };
            if let Ok(mut ids) = ids_add.lock() {
                ids.insert(global.id, name.clone());
            }
            if let Ok(mut names) = by_name_add.lock() {
                names.insert(name, global.id);
            }
            if let Ok(mut list) = devices_add.lock() {
                list.retain(|d| d.name != device.name);
                list.push(device);
                list.sort_by(|a, b| {
                    (a.sink, a.monitor, a.description.to_lowercase()).cmp(&(
                        b.sink,
                        b.monitor,
                        b.description.to_lowercase(),
                    ))
                });
            }
        })
        .global_remove(move |id| {
            if let Some((output, input)) =
                link_ids_remove.lock().ok().and_then(|mut m| m.remove(&id))
            {
                if let Ok(mut links) = links_remove.lock() {
                    links.retain(|pair| *pair != (output, input));
                }
            }
            bound_remove.borrow_mut().remove(&id);
            if let Ok(mut list) = stream_list_remove.lock() {
                list.retain(|s| s.id != id);
            }
            let Some(name) = ids_remove.lock().ok().and_then(|mut m| m.remove(&id)) else {
                return;
            };
            if let Ok(mut list) = devices_remove.lock() {
                list.retain(|d| d.name != name);
            }
            if let Ok(mut names) = by_name_remove.lock() {
                names.remove(&name);
            }
        })
        .register();

    // --- Stream volume/mute commands ---------------------------------------
    // The UI queues changes; this timer applies them on the loop that owns the
    // node proxies and mirrors them into the shared list.
    let stream_cmds = shared.stream_cmds.clone();
    let command_bound = bound.clone();
    let command_list = stream_list.clone();
    let stream_timer = main_loop.loop_().add_timer(move |_| {
        while let Some(cmd) = stream_cmds.pop() {
            let (id, volume, muted) = match cmd {
                StreamCmd::Volume { id, volume } => (id, Some(volume), None),
                StreamCmd::Mute { id, muted } => (id, None, Some(muted)),
            };
            let (current_volume, current_muted) = command_list
                .lock()
                .ok()
                .and_then(|list| {
                    list.iter()
                        .find(|s| s.id == id)
                        .map(|s| (s.volume, s.muted))
                })
                .unwrap_or((1.0, false));
            {
                let streams = command_bound.borrow();
                if let Some(stream) = streams.get(&id) {
                    write_stream_props(
                        &stream.node,
                        volume.unwrap_or(current_volume),
                        muted.unwrap_or(current_muted),
                    );
                }
            }
            if let Ok(mut list) = command_list.lock() {
                if let Some(entry) = list.iter_mut().find(|s| s.id == id) {
                    if let Some(v) = volume {
                        entry.volume = v;
                    }
                    if let Some(m) = muted {
                        entry.muted = m;
                    }
                }
            }
        }
    });
    stream_timer.update_timer(
        Some(Duration::from_millis(80)),
        Some(Duration::from_millis(80)),
    );

    // The registry delivers globals on the loop, which has not run yet. Pump it
    // briefly so a pinned microphone / output device can be resolved to its
    // global id: WirePlumber ignores `target.object` for these streams on some
    // versions, but honours an explicit connect target.
    for _ in 0..8 {
        let resolved = {
            let names = by_name.lock().ok();
            let hit = |target: Option<&String>| {
                target.is_none_or(|name| {
                    names
                        .as_ref()
                        .is_some_and(|map| map.contains_key(name.as_str()))
                })
            };
            hit(config.mic_source.as_ref()) && hit(config.monitor_device.as_ref())
        };
        if resolved {
            break;
        }
        main_loop
            .loop_()
            .iterate(pw::loop_::Timeout::Finite(Duration::from_millis(25)));
    }

    let resolve = |target: Option<&String>| -> Option<u32> {
        let name = target?;
        by_name
            .lock()
            .ok()
            .and_then(|map| map.get(name.as_str()).copied())
    };
    let mic_target = resolve(config.mic_source.as_ref());
    let monitor_target = resolve(config.monitor_device.as_ref());

    // --- Soundboard playback into the virtual sink -------------------------
    let mut playback_props = base_properties("Playback", "Music", "sonora.soundboard");
    playback_props.insert(*pw::keys::TARGET_OBJECT, SINK_NODE);

    let stream = pw::stream::StreamBox::new(&core, "sonora-soundboard", playback_props)
        .map_err(|e| e.to_string())?;

    let mixer = Mixer::new(
        shared.audio_cmds.clone(),
        shared.meters.clone(),
        shared.mic_queue.clone(),
    );
    let _listener = stream
        .add_local_listener_with_user_data(mixer)
        .process(|stream, mixer: &mut Mixer| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let datas = buffer.datas_mut();
            let Some(data) = datas.first_mut() else {
                return;
            };

            // `data()` maps the whole buffer, which can be far larger than the
            // quantum the graph asked for. Only the requested bytes are played;
            // filling the rest used to make PipeWire throw the surplus away and
            // the clip stuttered.
            let stride = CHANNELS * std::mem::size_of::<f32>();
            let requested = data.chunk().size() as usize;
            let bytes = {
                let Some(slice) = data.data() else {
                    return;
                };
                let bytes = if requested == 0 {
                    slice.len()
                } else {
                    requested.min(slice.len())
                } / stride
                    * stride;
                if bytes == 0 {
                    return;
                }
                let out: &mut [f32] = bytemuck::cast_slice_mut(&mut slice[..bytes]);
                mixer.render(out);
                bytes
            };

            let chunk = data.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = stride as _;
            *chunk.size_mut() = bytes as _;
        })
        .register()
        .map_err(|e| e.to_string())?;

    let values = connect_params()?;
    let mut params =
        [spa::pod::Pod::from_bytes(&values)
            .ok_or_else(|| "invalid audio format pod".to_string())?];
    stream
        .connect(
            spa::utils::Direction::Output,
            None,
            pw::stream::StreamFlags::AUTOCONNECT
                | pw::stream::StreamFlags::MAP_BUFFERS
                | pw::stream::StreamFlags::RT_PROCESS,
            &mut params,
        )
        .map_err(|e| e.to_string())?;

    // --- Microphone capture, mixed into the same playback stream ------------
    let mut mic_props = base_properties("Capture", "Communication", "sonora.mic");
    if let Some(target) = config.mic_source.as_deref() {
        mic_props.insert(*pw::keys::TARGET_OBJECT, target);
    }

    // The stream has to outlive this block: dropping `StreamBox` destroys the
    // PipeWire node, which is why the capture tap used to disappear silently.
    let mic_stream =
        pw::stream::StreamBox::new(&core, "sonora-mic", mic_props).map_err(|e| e.to_string())?;

    let queue = shared.mic_queue.clone();
    let levels = shared.mic_meters.clone();
    let _mic_listener = mic_stream
        .add_local_listener_with_user_data((queue, levels))
        .process(
            |stream, (queue, levels): &mut (Arc<ArrayQueue<f32>>, Arc<SharedMeters>)| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let datas = buffer.datas_mut();
                let Some(data) = datas.first_mut() else {
                    return;
                };
                // For captures, `chunk().size()` is the number of bytes the
                // graph actually wrote this cycle. Reading past it fed stale
                // buffer contents into the mix and the mic meter.
                let stride = CHANNELS * std::mem::size_of::<f32>();
                let bytes = (data.chunk().size() as usize)
                    .min(data.data().map(|slice| slice.len()).unwrap_or_default())
                    / stride
                    * stride;
                if bytes == 0 {
                    return;
                }
                let Some(slice) = data.data() else {
                    return;
                };
                let samples: &[f32] = bytemuck::cast_slice(&slice[..bytes]);
                let mut left = 0.0f32;
                let mut right = 0.0f32;
                for frame in samples.chunks_exact(CHANNELS) {
                    left = left.max(frame[0].abs());
                    right = right.max(frame[1].abs());
                    // A full queue means the playback side stalled; the
                    // newest frame is dropped so latency cannot grow.
                    if queue.push(frame[0]).is_err() {
                        break;
                    }
                    if queue.push(frame[1]).is_err() {
                        break;
                    }
                }
                levels.push(left, right);
            },
        )
        .register()
        .map_err(|e| e.to_string())?;

    let values = connect_params()?;
    let mut params =
        [spa::pod::Pod::from_bytes(&values)
            .ok_or_else(|| "invalid audio format pod".to_string())?];
    if let Err(err) = mic_stream.connect(
        spa::utils::Direction::Input,
        mic_target,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut params,
    ) {
        log::warn!("microphone stream failed to connect: {err}");
        shared.status.set_error(format!("microphone: {err}"));
    } else {
        shared.status.set_mic(config.mic_source.clone());
    }

    // --- Speaker / monitor output -------------------------------------------
    let mut monitor_props = base_properties("Playback", "Music", "sonora.monitor");
    if let Some(target) = config.monitor_device.as_deref() {
        monitor_props.insert(*pw::keys::TARGET_OBJECT, target);
    }
    let monitor_stream = pw::stream::StreamBox::new(&core, "sonora-monitor", monitor_props)
        .map_err(|e| e.to_string())?;
    let monitor_out = MonitorOut::new(shared.monitor_queue.clone(), shared.live.clone());
    let _monitor_listener = monitor_stream
        .add_local_listener_with_user_data(monitor_out)
        .process(|stream, out: &mut MonitorOut| {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let datas = buffer.datas_mut();
            let Some(data) = datas.first_mut() else {
                return;
            };
            let stride = CHANNELS * std::mem::size_of::<f32>();
            let requested = data.chunk().size() as usize;
            let bytes = {
                let Some(slice) = data.data() else {
                    return;
                };
                let bytes = if requested == 0 {
                    slice.len()
                } else {
                    requested.min(slice.len())
                } / stride
                    * stride;
                if bytes == 0 {
                    return;
                }
                let samples: &mut [f32] = bytemuck::cast_slice_mut(&mut slice[..bytes]);
                out.render(samples);
                bytes
            };
            let chunk = data.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = stride as _;
            *chunk.size_mut() = bytes as _;
        })
        .register()
        .map_err(|e| e.to_string())?;

    let values = connect_params()?;
    let mut params =
        [spa::pod::Pod::from_bytes(&values)
            .ok_or_else(|| "invalid audio format pod".to_string())?];
    if let Err(err) = monitor_stream.connect(
        spa::utils::Direction::Output,
        monitor_target,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut params,
    ) {
        log::warn!("monitor stream failed to connect: {err}");
    }

    // --- Level meter tap on the virtual source (post-chain) -----------------
    let mut capture_props = base_properties("Capture", "Music", "sonora.meter");
    capture_props.insert(*pw::keys::TARGET_OBJECT, SOURCE_NODE);

    let meter_stream = pw::stream::StreamBox::new(&core, "sonora-meter", capture_props)
        .map_err(|e| e.to_string())?;

    let meter_data = (
        shared.meters.clone(),
        shared.monitor_queue.clone(),
        shared.live.clone(),
    );
    let _meter_listener = meter_stream
        .add_local_listener_with_user_data(meter_data)
        .process(
            |stream,
             (meter, monitor, live): &mut (
                Arc<SharedMeters>,
                Arc<ArrayQueue<f32>>,
                Arc<LiveMonitor>,
            )| {
                let Some(mut buffer) = stream.dequeue_buffer() else {
                    return;
                };
                let datas = buffer.datas_mut();
                let Some(data) = datas.first_mut() else {
                    return;
                };
                let stride = CHANNELS * std::mem::size_of::<f32>();
                let bytes = (data.chunk().size() as usize)
                    .min(data.data().map(|slice| slice.len()).unwrap_or_default())
                    / stride
                    * stride;
                if bytes == 0 {
                    return;
                }
                let Some(slice) = data.data() else {
                    return;
                };
                let samples: &[f32] = bytemuck::cast_slice(&slice[..bytes]);
                let monitoring = live.mode() == MonitorMode::Loopback;
                let mut left = 0.0f32;
                let mut right = 0.0f32;
                for frame in samples.chunks_exact(CHANNELS) {
                    left = left.max(frame[0].abs());
                    right = right.max(frame[1].abs());
                    if monitoring {
                        if monitor.push(frame[0]).is_err() {
                            break;
                        }
                        if monitor.push(frame[1]).is_err() {
                            break;
                        }
                    }
                }
                meter.push(left, right);
            },
        )
        .register()
        .map_err(|e| e.to_string())?;

    let values = connect_params()?;
    let mut params =
        [spa::pod::Pod::from_bytes(&values)
            .ok_or_else(|| "invalid audio format pod".to_string())?];
    if let Err(err) = meter_stream.connect(
        spa::utils::Direction::Input,
        None,
        pw::stream::StreamFlags::AUTOCONNECT
            | pw::stream::StreamFlags::MAP_BUFFERS
            | pw::stream::StreamFlags::RT_PROCESS,
        &mut params,
    ) {
        // A missing meter tap must not take the soundboard down with it.
        log::warn!("meter stream failed to connect: {err}");
    }

    // --- Rebuild trigger ----------------------------------------------------
    let quit_loop = main_loop.as_raw_ptr() as usize;
    let restart = shared.restart.clone();
    let timer = main_loop.loop_().add_timer(move |_| {
        if restart.swap(false, Ordering::Relaxed) {
            unsafe { pw::sys::pw_main_loop_quit(quit_loop as *mut _) };
        }
    });
    let _ = timer.update_timer(None, Some(Duration::from_millis(120)));

    shared.status.running.store(true, Ordering::Relaxed);
    shared.status.rate.store(SAMPLE_RATE, Ordering::Relaxed);
    shared.status.clear_error();

    main_loop.run();

    shared.status.running.store(false, Ordering::Relaxed);
    Ok(())
}

fn run_chain(chain_cmds: Arc<ArrayQueue<ChainCmd>>, status: Arc<SharedStatus>) {
    pw::init();

    let main_loop = match pw::main_loop::MainLoopBox::new(None) {
        Ok(main_loop) => main_loop,
        Err(err) => {
            status.set_error(format!("cannot create main loop: {err}"));
            return;
        }
    };
    let Ok(context) = pw::context::ContextBox::new(main_loop.loop_(), None) else {
        status.set_error("cannot create pipewire context");
        return;
    };
    let Ok(_core) = context.connect(None) else {
        status.set_error("cannot connect to pipewire");
        return;
    };

    // The timer closure must be 'static, so hand it the raw context pointer.
    // The context outlives the main loop, which outlives the timer.
    let context_ptr = context.as_raw_ptr() as usize;
    let module = std::cell::Cell::new(std::ptr::null_mut::<pipewire_sys::pw_impl_module>());

    let timer = main_loop.loop_().add_timer(move |_| {
        while let Some(cmd) = chain_cmds.pop() {
            match cmd {
                ChainCmd::Load(preset) => {
                    let previous = module.replace(std::ptr::null_mut());
                    unsafe { filterchain::unload(previous) };
                    let loaded = unsafe { filterchain::load(context_ptr as *mut _, &preset) };
                    match loaded {
                        Ok(raw) => {
                            module.set(raw);
                            status.chain_loaded.store(true, Ordering::Relaxed);
                            status.clear_error();
                        }
                        Err(err) => {
                            status.chain_loaded.store(false, Ordering::Relaxed);
                            status.set_error(err);
                        }
                    }
                }
                ChainCmd::Unload => {
                    let previous = module.replace(std::ptr::null_mut());
                    unsafe { filterchain::unload(previous) };
                    status.chain_loaded.store(false, Ordering::Relaxed);
                }
            }
        }
    });
    timer.update_timer(
        Some(Duration::from_millis(80)),
        Some(Duration::from_millis(80)),
    );

    main_loop.run();
}
