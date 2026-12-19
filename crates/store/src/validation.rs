//! Structural compatibility helpers and non-destructive value validation.
//!
//! Structural errors (missing required fields, wrong JSON types, unknown
//! schema versions) are rejected by parsing. Out-of-range values are
//! **preserved but warned**: legacy SONORA accepted them and some of them are
//! only clamped or reinterpreted at runtime. The store must never silently
//! clamp or rewrite user values.

use serde_json::{Map, Value};

use sonora_core::{ExtraEffect, ExtraKind, MonitorConfig, Preset, SoundPad};

use crate::config::{ConfigV1, LegacyConfigV0};

/// A field present in a legacy document but not part of its schema.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownField {
    pub path: String,
    pub value: Value,
}

/// A single non-fatal validation warning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: String,
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(
        code: impl Into<String>,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            path: path.into(),
            message: message.into(),
        }
    }
}

/// Collection of non-fatal warnings. Fatal structural/domain errors are
/// returned as [`crate::StoreError`] instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn warnings(&self) -> &[ValidationIssue] {
        &self.warnings
    }

    pub fn into_warnings(self) -> Vec<ValidationIssue> {
        self.warnings
    }

    pub fn is_clean(&self) -> bool {
        self.warnings.is_empty()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    pub fn push(&mut self, issue: ValidationIssue) {
        self.warnings.push(issue);
    }
}

const CONFIG_V0_KEYS: [&str; 5] = ["preset", "pads", "master", "mic_source", "monitor"];
const PRESET_KEYS: [&str; 6] = [
    "name",
    "preamp_db",
    "output_gain_db",
    "bands",
    "limiter",
    "extras",
];
const BAND_KEYS: [&str; 5] = ["freq", "gain_db", "q", "kind", "enabled"];
const LIMITER_KEYS: [&str; 3] = ["enabled", "threshold_db", "release_ms"];
const EXTRA_KEYS: [&str; 13] = [
    "id",
    "kind",
    "enabled",
    "gain_db",
    "ir",
    "ir_norm",
    "threshold_db",
    "ratio",
    "attack_ms",
    "release_ms",
    "decay_s",
    "room_size",
    "mix",
];
const PAD_KEYS: [&str; 7] = [
    "id",
    "name",
    "path",
    "volume",
    "duration_s",
    "slot",
    "hotkey",
];
const MONITOR_KEYS: [&str; 5] = ["mode", "device", "gain", "shape", "frequency"];

/// Find fields in a legacy V0 JSON value that are not part of its schema.
///
/// The legacy `Preset` serde representation silently drops unknown fields
/// during reserialization. This detector reports those fields so callers can
/// document them and rely on the byte-identical backup before any migration.
pub fn find_legacy_unknown_fields(value: &Value) -> Vec<UnknownField> {
    let mut unknown = Vec::new();
    let Some(root) = value.as_object() else {
        return unknown;
    };
    check_unknown_keys(root, &CONFIG_V0_KEYS, "", &mut unknown);

    if let Some(preset) = root.get("preset").and_then(Value::as_object) {
        let preset_path = "preset";
        check_unknown_keys(preset, &PRESET_KEYS, preset_path, &mut unknown);

        if let Some(bands) = preset.get("bands").and_then(Value::as_array) {
            for (index, band) in bands.iter().enumerate() {
                if let Some(band) = band.as_object() {
                    let path = format!("{preset_path}.bands[{index}]");
                    check_unknown_keys(band, &BAND_KEYS, &path, &mut unknown);
                }
            }
        }
        if let Some(limiter) = preset.get("limiter").and_then(Value::as_object) {
            check_unknown_keys(
                limiter,
                &LIMITER_KEYS,
                &format!("{preset_path}.limiter"),
                &mut unknown,
            );
        }
        if let Some(extras) = preset.get("extras").and_then(Value::as_array) {
            for (index, extra) in extras.iter().enumerate() {
                if let Some(extra) = extra.as_object() {
                    let path = format!("{preset_path}.extras[{index}]");
                    check_unknown_keys(extra, &EXTRA_KEYS, &path, &mut unknown);
                }
            }
        }
    }

    if let Some(pads) = root.get("pads").and_then(Value::as_array) {
        for (index, pad) in pads.iter().enumerate() {
            if let Some(pad) = pad.as_object() {
                let path = format!("pads[{index}]");
                check_unknown_keys(pad, &PAD_KEYS, &path, &mut unknown);
            }
        }
    }
    if let Some(monitor) = root.get("monitor").and_then(Value::as_object) {
        check_unknown_keys(monitor, &MONITOR_KEYS, "monitor", &mut unknown);
    }
    unknown
}

fn check_unknown_keys(
    object: &Map<String, Value>,
    known: &[&str],
    prefix: &str,
    unknown: &mut Vec<UnknownField>,
) {
    for (key, value) in object {
        if !known.contains(&key.as_str()) {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            unknown.push(UnknownField {
                path,
                value: value.clone(),
            });
        }
    }
}

