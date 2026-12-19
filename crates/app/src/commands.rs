//! Strongly typed UI-to-session command vocabulary and acknowledgement types.

use std::fmt;

use sonora_core::{BandKind, Mode, ToneShape};

use crate::error::AppError;

/// Monotonic identifier assigned on the caller side before dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(u64);

impl CommandId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Typed commands covering the UI bridge needs of the Qt and Tauri shells.
#[derive(Debug, Clone, PartialEq)]
pub enum AppCommand {
    SetPresetName {
        name: String,
    },
    SetEffectGain {
        id: u64,
        gain_db: f32,
    },
    SetEffectParam {
        id: u64,
        name: String,
        value: f32,
    },
    SetEffectIr {
        id: u64,
        path: Option<String>,
    },
    SetMonitorGain {
        gain: f32,
    },
    SetMonitorShape {
        shape: ToneShape,
    },
    SetMonitorFrequency {
        frequency: f32,
    },
    SetMaster {
        master: f32,
    },
    SetEqBandGain {
        index: usize,
        gain_db: f32,
    },
    SetEqBandFreq {
        index: usize,
        freq: f32,
    },
    SetEqBandQ {
        index: usize,
        q: f32,
    },
    SetEqBandEnabled {
        index: usize,
        enabled: bool,
    },
    SetEqBandKind {
        index: usize,
        kind: BandKind,
    },
    SetLimiterEnabled {
        enabled: bool,
    },
    SetLimiterThreshold {
        threshold_db: f32,
    },
    SetLimiterRelease {
        release_ms: f32,
    },
    AddPad {
        id: u64,
        name: String,
        path: String,
        volume: f32,
        duration_s: f32,
        slot: u8,
        hotkey: Option<String>,
    },
    RemovePad {
        id: u64,
    },
    SetPadHotkey {
        id: u64,
        hotkey: Option<String>,
    },
    SetPadVolume {
        id: u64,
        volume: f32,
    },
    SelectMicSource {
        source: Option<String>,
    },
    SetStreamVolume {
        stream_id: u32,
        volume: f32,
    },
    SetStreamMute {
        stream_id: u32,
        muted: bool,
    },
    SwitchMode {
        mode: Mode,
    },
}

impl AppCommand {
    /// Last-value-wins coalescing key for high-frequency control changes.
    ///
    /// Commands returning `None` are applied in order and act as barriers
    /// which flush pending coalesced controls first.
    pub fn coalesce_key(&self) -> Option<CoalesceKey> {
        match self {
            Self::SetEffectGain { id, .. } => Some(CoalesceKey::EffectGain(*id)),
            Self::SetEffectParam { id, name, .. } => Some(CoalesceKey::EffectParam {
                id: *id,
                name: name.clone(),
            }),
            Self::SetMonitorGain { .. } => Some(CoalesceKey::MonitorGain),
            Self::SetMonitorFrequency { .. } => Some(CoalesceKey::MonitorFrequency),
            Self::SetMaster { .. } => Some(CoalesceKey::Master),
            Self::SetEqBandGain { index, .. } => Some(CoalesceKey::BandGain(*index)),
            Self::SetEqBandFreq { index, .. } => Some(CoalesceKey::BandFreq(*index)),
            Self::SetEqBandQ { index, .. } => Some(CoalesceKey::BandQ(*index)),
            Self::SetLimiterThreshold { .. } => Some(CoalesceKey::LimiterThreshold),
            Self::SetLimiterRelease { .. } => Some(CoalesceKey::LimiterRelease),
            Self::SetPadVolume { id, .. } => Some(CoalesceKey::PadVolume(*id)),
            Self::SetStreamVolume { stream_id, .. } => Some(CoalesceKey::StreamVolume(*stream_id)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoalesceKey {
    EffectGain(u64),
    EffectParam { id: u64, name: String },
    MonitorGain,
    MonitorFrequency,
    Master,
    BandGain(usize),
    BandFreq(usize),
    BandQ(usize),
    LimiterThreshold,
    LimiterRelease,
    PadVolume(u64),
    StreamVolume(u32),
}

/// Result of executing one command.
#[derive(Debug)]
pub enum CommandOutcome {
    Applied,
    Coalesced,
    Rejected(AppError),
}

/// Acknowledgement paired with the command identifier.
#[derive(Debug)]
pub struct CommandAck {
    pub id: CommandId,
    pub outcome: CommandOutcome,
    pub state_revision: u64,
}
