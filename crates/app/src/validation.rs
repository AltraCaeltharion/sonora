//! Unified validation and clamping contract for the application layer.
//!
//! Finite values are clamped into the documented runtime-safe ranges below.
//! NaN and infinity are never clamped: they are rejected with
//! [`AppError::NonFinite`] before any state transition or engine call.

use sonora_core::{EqBand, ExtraEffect, Limiter, MonitorConfig, Preset, SoundPad};
use sonora_store::ConfigV1;

use crate::error::AppError;

pub const MASTER_RANGE: (f32, f32) = (0.0, 2.0);
/// Shared range for `preamp_db`, `output_gain_db`, EQ band gain and extra
/// effect gain.
pub const DB_GAIN_RANGE: (f32, f32) = (-24.0, 24.0);
pub const BAND_FREQ_RANGE: (f32, f32) = (20.0, 20_000.0);
pub const BAND_Q_RANGE: (f32, f32) = (0.1, 18.0);
pub const LIMITER_THRESHOLD_RANGE: (f32, f32) = (-24.0, 0.0);
pub const LIMITER_RELEASE_RANGE: (f32, f32) = (10.0, 1_000.0);
pub const MONITOR_GAIN_RANGE: (f32, f32) = (0.0, 2.0);
pub const MONITOR_FREQ_RANGE: (f32, f32) = (20.0, 20_000.0);
pub const PAD_VOLUME_RANGE: (f32, f32) = (0.0, 2.0);
pub const STREAM_VOLUME_RANGE: (f32, f32) = (0.0, 1.5);
pub const PAD_DURATION_RANGE: (f32, f32) = (0.0, 86_400.0);

pub const IR_NORM_RANGE: (f32, f32) = (0.0, 4.0);
pub const EXTRA_THRESHOLD_RANGE: (f32, f32) = (-60.0, 0.0);
pub const EXTRA_RATIO_RANGE: (f32, f32) = (1.0, 20.0);
pub const EXTRA_ATTACK_RANGE: (f32, f32) = (0.1, 200.0);
pub const EXTRA_RELEASE_RANGE: (f32, f32) = (1.0, 2_000.0);
pub const EXTRA_DECAY_RANGE: (f32, f32) = (0.4, 15.0);
pub const EXTRA_ROOM_SIZE_RANGE: (f32, f32) = (0.0, 5.0);
pub const EXTRA_MIX_RANGE: (f32, f32) = (0.0, 1.0);

/// Clamp one finite value into `range`, rejecting NaN and infinity.
pub fn clamp_finite(field: &'static str, value: f32, range: (f32, f32)) -> Result<f32, AppError> {
    if !value.is_finite() {
        return Err(AppError::NonFinite { field, value });
    }
    Ok(value.clamp(range.0, range.1))
}

pub fn clamp_master(value: f32) -> Result<f32, AppError> {
    clamp_finite("master", value, MASTER_RANGE)
}

pub fn clamp_preamp_db(value: f32) -> Result<f32, AppError> {
    clamp_finite("preset.preamp_db", value, DB_GAIN_RANGE)
}

pub fn clamp_output_gain_db(value: f32) -> Result<f32, AppError> {
    clamp_finite("preset.output_gain_db", value, DB_GAIN_RANGE)
}

pub fn clamp_band_gain(value: f32) -> Result<f32, AppError> {
    clamp_finite("band.gain_db", value, DB_GAIN_RANGE)
}

pub fn clamp_band_freq(value: f32) -> Result<f32, AppError> {
    clamp_finite("band.freq", value, BAND_FREQ_RANGE)
}

pub fn clamp_band_q(value: f32) -> Result<f32, AppError> {
    clamp_finite("band.q", value, BAND_Q_RANGE)
}

pub fn clamp_limiter_threshold(value: f32) -> Result<f32, AppError> {
    clamp_finite("limiter.threshold_db", value, LIMITER_THRESHOLD_RANGE)
}

pub fn clamp_limiter_release(value: f32) -> Result<f32, AppError> {
    clamp_finite("limiter.release_ms", value, LIMITER_RELEASE_RANGE)
}

pub fn clamp_monitor_gain(value: f32) -> Result<f32, AppError> {
    clamp_finite("monitor.gain", value, MONITOR_GAIN_RANGE)
}

pub fn clamp_monitor_frequency(value: f32) -> Result<f32, AppError> {
    clamp_finite("monitor.frequency", value, MONITOR_FREQ_RANGE)
}

pub fn clamp_pad_volume(value: f32) -> Result<f32, AppError> {
    clamp_finite("pad.volume", value, PAD_VOLUME_RANGE)
}

pub fn clamp_stream_volume(value: f32) -> Result<f32, AppError> {
    clamp_finite("stream.volume", value, STREAM_VOLUME_RANGE)
}

pub fn clamp_pad_duration(value: f32) -> Result<f32, AppError> {
    clamp_finite("pad.duration_s", value, PAD_DURATION_RANGE)
}

pub fn clamp_effect_gain(value: f32) -> Result<f32, AppError> {
    clamp_finite("extra.gain_db", value, DB_GAIN_RANGE)
}

