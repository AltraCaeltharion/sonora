mod common;

use std::time::Duration;

use common::{FakeEngine, TempDir, v1_with_effect, wait_ready, write_v1};
use sonora_app::commands::{AppCommand, CommandOutcome};
use sonora_app::error::AppError;
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_app::validation::{
    apply_extra_param, clamp_band_freq, clamp_band_gain, clamp_band_q, clamp_effect_gain,
    clamp_ir_norm, clamp_limiter_release, clamp_limiter_threshold, clamp_master,
    clamp_monitor_frequency, clamp_monitor_gain, clamp_output_gain_db, clamp_pad_duration,
    clamp_pad_volume, clamp_preamp_db, clamp_stream_volume,
};
use sonora_core::{ExtraEffect, ExtraKind};

fn options() -> SessionOptions {
    SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_secs(5),
    }
}

fn assert_nonfinite_rejected(result: Result<f32, AppError>, expected_field: &str) {
    match result {
        Err(error) => {
            assert!(error.is_non_finite(), "expected NonFinite, got {error:?}");
            assert!(
                error.to_string().contains(expected_field),
                "message {:?} should mention {expected_field}",
                error.to_string()
            );
        }
        Ok(value) => panic!("non-finite value must be rejected, got {value}"),
    }
}

#[test]
fn unified_clamp_ranges_and_nonfinite_rejection() {
    // Master: 0..=2
    assert_eq!(clamp_master(-1.0).expect("clamp"), 0.0);
    assert_eq!(clamp_master(3.0).expect("clamp"), 2.0);
    assert_eq!(clamp_master(0.75).expect("clamp"), 0.75);

    // Shared dB range: -24..=24
    for clamp in [
        clamp_preamp_db as fn(f32) -> Result<f32, AppError>,
        clamp_output_gain_db,
        clamp_band_gain,
        clamp_effect_gain,
    ] {
        assert_eq!(clamp(-100.0).expect("clamp"), -24.0);
        assert_eq!(clamp(100.0).expect("clamp"), 24.0);
        assert_eq!(clamp(3.5).expect("clamp"), 3.5);
    }

    // Band frequency and Q
    assert_eq!(clamp_band_freq(1.0).expect("clamp"), 20.0);
    assert_eq!(clamp_band_freq(40_000.0).expect("clamp"), 20_000.0);
    assert_eq!(clamp_band_q(0.0).expect("clamp"), 0.1);
    assert_eq!(clamp_band_q(50.0).expect("clamp"), 18.0);

    // Limiter
    assert_eq!(clamp_limiter_threshold(-100.0).expect("clamp"), -24.0);
    assert_eq!(clamp_limiter_threshold(5.0).expect("clamp"), 0.0);
    assert_eq!(clamp_limiter_release(0.0).expect("clamp"), 10.0);
    assert_eq!(clamp_limiter_release(5_000.0).expect("clamp"), 1_000.0);

    // Monitor, pads, streams, IR normalization
    assert_eq!(clamp_monitor_gain(-1.0).expect("clamp"), 0.0);
    assert_eq!(clamp_monitor_gain(9.0).expect("clamp"), 2.0);
    assert_eq!(clamp_monitor_frequency(1.0).expect("clamp"), 20.0);
    assert_eq!(clamp_monitor_frequency(40_000.0).expect("clamp"), 20_000.0);
    assert_eq!(clamp_pad_volume(-2.0).expect("clamp"), 0.0);
    assert_eq!(clamp_pad_volume(5.0).expect("clamp"), 2.0);
    assert_eq!(clamp_pad_duration(-1.0).expect("clamp"), 0.0);
    assert_eq!(clamp_pad_duration(999_999.0).expect("clamp"), 86_400.0);
    assert_eq!(clamp_stream_volume(-1.0).expect("clamp"), 0.0);
    assert_eq!(clamp_stream_volume(5.0).expect("clamp"), 1.5);
    assert_eq!(clamp_ir_norm(-1.0).expect("clamp"), 0.0);
    assert_eq!(clamp_ir_norm(99.0).expect("clamp"), 4.0);

    let clamps: [fn(f32) -> Result<f32, AppError>; 13] = [
        clamp_master,
        clamp_preamp_db,
        clamp_band_freq,
        clamp_band_q,
        clamp_limiter_threshold,
        clamp_limiter_release,
        clamp_monitor_gain,
        clamp_monitor_frequency,
        clamp_pad_volume,
        clamp_stream_volume,
        clamp_ir_norm,
        clamp_output_gain_db,
        clamp_effect_gain,
    ];
    for clamp in clamps {
        assert_nonfinite_rejected(clamp(f32::NAN), "non-finite");
        assert_nonfinite_rejected(clamp(f32::INFINITY), "non-finite");
        assert_nonfinite_rejected(clamp(f32::NEG_INFINITY), "non-finite");
    }
    // Ensure field names are meaningful in error messages.
    assert_nonfinite_rejected(clamp_master(f32::NAN), "master");
    assert_nonfinite_rejected(clamp_band_freq(f32::INFINITY), "band.freq");
    assert_nonfinite_rejected(clamp_limiter_threshold(f32::NAN), "limiter.threshold_db");
}

