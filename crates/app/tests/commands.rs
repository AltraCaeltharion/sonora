mod common;

use std::time::Duration;

use common::{
    FakeEngine, TempDir, base_v1_config, read_bytes, v1_with_effect, wait_ready, write_v1,
};
use sonora_app::commands::{AppCommand, CommandAck, CommandOutcome};
use sonora_app::error::AppError;
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_core::{BandKind, Mode, ToneShape};
use sonora_store::{LoadedConfig, load_config};

fn fast_options() -> SessionOptions {
    SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_secs(5),
    }
}

fn assert_applied(ack: &CommandAck) {
    assert!(
        matches!(ack.outcome, CommandOutcome::Applied),
        "expected Applied, got {:?}",
        ack.outcome
    );
}

#[test]
fn command_ids_are_monotonic_and_revision_tracks_real_changes() {
    let dir = TempDir::new("ids-revisions");
    let (engine, shared) = FakeEngine::new();
    let session =
        AppSession::open(dir.config_path(), Box::new(engine), fast_options()).expect("open");
    wait_ready(&session);

    let ack = session
        .submit_and_wait(AppCommand::SetPresetName {
            name: "Live".into(),
        })
        .expect("rename");
    assert_eq!(ack.id.as_u64(), 1);
    assert_applied(&ack);
    assert_eq!(ack.state_revision, 1);

    // Same effective value: Applied but not a state change.
    let ack = session
        .submit_and_wait(AppCommand::SetMaster { master: 1.0 })
        .expect("same master");
    assert_eq!(ack.id.as_u64(), 2);
    assert_applied(&ack);
    assert_eq!(ack.state_revision, 1, "revision only increments on change");

    let ack = session
        .submit_and_wait(AppCommand::SetMaster { master: 0.5 })
        .expect("master");
    assert_eq!(ack.id.as_u64(), 3);
    assert_applied(&ack);
    assert_eq!(ack.state_revision, 2);

    let ack = session
        .submit_and_wait(AppCommand::SetEqBandGain {
            index: 99,
            gain_db: 1.0,
        })
        .expect("bad band");
    assert_eq!(ack.id.as_u64(), 4);
    assert!(matches!(
        ack.outcome,
        CommandOutcome::Rejected(AppError::IndexOutOfBounds { index: 99, .. })
    ));
    assert_eq!(ack.state_revision, 2);

    let ack = session
        .submit_and_wait(AppCommand::SetEqBandGain {
            index: 0,
            gain_db: 2.0,
        })
        .expect("band");
    assert_eq!(ack.id.as_u64(), 5);
    assert_applied(&ack);
    assert_eq!(ack.state_revision, 3);

    let ack = session
        .submit_and_wait(AppCommand::SetEffectGain {
            id: 999,
            gain_db: 1.0,
        })
        .expect("missing effect");
    assert_eq!(ack.id.as_u64(), 6);
    assert!(matches!(
        ack.outcome,
        CommandOutcome::Rejected(AppError::NotFound { kind: "effect", .. })
    ));
    assert_eq!(ack.state_revision, 3);

    // Backend failure is transactional: state and revision stay unchanged.
    shared.lock().expect("fake").fail_master = true;
    let ack = session
        .submit_and_wait(AppCommand::SetMaster { master: 0.25 })
        .expect("failing master");
    assert_eq!(ack.id.as_u64(), 7);
    assert!(matches!(
        ack.outcome,
        CommandOutcome::Rejected(AppError::Engine(_))
    ));
    assert_eq!(ack.state_revision, 3);
    shared.lock().expect("fake").fail_master = false;

    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.preset().name, "Live");
    assert_eq!(
        snap.master, 0.5,
        "failed backend command did not commit state"
    );
    assert_eq!(snap.preset().bands[0].gain_db, 2.0);
    assert_eq!(snap.state_revision, 3);
    session.shutdown().expect("shutdown");
}

