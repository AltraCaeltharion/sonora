mod common;

use std::time::Duration;

use common::{
    FakeEngine, RecordingObserver, TempDir, base_v1_config, legacy_v0_fixture_bytes, read_bytes,
    wait_ready, write_bytes, write_v1,
};
use sonora_app::commands::{AppCommand, CommandOutcome};
use sonora_app::error::AppError;
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_app::startup::StartupStatus;
use sonora_app::state::{StartupInspection, StoreStatus};
use sonora_store::{ConfigFormat, LoadedConfig, load_config};

fn options() -> SessionOptions {
    SessionOptions {
        coalesce_window: Duration::from_millis(5),
        persist_debounce: Duration::from_millis(30),
    }
}

#[test]
fn missing_config_starts_fresh_without_writing_defaults() {
    let dir = TempDir::new("missing");
    let config_path = dir.config_path();
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open missing session");
    assert!(session.startup_status().is_starting() || session.startup_status().is_ready());

    assert!(matches!(wait_ready(&session), StartupInspection::Missing));
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::Missing);
    assert_eq!(snap.state_revision, 0);
    assert_eq!(snap.master, 1.0);
    assert_eq!(snap.preset().name, "Default");
    assert_eq!(snap.active_mode, snap.workspace.active_mode);
    assert!(snap.engine_status.running);
    assert!(snap.validation.is_clean());
    assert!(!config_path.exists(), "startup must not write defaults");

    session.shutdown().expect("shutdown");
    assert_eq!(shared.lock().expect("state").start_calls, 1);
    assert_eq!(shared.lock().expect("state").stop_calls, 1);
    assert!(
        !config_path.exists(),
        "clean session with no edits must not write"
    );
}

#[test]
fn legacy_v0_loads_read_only_and_is_never_auto_migrated() {
    let dir = TempDir::new("legacy-v0");
    let config_path = dir.config_path();
    let original = legacy_v0_fixture_bytes();
    write_bytes(&config_path, &original);

    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open v0 session");
    wait_ready(&session);

    match session.startup_status() {
        StartupStatus::Ready(StartupInspection::LegacyV0ReadOnly {
            warnings,
            unknown_fields,
        }) => {
            assert!(
                warnings.is_empty(),
                "minimal fixture is warning-free: {warnings:?}"
            );
            assert!(unknown_fields.is_empty());
        }
        other => panic!("expected LegacyV0ReadOnly startup, got {other:?}"),
    }
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::LegacyV0ReadOnly);
    assert_eq!(snap.preset().name, "Default");
    assert_eq!(snap.master, 1.0);
    assert_eq!(
        read_bytes(&config_path),
        original,
        "load must not touch V0 file"
    );
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);

    // Editing in memory must not overwrite or migrate the legacy file.
    let ack = session
        .submit_and_wait(AppCommand::SetMaster { master: 0.4 })
        .expect("set master");
    assert!(matches!(ack.outcome, CommandOutcome::Applied));
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.master, 0.4);
    assert_eq!(snap.store_status, StoreStatus::LegacyV0ReadOnly);
    assert!(
        !snap.dirty,
        "V0 read-only state must not schedule persistence"
    );

    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(
        read_bytes(&config_path),
        original,
        "V0 file must stay byte-identical"
    );
    assert_eq!(
        dir.entries(),
        vec!["config.json".to_owned()],
        "no backups/temp files"
    );
    let flushed = session.flush_persistence().expect("flush");
    assert!(!flushed);
    assert_eq!(read_bytes(&config_path), original);
    session.shutdown().expect("shutdown");
    assert_eq!(shared.lock().expect("state").stop_calls, 1);
}

#[test]
fn valid_v1_loads_into_state_without_rewriting() {
    let dir = TempDir::new("valid-v1");
    let config_path = dir.config_path();
    let mut config = base_v1_config();
    config.preset.preset.name = "Studio".into();
    config.master = 0.65;
    config.mic_source = Some("alsa_input.usb".into());
    config.monitor.gain = 0.35;
    let bytes = write_v1(&config_path, &config);

    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open v1 session");
    assert!(matches!(
        wait_ready(&session),
        StartupInspection::VersionedV1
    ));
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::VersionedV1);
    assert_eq!(snap.preset().name, "Studio");
    assert_eq!(snap.master, 0.65);
    assert_eq!(snap.mic_source.as_deref(), Some("alsa_input.usb"));
    assert_eq!(snap.monitor.gain, 0.35);
    assert!(snap.validation.is_clean());
    assert_eq!(read_bytes(&config_path), bytes);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);

    // Startup sync pushes loaded state to the engine.
    let state = shared.lock().expect("state");
    assert_eq!(state.apply_preset_calls, 1);
    assert_eq!(
        state.last_preset.as_ref().map(|p| p.name.as_str()),
        Some("Studio")
    );
    assert_eq!(state.last_master, Some(0.65));
    assert_eq!(state.set_mic_source_calls, 1);
    assert_eq!(state.set_monitor_calls, 1);
    drop(state);
    session.shutdown().expect("shutdown");
}

