//! Shared data model for Sonora.
//!
//! Everything in this crate is plain data: it is serialized straight to the UI
//! and turned into a PipeWire `filter-chain` graph by the engine. Keeping the
//! model here means the UI, the engine and future CLI tooling all agree on one
//! shape.

use serde::{Deserialize, Serialize};

pub mod domain;

pub use domain::{
    ChainEndpointSpec, ChainId, DomainError, Metadata, Mode, ModeConfig,
    PRESET_DOCUMENT_SCHEMA_VERSION, PresetDocumentV1, PresetId, Route, RoutingEndpoint,
    RoutingPlan, TapId, Workspace, WorkspaceId,
};

/// Node names of the two virtual devices Sonora exposes to PipeWire.
pub const SINK_NODE: &str = "sonora.effects.input";
pub const SOURCE_NODE: &str = "sonora.effects.output";
pub const SINK_LABEL: &str = "Sonora Mic";
pub const SOURCE_LABEL: &str = "Sonora Output";

/// Frequencies (Hz) of the default ten-band equalizer.
pub const DEFAULT_BAND_FREQS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

/// Filter shape of an equalizer band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BandKind {
    Peaking,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

impl BandKind {
    /// The `label` of the matching biquad plugin inside `filter-chain`.
    pub fn pipewire_label(self) -> &'static str {
        match self {
            Self::Peaking => "bq_peaking",
            Self::LowShelf => "bq_lowshelf",
            Self::HighShelf => "bq_highshelf",
            Self::HighPass => "bq_highpass",
            Self::LowPass => "bq_lowpass",
        }
    }

    /// Cut/boost only makes sense for the shelf and peaking shapes.
    pub fn supports_gain(self) -> bool {
        matches!(self, Self::Peaking | Self::LowShelf | Self::HighShelf)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Peaking => "Peak",
            Self::LowShelf => "Low shelf",
            Self::HighShelf => "High shelf",
            Self::HighPass => "Low cut",
            Self::LowPass => "High cut",
        }
    }
}

/// A single equalizer band.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    /// Center / cutoff frequency in Hz.
    pub freq: f32,
    /// Cut or boost in dB (ignored by the cut filters).
    pub gain_db: f32,
    /// Resonance.
    pub q: f32,
    pub kind: BandKind,
    pub enabled: bool,
}

impl EqBand {
    pub fn peaking(freq: f32) -> Self {
        Self {
            freq,
            gain_db: 0.0,
            q: 1.0,
            kind: BandKind::Peaking,
            enabled: true,
        }
    }
}

/// Peak limiter settings.
///
/// Hosting note: inserted into the `filter-chain` between the equalizer and
/// user-added modules when enabled and the Calf LV2 `Limiter` plugin is
/// installed. `threshold_db` maps to the plugin's linear `limit` ceiling and
/// `release_ms` to its release time; without Calf the node is skipped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Limiter {
    pub enabled: bool,
    pub threshold_db: f32,
    pub release_ms: f32,
}

impl Default for Limiter {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold_db: -1.0,
            release_ms: 120.0,
        }
    }
}

/// Extra modules that can be inserted after the equalizer.
///
/// These are the modules the bundled `filter-chain` can run on this build:
/// builtins (gain, convolution, gate, DC blocker) and LV2 plugins (compressor,
/// limiter, reverb). Everything is hosted inside PipeWire, no helper process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtraKind {
    /// A trim stage, in dB.
    Gain,
    /// Convolution reverb driven by an impulse-response file.
    Convolver,
    /// Stereo compressor (Calf LV2).
    Compressor,
    /// Stereo brick-wall limiter (Calf LV2).
    Limiter,
    /// Algorithmic stereo reverb (Calf LV2).
    Reverb,
    /// Downward expander for low-level noise.
    NoiseGate,
    /// Removes DC offset and very low rumble.
    DcBlock,
}