#[test]
fn strongly_typed_commands_update_state_and_engine_adapter() {
    let dir = TempDir::new("all-commands");
    let config_path = dir.config_path();
    let config = v1_with_effect();
    write_v1(&config_path, &config);
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path, Box::new(engine), fast_options()).expect("open");
    wait_ready(&session);

    let commands = vec![
        AppCommand::SetPresetName {
            name: "Live Set".into(),
        },
        AppCommand::SetEffectGain {
            id: 1,
            gain_db: 5.0,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "ratio".into(),
            value: 4.0,
        },
        AppCommand::SetEffectParam {
            id: 1,
            name: "threshold_db".into(),
            value: -15.0,
        },
        AppCommand::SetEffectIr {
            id: 1,
            path: Some("/tmp/ir.wav".into()),
        },
        AppCommand::SetMonitorGain { gain: 0.75 },
        AppCommand::SetMonitorShape {
            shape: ToneShape::White,
        },
        AppCommand::SetMonitorFrequency { frequency: 880.0 },
        AppCommand::SetMaster { master: 0.9 },
        AppCommand::SetEqBandGain {
            index: 0,
            gain_db: 3.5,
        },
        AppCommand::SetEqBandFreq {
            index: 0,
            freq: 50.0,
        },
        AppCommand::SetEqBandQ { index: 0, q: 2.5 },
        AppCommand::SetEqBandEnabled {
            index: 0,
            enabled: false,
        },
        AppCommand::SetEqBandKind {
            index: 0,
            kind: BandKind::HighShelf,
        },
        AppCommand::SetLimiterEnabled { enabled: false },
        AppCommand::SetLimiterThreshold { threshold_db: -2.5 },
        AppCommand::SetLimiterRelease { release_ms: 250.0 },
        AppCommand::AddPad {
            id: 7,
            name: "Drum".into(),
            path: "/tmp/drum.wav".into(),
            volume: 1.2,
            duration_s: 2.0,
            slot: 2,
            hotkey: Some(" Ctrl+7 ".into()),
        },
        AppCommand::SetPadHotkey {
            id: 7,
            hotkey: Some("Ctrl+8".into()),
        },
        AppCommand::SetPadVolume { id: 7, volume: 0.5 },
        AppCommand::SetStreamVolume {
            stream_id: 42,
            volume: 0.9,
        },
        AppCommand::SetStreamMute {
            stream_id: 42,
            muted: true,
        },
        AppCommand::SelectMicSource {
            source: Some("alsa_input.1".into()),
        },
        AppCommand::SwitchMode {
            mode: Mode::Players,
        },
        AppCommand::RemovePad { id: 7 },
        AppCommand::SelectMicSource { source: None },
    ];
    let mut last_revision = 0;
    for command in commands {
        let ack = session.submit_and_wait(command).expect("submit command");
        assert_applied(&ack);
        assert!(ack.state_revision > last_revision);
        last_revision = ack.state_revision;
    }

    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.preset().name, "Live Set");
    let extra = &snap.preset().extras[0];
    assert_eq!(extra.gain_db, 5.0);
    assert_eq!(extra.ratio, 4.0);
    assert_eq!(extra.threshold_db, -15.0);
    assert_eq!(extra.ir.as_deref(), Some("/tmp/ir.wav"));
    assert_eq!(extra.ir_norm, 1.0);
    assert_eq!(snap.monitor.gain, 0.75);
    assert_eq!(snap.monitor.shape, ToneShape::White);
    assert_eq!(snap.monitor.frequency, 880.0);
    assert_eq!(snap.master, 0.9);
    let band = &snap.preset().bands[0];
    assert_eq!(band.gain_db, 3.5);
    assert_eq!(band.freq, 50.0);
    assert_eq!(band.q, 2.5);
    assert!(!band.enabled);
    assert_eq!(band.kind, BandKind::HighShelf);
    assert!(!snap.preset().limiter.enabled);
    assert_eq!(snap.preset().limiter.threshold_db, -2.5);
    assert_eq!(snap.preset().limiter.release_ms, 250.0);
    assert!(snap.pads.is_empty());
    assert_eq!(snap.active_mode, Mode::Players);
    assert_eq!(snap.workspace.active_mode, Mode::Players);
    assert_eq!(snap.mic_source, None);

    let fake = shared.lock().expect("fake");
    assert_eq!(fake.set_effect_ir_calls, 1);
    assert_eq!(fake.last_ir, Some((1, Some("/tmp/ir.wav".into()))));
    assert_eq!(fake.set_master_calls, 2, "startup sync + command");
    assert_eq!(fake.last_master, Some(0.9));
    assert_eq!(fake.set_pad_volume_calls, 1);
    assert_eq!(fake.last_pad_volume, Some((7, 0.5)));
    assert_eq!(fake.set_pad_hotkey_calls, 1);
    assert_eq!(fake.remove_pad_calls, 1);
    assert_eq!(fake.set_stream_volume_calls, 1);
    assert_eq!(fake.last_stream_volume, Some((42, 0.9)));
    assert_eq!(fake.set_stream_mute_calls, 1);
    assert_eq!(fake.last_stream_mute, Some((42, true)));
    assert_eq!(fake.set_mic_source_calls, 3, "startup + select + clear");
    assert_eq!(fake.last_mic_source, Some(None));
    assert_eq!(fake.last_monitor.as_ref().map(|m| m.gain), Some(0.75));
    assert!(fake.apply_preset_calls > 1);
    drop(fake);
    session.shutdown().expect("shutdown");
}

