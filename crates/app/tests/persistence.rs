mod common;

use std::time::Duration;

use common::{
    FakeEngine, TempDir, base_v1_config, legacy_v0_fixture_bytes, read_bytes, wait_ready,
    write_bytes, write_v1,
};
use sonora_app::commands::AppCommand;
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_app::state::StoreStatus;
use sonora_store::{LoadedConfig, create_backup, load_config};

#[test]
fn v1_debounced_persistence_resets_window_and_writes_atomically() {
    let dir = TempDir::new("debounce-v1");
    let config_path = dir.config_path();
    let original = write_v1(&config_path, &base_v1_config());
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_millis(200),
    };
    let (engine, _shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options).expect("open");
    wait_ready(&session);

    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.6 })
        .expect("first change");
    let snap = session.snapshot().expect("snapshot");
    assert!(snap.dirty);
    assert_eq!(snap.persisted_revision, 0);
    assert_eq!(read_bytes(&config_path), original);

    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(
        read_bytes(&config_path),
        original,
        "not persisted before debounce"
    );

    // Second edit resets the trailing debounce deadline.
    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.7 })
        .expect("second change");
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        read_bytes(&config_path),
        original,
        "debounce window restarted after the last change"
    );
    assert!(session.snapshot().expect("snapshot").dirty);

    std::thread::sleep(Duration::from_millis(350));
    let settled = session.snapshot().expect("settled");
    assert!(!settled.dirty);
    assert_eq!(settled.state_revision, 2);
    assert_eq!(settled.persisted_revision, 2);
    assert_eq!(settled.persistence_error, None);
    let loaded = match load_config(&config_path).expect("load") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded.master, 0.7);
    assert_eq!(loaded.preset.preset.name, "Default");
    assert_eq!(
        dir.entries(),
        vec!["config.json".to_owned()],
        "atomic rename leaves no temp files or backups"
    );
    session.shutdown().expect("shutdown");
}

#[test]
fn missing_config_is_created_as_v1_only_after_first_edit_and_debounce() {
    let dir = TempDir::new("missing-create");
    let config_path = dir.config_path();
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_millis(60),
    };
    let (engine, _shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options).expect("open");
    wait_ready(&session);
    assert!(!config_path.exists());

    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.55 })
        .expect("edit");
    assert!(!config_path.exists(), "write still debounced");
    std::thread::sleep(Duration::from_millis(180));
    assert!(config_path.exists());
    let loaded = match load_config(&config_path).expect("load created file") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded.master, 0.55);
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::VersionedV1);
    assert!(!snap.dirty);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
    session.shutdown().expect("shutdown");
}

#[test]
fn v0_read_only_is_protected_from_commands_timers_and_shutdown() {
    let dir = TempDir::new("v0-protect");
    let config_path = dir.config_path();
    let original = legacy_v0_fixture_bytes();
    write_bytes(&config_path, &original);
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_millis(20),
    };
    let (engine, _shared) = FakeEngine::new();
    let session =
        AppSession::open(config_path.clone(), Box::new(engine), options).expect("open v0");
    wait_ready(&session);

    session
        .submit_and_wait(AppCommand::SetPresetName {
            name: "Edited In Memory".into(),
        })
        .expect("rename");
    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.3 })
        .expect("master");
    session
        .submit_and_wait(AppCommand::AddPad {
            id: 9,
            name: "Clip".into(),
            path: "/tmp/clip.wav".into(),
            volume: 1.0,
            duration_s: 0.5,
            slot: 0,
            hotkey: None,
        })
        .expect("pad");
    std::thread::sleep(Duration::from_millis(80));

    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::LegacyV0ReadOnly);
    assert!(!snap.dirty);
    assert_eq!(snap.master, 0.3);
    assert_eq!(snap.preset().name, "Edited In Memory");
    assert!(!session.flush_persistence().expect("flush"));
    assert_eq!(read_bytes(&config_path), original);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
    session.shutdown().expect("shutdown");
    assert_eq!(
        read_bytes(&config_path),
        original,
        "shutdown flush must not overwrite V0"
    );
}

#[test]
fn restore_v1_backup_reloads_state_with_restored_status() {
    let dir = TempDir::new("restore-v1");
    let config_path = dir.config_path();
    write_v1(&config_path, &base_v1_config());
    let options = SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_secs(5),
    };
    let (engine, _shared) = FakeEngine::new();
    let session = AppSession::open(config_path.clone(), Box::new(engine), options).expect("open");
    wait_ready(&session);

    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.45 })
        .expect("master 0.45");
    assert!(session.flush_persistence().expect("flush"));
    let backup = create_backup(&config_path).expect("create v1 backup");
    let backup_bytes = read_bytes(&backup.backup);

    session
        .submit_and_wait(AppCommand::SetMaster { master: 0.15 })
        .expect("master 0.15");
    assert!(session.flush_persistence().expect("flush"));
    let changed = match load_config(&config_path).expect("load changed") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(changed.master, 0.15);

    let outcome = session.restore_backup(&backup.backup).expect("restore");
    assert!(outcome.safety_backup.is_some());
    assert_eq!(read_bytes(&config_path), backup_bytes);
    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.store_status, StoreStatus::RestoredV1);
    assert_eq!(snap.master, 0.45);
    assert!(!snap.dirty);
    assert_eq!(snap.persisted_revision, snap.state_revision);
    session.shutdown().expect("shutdown");
}