#[test]
fn valid_v1_with_warnings_preserves_report_and_clamps_runtime_state() {
    let dir = TempDir::new("v1-warnings");
    let config_path = dir.config_path();
    let mut config = base_v1_config();
    config.master = 3.5; // out of documented range, accepted by store with warning
    config.monitor.gain = 5.0;
    config.preset.preset.bands[0].freq = 5.0;
    let bytes = write_v1(&config_path, &config);

    let (engine, _shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open warning session");
    let startup = wait_ready(&session);
    match startup {
        StartupInspection::ValidWithWarnings {
            format, warnings, ..
        } => {
            assert_eq!(format, ConfigFormat::V1);
            assert!(!warnings.is_empty(), "expected value warnings");
        }
        other => panic!("expected ValidWithWarnings, got {other:?}"),
    }
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::VersionedV1);
    assert!(snap.validation.has_warnings());
    assert_eq!(snap.master, 2.0, "runtime state is clamped");
    assert_eq!(snap.monitor.gain, 2.0);
    assert_eq!(snap.preset().bands[0].freq, 20.0);
    assert_eq!(
        read_bytes(&config_path),
        bytes,
        "load does not rewrite warnings"
    );
    session.shutdown().expect("shutdown");
}

#[test]
fn corrupt_config_reports_failed_startup_without_starting_backend() {
    let dir = TempDir::new("corrupt");
    let config_path = dir.config_path();
    let original = b"{ this is not valid json".to_vec();
    write_bytes(&config_path, &original);

    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open returns a handle before startup completes");
    let status = session
        .wait_for_startup(Duration::from_secs(2))
        .expect("receive startup result");
    match status {
        StartupStatus::Failed(failure) => match failure.error() {
            AppError::Store(error) => {
                let text = error.to_string();
                assert!(
                    text.contains("invalid JSON"),
                    "unexpected store error: {text}"
                );
            }
            other => panic!("expected store failure, got {other:?}"),
        },
        other => panic!("expected Failed startup, got {other:?}"),
    }
    assert!(matches!(session.startup_status(), StartupStatus::Failed(_)));
    assert!(matches!(session.snapshot(), Err(AppError::NotReady(_))));
    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 0);
    assert_eq!(state.stop_calls, 0);
    drop(state);
    assert_eq!(read_bytes(&config_path), original);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
    session.shutdown().expect("shutdown failed session");
}

#[test]
fn unsupported_schema_version_and_empty_file_fail_startup() {
    let dir = TempDir::new("bad-version");
    let config_path = dir.config_path();
    let original = br#"{"schema_version":2}"#.to_vec();
    write_bytes(&config_path, &original);
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options())
        .expect("open returns handle");
    let status = session
        .wait_for_startup(Duration::from_secs(2))
        .expect("startup result");
    match status {
        StartupStatus::Failed(failure) => {
            assert!(
                matches!(failure.error(), AppError::Store(_)),
                "got {failure:?}"
            );
        }
        other => panic!("expected Failed startup, got {other:?}"),
    }
    assert_eq!(shared.lock().expect("state").start_calls, 0);
    assert_eq!(read_bytes(&config_path), original);
    session.shutdown().expect("shutdown");

    let dir2 = TempDir::new("empty");
    let path2 = dir2.config_path();
    let empty = b"   \n".to_vec();
    write_bytes(&path2, &empty);
    let (engine2, shared2) = FakeEngine::new();
    let session2 =
        AppSession::open(path2.clone(), Box::new(engine2), options()).expect("open returns handle");
    match session2
        .wait_for_startup(Duration::from_secs(2))
        .expect("startup result")
    {
        StartupStatus::Failed(failure) => {
            assert!(
                matches!(failure.error(), AppError::Store(_)),
                "got {failure:?}"
            );
        }
        other => panic!("expected Failed startup, got {other:?}"),
    }
    assert_eq!(shared2.lock().expect("state").start_calls, 0);
    assert_eq!(read_bytes(&path2), empty);
    session2.shutdown().expect("shutdown");
}