#[test]
fn extra_effect_parameter_clamping_and_unknown_parameter_rejection() {
    let mut effect = ExtraEffect::new(1, ExtraKind::Compressor);

    apply_extra_param(&mut effect, "gain_db", 99.0).expect("gain");
    assert_eq!(effect.gain_db, 24.0);
    apply_extra_param(&mut effect, "threshold_db", -999.0).expect("threshold");
    assert_eq!(effect.threshold_db, -60.0);
    apply_extra_param(&mut effect, "ratio", 0.0).expect("ratio low");
    assert_eq!(effect.ratio, 1.0);
    apply_extra_param(&mut effect, "ratio", 100.0).expect("ratio high");
    assert_eq!(effect.ratio, 20.0);
    apply_extra_param(&mut effect, "attack_ms", 0.0).expect("attack");
    assert_eq!(effect.attack_ms, 0.1);
    apply_extra_param(&mut effect, "release_ms", 9_999.0).expect("release");
    assert_eq!(effect.release_ms, 2_000.0);
    apply_extra_param(&mut effect, "decay_s", 0.0).expect("decay");
    assert_eq!(effect.decay_s, 0.4);
    apply_extra_param(&mut effect, "room_size", 100.0).expect("room");
    assert_eq!(effect.room_size, 5.0);
    apply_extra_param(&mut effect, "mix", 5.0).expect("mix");
    assert_eq!(effect.mix, 1.0);
    apply_extra_param(&mut effect, "ir_norm", 50.0).expect("ir_norm");
    assert_eq!(effect.ir_norm, 4.0);

    let snapshot = effect.clone();
    let error = apply_extra_param(&mut effect, "ratio", f32::NAN).expect_err("NaN rejected");
    assert!(error.is_non_finite());
    assert_eq!(
        effect, snapshot,
        "failed parameter update leaves effect unchanged"
    );
    let error = apply_extra_param(&mut effect, "unknown", 1.0).expect_err("unknown rejected");
    assert!(matches!(error, AppError::InvalidCommand(_)));
    assert_eq!(effect, snapshot);
}