/// Validation warning for an unknown legacy field.
pub(crate) fn unknown_field_warning(field: &UnknownField) -> ValidationIssue {
    ValidationIssue::new(
        "legacy_unknown_field",
        field.path.clone(),
        format!(
            "unknown legacy field {} is not representable in V1; the original source is preserved by backup and listed in the migration report",
            field.path
        ),
    )
}

/// Append unknown-field warnings to a report.
pub(crate) fn append_unknown_field_warnings(
    report: &mut ValidationReport,
    fields: &[UnknownField],
) {
    for field in fields {
        report.push(unknown_field_warning(field));
    }
}

/// Validate legacy V0 values without changing them.
pub fn validate_legacy_config_values(config: &LegacyConfigV0) -> ValidationReport {
    let mut report = ValidationReport::new();
    validate_preset_values(&config.preset, &mut report);
    validate_runtime_values(
        &config.pads,
        config.master,
        config.mic_source.as_deref(),
        &config.monitor,
        &mut report,
    );
    report
}

/// Validate V1 values without changing them.
pub fn validate_config_v1_values(config: &ConfigV1) -> ValidationReport {
    let mut report = ValidationReport::new();
    validate_preset_values(&config.preset.preset, &mut report);
    validate_runtime_values(
        &config.pads,
        config.master,
        config.mic_source.as_deref(),
        &config.monitor,
        &mut report,
    );
    report
}

fn validate_preset_values(preset: &Preset, report: &mut ValidationReport) {
    if preset.name.trim().is_empty() {
        report.push(ValidationIssue::new(
            "preset_name_empty",
            "preset.name",
            "preset name is empty; value preserved",
        ));
    }
    check_range(
        report,
        "preset.preamp_db",
        "preamp_db_out_of_range",
        preset.preamp_db,
        -24.0,
        24.0,
    );
    check_range(
        report,
        "preset.output_gain_db",
        "output_gain_db_out_of_range",
        preset.output_gain_db,
        -24.0,
        24.0,
    );

    for (index, band) in preset.bands.iter().enumerate() {
        let prefix = format!("preset.bands[{index}]");
        check_range(
            report,
            &format!("{prefix}.freq"),
            "eq_freq_out_of_range",
            band.freq,
            20.0,
            20_000.0,
        );
        check_range(
            report,
            &format!("{prefix}.gain_db"),
            "eq_gain_db_out_of_range",
            band.gain_db,
            -18.0,
            18.0,
        );
        check_range(
            report,
            &format!("{prefix}.q"),
            "eq_q_out_of_range",
            band.q,
            0.05,
            20.0,
        );
    }

    check_range(
        report,
        "preset.limiter.threshold_db",
        "limiter_threshold_out_of_range",
        preset.limiter.threshold_db,
        -24.0,
        0.0,
    );
    check_range(
        report,
        "preset.limiter.release_ms",
        "limiter_release_out_of_range",
        preset.limiter.release_ms,
        10.0,
        1_000.0,
    );

    for (index, extra) in preset.extras.iter().enumerate() {
        validate_extra_values(extra, index, report);
    }
}

