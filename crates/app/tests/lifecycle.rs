mod common;

use std::time::{Duration, Instant};

use common::{FakeEngine, TempDir, base_v1_config, wait_ready, write_v1};
use sonora_app::commands::{AppCommand, CommandOutcome};
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_store::{LoadedConfig, load_config};

#[test]
fn shutdown_joins_worker_promptly_and_stops_engine_once() {
    let dir = TempDir::new("shutdown-join");
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(
        dir.config_path(),
        Box::new(engine),
        SessionOptions {
            coalesce_window: Duration::from_millis(2),
            persist_debounce: Duration::from_secs(5),
        },
    )
    .expect("open");
    wait_ready(&session);

    let ack = session
        .submit_and_wait(AppCommand::SetPresetName {
            name: "Shutdown".into(),
        })
        .expect("command");
    assert!(matches!(ack.outcome, CommandOutcome::Applied));

    let start = Instant::now();
    session.shutdown().expect("clean shutdown");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "shutdown took {elapsed:?}"
    );
    let fake = shared.lock().expect("fake");
    assert_eq!(fake.start_calls, 1);
    assert_eq!(fake.stop_calls, 1);
    assert!(!fake.running);
}

#[test]
fn drop_joins_worker_and_flushes_pending_coalesced_state() {
    let dir = TempDir::new("drop-join");
    let config_path = dir.config_path();
    write_v1(&config_path, &base_v1_config());

    let start = Instant::now();
    {
        let (engine, shared) = FakeEngine::new();
        let session = AppSession::open(
            config_path.clone(),
            Box::new(engine),
            SessionOptions {
                coalesce_window: Duration::from_millis(25),
                persist_debounce: Duration::from_secs(10),
            },
        )
        .expect("open");
        wait_ready(&session);
        // Pending in the coalescing window when the handle is dropped.
        session
            .submit(AppCommand::SetMaster { master: 0.55 })
            .expect("submit");
        let fake = shared.lock().expect("fake");
        assert_eq!(fake.start_calls, 1);
        drop(fake);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "drop join took {elapsed:?}"
    );

    let loaded = match load_config(&config_path).expect("load flushed config") {
        LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded.master, 0.55, "shutdown flush applies pending state");
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
}

#[test]
fn drop_of_idle_session_returns_promptly() {
    let dir = TempDir::new("idle-drop");
    let start = Instant::now();
    {
        let (engine, _shared) = FakeEngine::new();
        let session = AppSession::open(
            dir.config_path(),
            Box::new(engine),
            SessionOptions::default(),
        )
        .expect("open");
        assert_eq!(
            wait_ready(&session),
            sonora_app::state::StartupInspection::Missing
        );
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "idle drop took {elapsed:?}"
    );
    assert!(!dir.config_path().exists());
}