#[test]
fn session_rejects_nan_and_infinity_commands_without_state_change() {
    let dir = TempDir::new("nonfinite");
    let config_path = dir.config_path();
    write_v1(&config_path, &v1_with_effect());
    let (engine, _shared) = FakeEngine::new();
    let session = AppSession::open(config_path, Box::new(engine), options()).expect("open");
    wait_ready(&session);
    let baseline = session.snapshot().expect("baseline");
    assert_eq!(baseline.state_revision, 0);

    let bad_commands = vec![
        AppCommand::SetMaster { master: f32::NAN },
        AppCommand::SetEqBandGain {
            index: 0,
            gain_db: f32::INFINITY,
        },
        AppCommand::SetEqBandFreq {
            index: 0,
            freq: f32::NAN,
        },
        AppCommand::SetEqBandQ {
            index: 0,
            q: f32::NEG_INFINITY,
        },
        AppCommand::SetLimiterThreshold {
            threshold_db: f32::NAN,
        },
        AppCommand::SetLimiterRelease {
            release_ms: f32::INFINITY,
        },
        AppCommand::SetMonitorGain { gain: f32::NAN },
        AppCommand::SetMonitorFrequency {
            frequency: f32::INFINITY,
        },
        AppCommand::SetEffectGain {
            id: 1,
            gain_db: f32::NAN,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "ratio".into(),
            value: f32::INFINITY,
        },
        AppCommand::SetPadVolume {
            id: 7,
            volume: f32::NAN,
        },
        AppCommand::SetStreamVolume {
            stream_id: 42,
            volume: f32::NEG_INFINITY,
        },
        AppCommand::AddPad {
            id: 7,
            name: "Bad".into(),
            path: "/tmp/bad.wav".into(),
            volume: f32::NAN,
            duration_s: 1.0,
            slot: 0,
            hotkey: None,
        },
    ];
    for command in bad_commands {
        let ack = session.submit_and_wait(command).expect("submit");
        match ack.outcome {
            CommandOutcome::Rejected(error) => {
                assert!(error.is_non_finite(), "expected NonFinite, got {error:?}");
            }
            other => panic!("expected rejection, got {other:?}"),
        }
        assert_eq!(ack.state_revision, 0);
    }
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.state_revision, 0);
    assert_eq!(snap.master, baseline.master);
    assert!(snap.pads.is_empty());
    assert_eq!(snap.preset().bands[0], baseline.preset().bands[0]);
    assert_eq!(snap.preset().extras[0], baseline.preset().extras[0]);
    session.shutdown().expect("shutdown");
}

#[test]
fn session_clamps_finite_out_of_range_commands_before_commit_and_engine() {
    let dir = TempDir::new("clamp-commands");
    let config_path = dir.config_path();
    write_v1(&config_path, &v1_with_effect());
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path, Box::new(engine), options()).expect("open");
    wait_ready(&session);

    let commands = vec![
        AppCommand::SetMaster { master: 9.0 },
        AppCommand::SetEffectGain {
            id: 1,
            gain_db: 100.0,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "threshold_db".into(),
            value: -999.0,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "ratio".into(),
            value: 0.0,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "ir_norm".into(),
            value: 99.0,
        },
        AppCommand::SetEqBandGain {
            index: 0,
            gain_db: -100.0,
        },
        AppCommand::SetEqBandFreq {
            index: 0,
            freq: 5.0,
        },
        AppCommand::SetEqBandQ { index: 0, q: 100.0 },
        AppCommand::SetLimiterThreshold { threshold_db: 10.0 },
        AppCommand::SetLimiterRelease { release_ms: 5.0 },
        AppCommand::SetMonitorGain { gain: -1.0 },
        AppCommand::SetMonitorFrequency { frequency: 1.0e7 },
        AppCommand::AddPad {
            id: 7,
            name: "Clip".into(),
            path: "/tmp/clip.wav".into(),
            volume: -1.0,
            duration_s: -5.0,
            slot: 0,
            hotkey: None,
        },
        AppCommand::SetPadVolume { id: 7, volume: 5.0 },
        AppCommand::SetStreamVolume {
            stream_id: 42,
            volume: 5.0,
        },
    ];
    for command in commands {
        let ack = session.submit_and_wait(command).expect("submit");
        assert!(
            matches!(ack.outcome, CommandOutcome::Applied),
            "got {:?}",
            ack.outcome
        );
    }

    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.master, 2.0);
    let extra = &snap.preset().extras[0];
    assert_eq!(extra.gain_db, 24.0);
    assert_eq!(extra.threshold_db, -60.0);
    assert_eq!(extra.ratio, 1.0);
    assert_eq!(extra.ir_norm, 4.0);
    let band = &snap.preset().bands[0];
    assert_eq!(band.gain_db, -24.0);
    assert_eq!(band.freq, 20.0);
    assert_eq!(band.q, 18.0);
    assert_eq!(snap.preset().limiter.threshold_db, 0.0);
    assert_eq!(snap.preset().limiter.release_ms, 10.0);
    assert_eq!(snap.monitor.gain, 0.0);
    assert_eq!(snap.monitor.frequency, 20_000.0);
    assert_eq!(snap.pads[0].volume, 2.0);
    assert_eq!(snap.pads[0].duration_s, 0.0);
    let fake = shared.lock().expect("fake");
    assert_eq!(fake.last_master, Some(2.0));
    assert_eq!(fake.last_stream_volume, Some((42, 1.5)));
    drop(fake);
    session.shutdown().expect("shutdown");
}