/// One user-added module in the effects chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtraEffect {
    pub id: u64,
    pub kind: ExtraKind,
    pub enabled: bool,
    /// Level of this stage in dB (gain, or wet level of a convolver).
    #[serde(default)]
    pub gain_db: f32,
    /// Impulse response path for [`ExtraKind::Convolver`].
    #[serde(default)]
    pub ir: Option<String>,
    /// Energy-normalisation factor computed when the impulse was loaded, so a
    /// hot kernel cannot blow the chain up.
    #[serde(default = "unity")]
    pub ir_norm: f32,
    /// Compressor/limiter/gate threshold, in dB.
    #[serde(default)]
    pub threshold_db: f32,
    /// Compressor ratio, `1.0` meaning no compression.
    #[serde(default = "unity")]
    pub ratio: f32,
    /// Attack or lookahead time in milliseconds.
    #[serde(default)]
    pub attack_ms: f32,
    /// Release time in milliseconds.
    #[serde(default)]
    pub release_ms: f32,
    /// Reverb decay time in seconds.
    #[serde(default)]
    pub decay_s: f32,
    /// Reverb room size, `0.0`..`5.0`.
    #[serde(default)]
    pub room_size: f32,
    /// Wet amount for modules that mix dry and wet signal.
    #[serde(default)]
    pub mix: f32,
}

fn unity() -> f32 {
    1.0
}

impl ExtraEffect {
    pub fn new(id: u64, kind: ExtraKind) -> Self {
        let (threshold_db, ratio, attack_ms, release_ms, decay_s, room_size, mix) = match kind {
            ExtraKind::Compressor => (-18.0, 3.0, 10.0, 120.0, 0.0, 0.0, 0.0),
            ExtraKind::Limiter => (-1.0, 1.0, 2.0, 50.0, 0.0, 0.0, 0.0),
            ExtraKind::Reverb => (0.0, 1.0, 0.0, 0.0, 1.8, 1.5, 0.25),
            ExtraKind::NoiseGate => (-45.0, 1.0, 10.0, 180.0, 0.0, 0.0, 0.0),
            _ => (0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        };
        Self {
            id,
            kind,
            enabled: true,
            gain_db: 0.0,
            ir: None,
            ir_norm: 1.0,
            threshold_db,
            ratio,
            attack_ms,
            release_ms,
            decay_s,
            room_size,
            mix,
        }
    }

    /// Change one parameter, keeping it inside the range the hosted module
    /// accepts. Unknown keys are ignored so an old UI cannot break a preset.
    pub fn set_param(&mut self, name: &str, value: f32) -> bool {
        let clamp = |lo: f32, hi: f32| value.clamp(lo, hi);
        match name {
            "threshold_db" => self.threshold_db = clamp(-60.0, 0.0),
            "ratio" => self.ratio = clamp(1.0, 20.0),
            "attack_ms" => self.attack_ms = clamp(0.1, 200.0),
            "release_ms" => self.release_ms = clamp(1.0, 2000.0),
            "decay_s" => self.decay_s = clamp(0.4, 15.0),
            "room_size" => self.room_size = clamp(0.0, 5.0),
            "mix" => self.mix = clamp(0.0, 1.0),
            _ => return false,
        }
        true
    }
}

/// A complete effects preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    /// Global gain applied before the equalizer, in dB.
    pub preamp_db: f32,
    /// Gain applied after the equalizer, in dB.
    pub output_gain_db: f32,
    pub bands: Vec<EqBand>,
    pub limiter: Limiter,
    /// Modules the user added between the equalizer and the output gain.
    #[serde(default)]
    pub extras: Vec<ExtraEffect>,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            preamp_db: 0.0,
            output_gain_db: 0.0,
            bands: DEFAULT_BAND_FREQS
                .iter()
                .copied()
                .map(EqBand::peaking)
                .collect(),
            limiter: Limiter::default(),
            extras: Vec::new(),
        }
    }
}