pub fn clamp_ir_norm(value: f32) -> Result<f32, AppError> {
    clamp_finite("extra.ir_norm", value, IR_NORM_RANGE)
}

/// Clamp one `ExtraEffect` parameter by its canonical name.
pub fn apply_extra_param(effect: &mut ExtraEffect, name: &str, value: f32) -> Result<(), AppError> {
    let clamped = match name {
        "gain_db" => clamp_effect_gain(value)?,
        "ir_norm" => clamp_ir_norm(value)?,
        "threshold_db" => clamp_finite("extra.threshold_db", value, EXTRA_THRESHOLD_RANGE)?,
        "ratio" => clamp_finite("extra.ratio", value, EXTRA_RATIO_RANGE)?,
        "attack_ms" => clamp_finite("extra.attack_ms", value, EXTRA_ATTACK_RANGE)?,
        "release_ms" => clamp_finite("extra.release_ms", value, EXTRA_RELEASE_RANGE)?,
        "decay_s" => clamp_finite("extra.decay_s", value, EXTRA_DECAY_RANGE)?,
        "room_size" => clamp_finite("extra.room_size", value, EXTRA_ROOM_SIZE_RANGE)?,
        "mix" => clamp_finite("extra.mix", value, EXTRA_MIX_RANGE)?,
        other => {
            return Err(AppError::InvalidCommand(format!(
                "unknown effect parameter {other:?}"
            )));
        }
    };
    match name {
        "gain_db" => effect.gain_db = clamped,
        "ir_norm" => effect.ir_norm = clamped,
        "threshold_db" => effect.threshold_db = clamped,
        "ratio" => effect.ratio = clamped,
        "attack_ms" => effect.attack_ms = clamped,
        "release_ms" => effect.release_ms = clamped,
        "decay_s" => effect.decay_s = clamped,
        "room_size" => effect.room_size = clamped,
        "mix" => effect.mix = clamped,
        _ => {}
    }
    Ok(())
}

pub fn clamp_band(band: &mut EqBand) -> Result<(), AppError> {
    band.freq = clamp_band_freq(band.freq)?;
    band.gain_db = clamp_band_gain(band.gain_db)?;
    band.q = clamp_band_q(band.q)?;
    Ok(())
}

pub fn clamp_limiter(limiter: &mut Limiter) -> Result<(), AppError> {
    limiter.threshold_db = clamp_limiter_threshold(limiter.threshold_db)?;
    limiter.release_ms = clamp_limiter_release(limiter.release_ms)?;
    Ok(())
}

pub fn clamp_extra(effect: &mut ExtraEffect) -> Result<(), AppError> {
    effect.gain_db = clamp_effect_gain(effect.gain_db)?;
    effect.ir_norm = clamp_ir_norm(effect.ir_norm)?;
    effect.threshold_db = clamp_finite(
        "extra.threshold_db",
        effect.threshold_db,
        EXTRA_THRESHOLD_RANGE,
    )?;
    effect.ratio = clamp_finite("extra.ratio", effect.ratio, EXTRA_RATIO_RANGE)?;
    effect.attack_ms = clamp_finite("extra.attack_ms", effect.attack_ms, EXTRA_ATTACK_RANGE)?;
    effect.release_ms = clamp_finite("extra.release_ms", effect.release_ms, EXTRA_RELEASE_RANGE)?;
    effect.decay_s = clamp_finite("extra.decay_s", effect.decay_s, EXTRA_DECAY_RANGE)?;
    effect.room_size = clamp_finite("extra.room_size", effect.room_size, EXTRA_ROOM_SIZE_RANGE)?;
    effect.mix = clamp_finite("extra.mix", effect.mix, EXTRA_MIX_RANGE)?;
    Ok(())
}

pub fn clamp_preset(preset: &mut Preset) -> Result<(), AppError> {
    preset.preamp_db = clamp_preamp_db(preset.preamp_db)?;
    preset.output_gain_db = clamp_output_gain_db(preset.output_gain_db)?;
    for band in &mut preset.bands {
        clamp_band(band)?;
    }
    clamp_limiter(&mut preset.limiter)?;
    for effect in &mut preset.extras {
        clamp_extra(effect)?;
    }
    Ok(())
}

pub fn clamp_monitor(monitor: &mut MonitorConfig) -> Result<(), AppError> {
    monitor.gain = clamp_monitor_gain(monitor.gain)?;
    monitor.frequency = clamp_monitor_frequency(monitor.frequency)?;
    Ok(())
}

pub fn clamp_pad(pad: &mut SoundPad) -> Result<(), AppError> {
    pad.volume = clamp_pad_volume(pad.volume)?;
    pad.duration_s = clamp_pad_duration(pad.duration_s)?;
    Ok(())
}

pub fn clamp_config_v1(config: &mut ConfigV1) -> Result<(), AppError> {
    clamp_preset(&mut config.preset.preset)?;
    config.master = clamp_master(config.master)?;
    clamp_monitor(&mut config.monitor)?;
    for pad in &mut config.pads {
        clamp_pad(pad)?;
    }
    Ok(())
}