#[test]
fn burst_of_50_slider_updates_is_coalesced_last_value_wins() {
    let dir = TempDir::new("coalesce-50");
    let config_path = dir.config_path();
    let original = write_v1(&config_path, &base_v1_config());
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(30),
        persist_debounce: Duration::from_millis(300),
    };
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options).expect("open");
    wait_ready(&session);

    let ids: Vec<u64> = (0..50)
        .map(|step| {
            session
                .submit(AppCommand::SetEqBandGain {
                    index: 0,
                    gain_db: step as f32 * 0.1,
                })
                .expect("submit slider update")
                .as_u64()
        })
        .collect();
    let acks = session
        .collect_acks(50, Duration::from_secs(2))
        .expect("collect acks");
    let coalesced = acks
        .iter()
        .filter(|ack| matches!(ack.outcome, CommandOutcome::Coalesced))
        .count();
    let applied: Vec<&CommandAck> = acks
        .iter()
        .filter(|ack| matches!(ack.outcome, CommandOutcome::Applied))
        .collect();
    assert_eq!(
        coalesced, 49,
        "burst must collapse 50 updates into one apply"
    );
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].id.as_u64(), ids[49]);
    assert_eq!(applied[0].state_revision, 1);
    assert!(
        acks.iter()
            .filter(|ack| matches!(ack.outcome, CommandOutcome::Coalesced))
            .all(|ack| ack.state_revision == 0)
    );

    let immediate = session.snapshot().expect("snapshot");
    assert_eq!(immediate.preset().bands[0].gain_db, 4.9);
    assert_eq!(immediate.state_revision, 1);
    assert!(immediate.dirty, "debounced persistence pending");
    assert_eq!(
        shared.lock().expect("fake").apply_preset_calls,
        2,
        "startup sync + exactly one coalesced apply"
    );
    assert_eq!(
        read_bytes(&config_path),
        original,
        "persistence must wait for the debounce window"
    );

    std::thread::sleep(Duration::from_millis(480));
    let settled = session.snapshot().expect("settled snapshot");
    assert!(!settled.dirty);
    assert_eq!(settled.persisted_revision, 1);
    assert_eq!(settled.state_revision, 1);
    let loaded = match load_config(&config_path).expect("load persisted") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded.preset.preset.bands[0].gain_db, 4.9);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
    session.shutdown().expect("shutdown");
}

#[test]
fn coalescing_is_per_control_key_and_does_not_merge_distinct_sliders() {
    let dir = TempDir::new("coalesce-keys");
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(25),
        persist_debounce: Duration::from_secs(5),
    };
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(dir.config_path(), Box::new(engine), options).expect("open");
    wait_ready(&session);
    let baseline_apply = shared.lock().expect("fake").apply_preset_calls;
    let baseline_monitor = shared.lock().expect("fake").set_monitor_calls;

    for step in 0..5 {
        session
            .submit(AppCommand::SetMaster {
                master: 0.1 * step as f32,
            })
            .expect("master");
        session
            .submit(AppCommand::SetMonitorGain {
                gain: 0.1 * step as f32,
            })
            .expect("monitor");
    }
    let acks = session
        .collect_acks(10, Duration::from_secs(2))
        .expect("acks");
    let coalesced = acks
        .iter()
        .filter(|ack| matches!(ack.outcome, CommandOutcome::Coalesced))
        .count();
    let applied = acks
        .iter()
        .filter(|ack| matches!(ack.outcome, CommandOutcome::Applied))
        .count();
    assert_eq!(coalesced, 8);
    assert_eq!(applied, 2);
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.master, 0.4);
    assert_eq!(snap.monitor.gain, 0.4);
    assert_eq!(snap.state_revision, 2);
    assert_eq!(
        shared.lock().expect("fake").apply_preset_calls,
        baseline_apply
    );
    assert_eq!(
        shared.lock().expect("fake").set_monitor_calls,
        baseline_monitor + 1
    );
    session.shutdown().expect("shutdown");
}