impl Preset {
    /// Linear gain the graph has to apply for a dB value.
    pub fn db_to_linear(db: f32) -> f32 {
        10f32.powf(db / 20.0)
    }

    /// Bands that will actually be part of the graph.
    pub fn active_bands(&self) -> impl Iterator<Item = &EqBand> {
        self.bands.iter().filter(|b| b.enabled)
    }
}

/// Live snapshot of the audio server, shown in the title bar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub running: bool,
    /// `true` once the `filter-chain` module owns the virtual devices.
    pub chain_loaded: bool,
    pub sample_rate: u32,
    pub sink: String,
    pub source: String,
    /// Microphone node being captured, or `None` for the system default.
    #[serde(default)]
    pub mic: Option<String>,
    /// Last error reported by the audio thread, if any.
    pub error: Option<String>,
}

impl EngineStatus {
    pub fn stopped() -> Self {
        Self {
            running: false,
            chain_loaded: false,
            sample_rate: 0,
            sink: SINK_NODE.into(),
            source: SOURCE_NODE.into(),
            mic: None,
            error: None,
        }
    }
}

/// A client stream currently connected to the graph: something playing audio
/// into a sink (a "player") or capturing audio from a source (a "recorder").
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioStream {
    /// PipeWire global id, used to address the stream when changing its volume.
    pub id: u32,
    /// `node.name`, stable while the stream is alive.
    pub name: String,
    /// `application.name`, falling back to the process binary.
    pub app: String,
    /// `media.name`, falling back to the node description.
    pub title: String,
    /// `true` when the stream is playing into a sink, `false` when recording.
    pub playback: bool,
    /// Linear volume, 1.0 is unity.
    pub volume: f32,
    pub muted: bool,
}

/// Output levels, in linear peak amplitude (0.0 ..= 1.0).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Meters {
    pub peak_l: f32,
    pub peak_r: f32,
    /// Raw microphone level, before the effects chain.
    #[serde(default)]
    pub mic_l: f32,
    #[serde(default)]
    pub mic_r: f32,
}

/// One soundboard pad.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundPad {
    pub id: u64,
    pub name: String,
    pub path: String,
    /// Playback gain, 0.0 ..= 2.0.
    pub volume: f32,
    pub duration_s: f32,
    /// Accent colour index used by the UI.
    pub slot: u8,
    /// Keyboard shortcut such as `Ctrl+Shift+1`, handled by the window.
    #[serde(default)]
    pub hotkey: Option<String>,
}

/// One PipeWire node the user can pick as an input or an output.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevice {
    /// `node.name`, stable across sessions.
    pub name: String,
    /// Human readable `node.description`.
    pub description: String,
    /// `true` for playback sinks, `false` for capture sources.
    pub sink: bool,
    /// Monitor sources duplicate what a sink plays.
    pub monitor: bool,
    /// Reserved for a future "system default" flag.
    pub default: bool,
}

/// Where the processed signal is sent for listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorMode {
    /// Silent.
    Off,
    /// Hear exactly what apps receive through the virtual microphone.
    Loopback,
    /// Generate a test signal to check a device.
    Tone,
}

/// Waveform used by the test generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToneShape {
    Sine,
    Pink,
    White,
}

/// Monitoring / test-signal settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorConfig {
    pub mode: MonitorMode,
    /// Sink `node.name`, `None` = system default output.
    #[serde(default)]
    pub device: Option<String>,
    pub gain: f32,
    pub shape: ToneShape,
    pub frequency: f32,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            mode: MonitorMode::Off,
            device: None,
            gain: 0.5,
            shape: ToneShape::Sine,
            frequency: 440.0,
        }
    }
}

/// Which audio device Sonora should treat as its playback endpoint when the
/// user wants the processed signal on speakers instead of in the virtual mic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    VirtualMic,
    Speakers,
}