#[test]
fn engine_start_failure_reports_failed_startup_and_stops_backend_once() {
    let dir = TempDir::new("start-fail");
    let (engine, shared) = FakeEngine::new();
    shared.lock().expect("state").fail_start = true;
    let observer = std::sync::Arc::new(RecordingObserver::new());
    let session = AppSession::open_with_observer(
        dir.config_path(),
        Box::new(engine),
        options(),
        observer.clone(),
    )
    .expect("open returns handle");
    let status = session
        .wait_for_startup(Duration::from_secs(2))
        .expect("startup result");
    match status {
        StartupStatus::Failed(failure) => {
            assert!(matches!(failure.error(), AppError::Engine(_)));
            assert!(failure.message().contains("fake start failure"));
        }
        other => panic!("expected Failed startup, got {other:?}"),
    }
    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 1);
    assert_eq!(state.stop_calls, 1, "failed start stops backend once");
    assert!(!state.running);
    let start_threads = state.threads_for("start");
    let stop_threads = state.threads_for("stop");
    drop(state);
    assert_eq!(start_threads.len(), 1);
    assert_eq!(stop_threads.len(), 1);
    assert_ne!(start_threads[0], std::thread::current().id());
    assert_eq!(start_threads, stop_threads, "start/stop on same worker");
    session.shutdown().expect("shutdown");
    assert_eq!(shared.lock().expect("state").stop_calls, 1);
}

#[test]
fn explicit_migration_and_restore_sync_session_state() {
    let dir = TempDir::new("migrate");
    let config_path = dir.config_path();
    let original_v0 = legacy_v0_fixture_bytes();
    write_bytes(&config_path, &original_v0);
    let (engine, shared) = FakeEngine::new();
    let session =
        AppSession::open(config_path.clone(), Box::new(engine), options()).expect("open v0");
    wait_ready(&session);

    let dry = session.dry_run_migration().expect("dry run");
    assert_eq!(
        dry.action,
        sonora_store::MigrationAction::WouldMigrateV0ToV1
    );
    assert!(!dry.written);
    assert!(dry.backup.is_none());
    assert_eq!(
        read_bytes(&config_path),
        original_v0,
        "dry run writes nothing"
    );
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);

    let report = session.migrate_config().expect("migrate");
    assert_eq!(report.action, sonora_store::MigrationAction::MigratedV0ToV1);
    assert!(report.written);
    let backup = report.backup.clone().expect("backup record");
    assert_eq!(
        read_bytes(&backup.backup),
        original_v0,
        "backup is byte-identical"
    );
    let loaded = load_config(&config_path).expect("load migrated file");
    assert!(matches!(loaded, LoadedConfig::V1(_)), "file is now V1");

    let snap = session.snapshot().expect("snapshot after migrate");
    assert_eq!(snap.store_status, StoreStatus::MigratedToV1);
    assert_eq!(snap.persisted_revision, snap.state_revision);
    assert!(!snap.dirty);
    // Idempotent second migration does not write again.
    let again = session.migrate_config().expect("migrate again");
    assert_eq!(again.action, sonora_store::MigrationAction::AlreadyV1);
    assert!(!again.written);

    // Edit + debounced persist, then explicitly restore the original V0 backup.
    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.25 })
        .expect("set master");
    assert!(session.flush_persistence().expect("flush"));
    let loaded_v1 = match load_config(&config_path).expect("load v1") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded_v1.master, 0.25);

    let outcome = session.restore_backup(&backup.backup).expect("restore");
    assert_eq!(outcome.backup, backup.backup);
    assert_eq!(
        read_bytes(&config_path),
        original_v0,
        "restored bytes match V0 backup"
    );
    let snap = session.snapshot().expect("snapshot after restore");
    assert_eq!(snap.store_status, StoreStatus::RestoredLegacyV0ReadOnly);
    assert_eq!(snap.master, 1.0, "state reloaded from restored backup");
    assert!(!snap.dirty);
    session.shutdown().expect("shutdown");
    assert_eq!(shared.lock().expect("state").stop_calls, 1);
}