fn validate_extra_values(extra: &ExtraEffect, index: usize, report: &mut ValidationReport) {
    let prefix = format!("preset.extras[{index}]");
    match extra.kind {
        ExtraKind::Gain => check_range(
            report,
            &format!("{prefix}.gain_db"),
            "extra_gain_out_of_range",
            extra.gain_db,
            -24.0,
            12.0,
        ),
        ExtraKind::Convolver => {
            check_range(
                report,
                &format!("{prefix}.gain_db"),
                "extra_gain_out_of_range",
                extra.gain_db,
                -24.0,
                12.0,
            );
            check_range(
                report,
                &format!("{prefix}.ir_norm"),
                "extra_ir_norm_out_of_range",
                extra.ir_norm,
                0.0,
                4.0,
            );
            if let Some(path) = &extra.ir {
                if path.trim().is_empty() {
                    report.push(ValidationIssue::new(
                        "ir_path_empty",
                        format!("{prefix}.ir"),
                        "impulse response path is empty; value preserved (existence is not checked by the store)",
                    ));
                } else if path.contains('\0') {
                    report.push(ValidationIssue::new(
                        "ir_path_contains_nul",
                        format!("{prefix}.ir"),
                        "impulse response path contains a NUL character; value preserved",
                    ));
                }
            }
        }
        ExtraKind::Compressor => {
            check_range(
                report,
                &format!("{prefix}.threshold_db"),
                "extra_threshold_out_of_range",
                extra.threshold_db,
                -60.0,
                0.0,
            );
            check_range(
                report,
                &format!("{prefix}.ratio"),
                "extra_ratio_out_of_range",
                extra.ratio,
                1.0,
                20.0,
            );
            check_range(
                report,
                &format!("{prefix}.attack_ms"),
                "extra_attack_out_of_range",
                extra.attack_ms,
                0.1,
                200.0,
            );
            check_range(
                report,
                &format!("{prefix}.release_ms"),
                "extra_release_out_of_range",
                extra.release_ms,
                1.0,
                1_000.0,
            );
        }
        ExtraKind::Limiter => {
            check_range(
                report,
                &format!("{prefix}.threshold_db"),
                "extra_threshold_out_of_range",
                extra.threshold_db,
                -24.0,
                0.0,
            );
            check_range(
                report,
                &format!("{prefix}.release_ms"),
                "extra_release_out_of_range",
                extra.release_ms,
                1.0,
                1_000.0,
            );
        }
        ExtraKind::Reverb => {
            check_range(
                report,
                &format!("{prefix}.decay_s"),
                "extra_decay_out_of_range",
                extra.decay_s,
                0.4,
                15.0,
            );
            check_range(
                report,
                &format!("{prefix}.room_size"),
                "extra_room_size_out_of_range",
                extra.room_size,
                0.0,
                5.0,
            );
            check_range(
                report,
                &format!("{prefix}.mix"),
                "extra_mix_out_of_range",
                extra.mix,
                0.0,
                1.0,
            );
        }
        ExtraKind::NoiseGate => {
            check_range(
                report,
                &format!("{prefix}.threshold_db"),
                "extra_threshold_out_of_range",
                extra.threshold_db,
                -70.0,
                0.0,
            );
            check_range(
                report,
                &format!("{prefix}.attack_ms"),
                "extra_attack_out_of_range",
                extra.attack_ms,
                0.1,
                10.0,
            );
            check_range(
                report,
                &format!("{prefix}.release_ms"),
                "extra_release_out_of_range",
                extra.release_ms,
                1.0,
                1_000.0,
            );
        }
        ExtraKind::DcBlock => {}
    }
}

fn validate_runtime_values(
    pads: &[SoundPad],
    master: f32,
    mic_source: Option<&str>,
    monitor: &MonitorConfig,
    report: &mut ValidationReport,
) {
    if !master.is_finite() || master > 2.0 {
        report.push(ValidationIssue::new(
            "master_out_of_range",
            "master",
            format!(
                "master = {master} is outside documented compatible range 0..=2; value preserved"
            ),
        ));
    } else if master <= 0.0 {
        report.push(ValidationIssue::new(
            "master_legacy_nonpositive",
            "master",
            format!(
                "master = {master} is non-positive; legacy engine load coerces it to 1.0 but the stored value is preserved"
            ),
        ));
    }

    if let Some(mic) = mic_source {
        if mic.trim().is_empty() {
            report.push(ValidationIssue::new(
                "mic_source_empty",
                "mic_source",
                "microphone node name is empty; value preserved",
            ));
        }
    }

    for (index, pad) in pads.iter().enumerate() {
        let prefix = format!("pads[{index}]");
        if pad.name.trim().is_empty() {
            report.push(ValidationIssue::new(
                "pad_name_empty",
                format!("{prefix}.name"),
                "soundboard pad name is empty; value preserved",
            ));
        }
        if pad.path.trim().is_empty() {
            report.push(ValidationIssue::new(
                "pad_path_empty",
                format!("{prefix}.path"),
                "soundboard pad path is empty; value preserved",
            ));
        }
        check_range(
            report,
            &format!("{prefix}.volume"),
            "pad_volume_out_of_range",
            pad.volume,
            0.0,
            2.0,
        );
        if !pad.duration_s.is_finite() || pad.duration_s < 0.0 {
            report.push(ValidationIssue::new(
                "pad_duration_invalid",
                format!("{prefix}.duration_s"),
                format!(
                    "pad duration = {} is negative or non-finite; value preserved",
                    pad.duration_s
                ),
            ));
        }
    }

    check_range(
        report,
        "monitor.gain",
        "monitor_gain_out_of_range",
        monitor.gain,
        0.0,
        1.5,
    );
    check_range(
        report,
        "monitor.frequency",
        "monitor_frequency_out_of_range",
        monitor.frequency,
        20.0,
        20_000.0,
    );
    if let Some(device) = &monitor.device {
        if device.trim().is_empty() {
            report.push(ValidationIssue::new(
                "monitor_device_empty",
                "monitor.device",
                "monitor device node name is empty; value preserved",
            ));
        }
    }
}

fn check_range(
    report: &mut ValidationReport,
    path: &str,
    code: &str,
    value: f32,
    min: f32,
    max: f32,
) {
    if !value.is_finite() {
        report.push(ValidationIssue::new(
            code,
            path,
            format!("{path} is not finite; value preserved"),
        ));
    } else if value < min || value > max {
        report.push(ValidationIssue::new(
            code,
            path,
            format!(
                "{path} = {value} is outside documented compatible range {min}..={max}; value preserved"
            ),
        ));
    }
}
