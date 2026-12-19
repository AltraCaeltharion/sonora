mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::{
    FakeEngine, PhaseGateObserver, TempDir, base_v1_config, read_bytes, wait_ready, write_bytes,
    write_v1,
};
use sonora_app::commands::{AppCommand, CommandAck, CommandOutcome};
use sonora_app::error::AppError;
use sonora_app::lifecycle::SessionOptions;
use sonora_app::session::AppSession;
use sonora_app::startup::{StartupPhase, StartupPhaseEvent, StartupStatus};
use sonora_app::state::StartupInspection;
use sonora_store::load_config;

fn options() -> SessionOptions {
    SessionOptions {
        coalesce_window: Duration::from_millis(2),
        persist_debounce: Duration::from_secs(5),
    }
}

fn assert_ack_for(acks: &[CommandAck], id: u64) -> &CommandAck {
    acks.iter()
        .find(|ack| ack.id.as_u64() == id)
        .unwrap_or_else(|| panic!("missing ack for command {id}: {acks:?}"))
}

#[test]
fn open_returns_while_worker_is_blocked_and_all_phases_run_on_worker() {
    let dir = TempDir::new("nonblocking-worker");
    let config_path = dir.config_path();
    let mut config = base_v1_config();
    config.master = 0.65;
    write_v1(&config_path, &config);

    let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::LoadConfig);
    let caller = thread::current().id();
    let (engine, shared) = FakeEngine::new();

    let open_started = Instant::now();
    let session =
        AppSession::open_with_observer(config_path, Box::new(engine), options(), gate.clone())
            .expect("open returns while startup is in progress");
    let open_elapsed = open_started.elapsed();
    assert!(
        open_elapsed < Duration::from_secs(1),
        "open blocked caller for {open_elapsed:?}"
    );

    // The worker is blocked on an observation barrier before load_config.
    let worker = entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker reached LoadConfig barrier");
    assert_ne!(worker, caller, "startup worker must not be caller thread");
    assert!(matches!(session.startup_status(), StartupStatus::Starting));
    assert_eq!(
        shared.lock().expect("state").start_calls,
        0,
        "backend cannot start while load phase is held"
    );

    // Non-blocking read plus explicit bounded wait behavior.
    let timed_out = session
        .wait_for_startup(Duration::from_millis(15))
        .expect_err("startup is still in progress");
    assert!(matches!(timed_out, AppError::Worker(_)));
    assert!(matches!(session.startup_status(), StartupStatus::Starting));

    release_tx.send(()).expect("release load phase");
    let inspection = wait_ready(&session);
    assert!(matches!(inspection, StartupInspection::VersionedV1));
    assert!(session.startup_status().is_ready());

    let events = gate.events();
    for phase in [
        StartupPhase::InspectConfig,
        StartupPhase::LoadConfig,
        StartupPhase::ValidateAndClamp,
        StartupPhase::StartBackend,
        StartupPhase::SyncEngine,
    ] {
        let started = events.iter().find(|(event_phase, event, _)| {
            *event_phase == phase && *event == StartupPhaseEvent::Started
        });
        let finished = events.iter().find(|(event_phase, event, _)| {
            *event_phase == phase && *event == StartupPhaseEvent::Finished
        });
        let started = started.unwrap_or_else(|| panic!("missing Started for {phase:?}"));
        let finished = finished.unwrap_or_else(|| panic!("missing Finished for {phase:?}"));
        assert_eq!(started.2, worker, "phase {phase:?} Started on wrong thread");
        assert_eq!(
            finished.2, worker,
            "phase {phase:?} Finished on wrong thread"
        );
    }
    assert!(events.iter().all(|(_, _, thread_id)| *thread_id == worker));

    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 1);
    assert_eq!(state.apply_preset_calls, 1);
    assert_eq!(state.set_master_calls, 1);
    assert_eq!(state.set_monitor_calls, 1);
    assert_eq!(state.set_mic_source_calls, 1);
    for method in [
        "start",
        "apply_preset",
        "set_master",
        "set_monitor",
        "select_mic_source",
    ] {
        let threads = state.threads_for(method);
        assert!(!threads.is_empty(), "expected {method} call");
        assert!(
            threads.iter().all(|thread_id| *thread_id == worker),
            "{method} ran off worker: {threads:?}"
        );
        assert!(!threads.contains(&caller), "{method} ran on caller thread");
    }
    assert!(
        state
            .all_threads()
            .iter()
            .all(|thread_id| *thread_id == worker)
    );
    drop(state);

    session.shutdown().expect("shutdown");
    let state = shared.lock().expect("state");
    assert_eq!(state.stop_calls, 1);
    assert_eq!(state.threads_for("stop"), vec![worker]);
    assert!(!state.running);
    assert!(
        state
            .all_threads()
            .iter()
            .all(|thread_id| *thread_id == worker)
    );
}

#[test]
fn commands_before_ready_wait_then_ack_and_execute_on_worker() {
    let dir = TempDir::new("cmd-before-ready");
    let config_path = dir.config_path();
    write_v1(&config_path, &base_v1_config());

    let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::SyncEngine);
    let caller = thread::current().id();
    let (engine, shared) = FakeEngine::new();
    let session =
        AppSession::open_with_observer(config_path, Box::new(engine), options(), gate.clone())
            .expect("open");

    let worker = entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker reached SyncEngine barrier");
    assert_ne!(worker, caller);
    assert!(matches!(session.startup_status(), StartupStatus::Starting));

    assert_eq!(shared.lock().expect("state").start_calls, 1);
    assert_eq!(
        shared.lock().expect("state").apply_preset_calls,
        0,
        "sync has not run yet"
    );
    assert_eq!(shared.lock().expect("state").set_master_calls, 0);

    let id1 = session
        .submit(AppCommand::SetMaster { master: 0.25 })
        .expect("submit master before ready")
        .as_u64();
    let id2 = session
        .submit(AppCommand::SetPresetName {
            name: "Queued".into(),
        })
        .expect("submit rename before ready")
        .as_u64();
    assert_eq!((id1, id2), (1, 2));
    assert!(session.try_recv_ack().is_none());
    assert_eq!(
        shared.lock().expect("state").set_master_calls,
        0,
        "queued command must not touch engine before Ready"
    );

    release_tx.send(()).expect("release sync phase");
    let acks = session
        .collect_acks(2, Duration::from_secs(2))
        .expect("acks");
    assert!(matches!(
        assert_ack_for(&acks, id1).outcome,
        CommandOutcome::Applied
    ));
    assert!(matches!(
        assert_ack_for(&acks, id2).outcome,
        CommandOutcome::Applied
    ));
    assert!(session.startup_status().is_ready());

    let snap = session.snapshot().expect("snapshot");
    assert_eq!(snap.master, 0.25);
    assert_eq!(snap.preset().name, "Queued");
    assert_eq!(snap.state_revision, 2);

    let state = shared.lock().expect("state");
    let master_threads = state.threads_for("set_master");
    assert_eq!(master_threads.len(), 2, "startup sync + command");
    assert!(master_threads.iter().all(|thread_id| *thread_id == worker));
    let preset_threads = state.threads_for("apply_preset");
    assert_eq!(preset_threads.len(), 2, "startup sync + command");
    assert!(preset_threads.iter().all(|thread_id| *thread_id == worker));
    assert!(
        state
            .all_threads()
            .iter()
            .all(|thread_id| *thread_id == worker)
    );
    drop(state);

    session.shutdown().expect("shutdown");
    let state = shared.lock().expect("state");
    assert_eq!(state.stop_calls, 1);
    assert!(!state.running);
    assert_eq!(state.threads_for("stop"), vec![worker]);
}

#[test]
fn command_before_failed_startup_is_rejected_with_ack_and_reason() {
    let dir = TempDir::new("cmd-failed-startup");
    let config_path = dir.config_path();
    let original = b"{ broken json".to_vec();
    write_bytes(&config_path, &original);

    let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::InspectConfig);
    let (engine, shared) = FakeEngine::new();
    let session =
        AppSession::open_with_observer(config_path.clone(), Box::new(engine), options(), gate)
            .expect("open");

    let worker = entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker reached InspectConfig barrier");
    assert_ne!(worker, thread::current().id());
    let id1 = session
        .submit(AppCommand::SetMaster { master: 0.4 })
        .expect("submit before startup failure")
        .as_u64();
    assert!(session.try_recv_ack().is_none());

    release_tx.send(()).expect("release inspect phase");
    let status = session
        .wait_for_startup(Duration::from_secs(2))
        .expect("startup result");
    match status {
        StartupStatus::Failed(failure) => {
            assert!(matches!(failure.error(), AppError::Store(_)));
            assert!(failure.message().contains("invalid JSON"));
        }
        other => panic!("expected Failed, got {other:?}"),
    }

    let acks = session
        .collect_acks(1, Duration::from_secs(2))
        .expect("ack");
    let ack = assert_ack_for(&acks, id1);
    match &ack.outcome {
        CommandOutcome::Rejected(AppError::NotReady(message)) => {
            assert!(
                message.contains("startup failed") && message.contains("invalid JSON"),
                "unclear rejection reason: {message}"
            );
        }
        other => panic!("expected Rejected(NotReady), got {other:?}"),
    }
    assert_eq!(ack.state_revision, 0);

    // The worker stays alive in a rejecting state until shutdown.
    let id2 = session
        .submit(AppCommand::SetMaster { master: 0.1 })
        .expect("submit after startup failure")
        .as_u64();
    let acks = session
        .collect_acks(1, Duration::from_secs(2))
        .expect("ack2");
    assert!(matches!(
        assert_ack_for(&acks, id2).outcome,
        CommandOutcome::Rejected(AppError::NotReady(_))
    ));
    assert!(matches!(session.snapshot(), Err(AppError::NotReady(_))));

    let state = shared.lock().expect("state");
    assert_eq!(
        state.start_calls, 0,
        "backend must not start on failed config"
    );
    assert_eq!(state.stop_calls, 0);
    assert!(!state.running);
    let threads = state.all_threads();
    assert!(
        threads.is_empty(),
        "no engine operation should touch failed startup: {threads:?}"
    );
    drop(state);
    assert_eq!(read_bytes(&config_path), original);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);

    session.shutdown().expect("shutdown failed session");
    assert_eq!(shared.lock().expect("state").start_calls, 0);
    assert_eq!(shared.lock().expect("state").stop_calls, 0);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);
}

#[test]
fn shutdown_nonblocking_during_startup_cancels_before_backend_start() {
    let dir = TempDir::new("shutdown-starting");
    let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::StartBackend);
    let (engine, shared) = FakeEngine::new();
    let session =
        AppSession::open_with_observer(dir.config_path(), Box::new(engine), options(), gate)
            .expect("open");

    let worker = entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker reached StartBackend barrier");
    assert_eq!(shared.lock().expect("state").start_calls, 0);

    let handle = session.shutdown_nonblocking();
    assert!(!handle.is_finished(), "worker is still held at barrier");
    release_tx.send(()).expect("release start phase");
    handle.join().expect("worker joined after shutdown");

    let state = shared.lock().expect("state");
    assert_eq!(
        state.start_calls, 0,
        "cancelled startup must not start backend"
    );
    assert_eq!(state.stop_calls, 0);
    assert!(!state.running);
    assert_ne!(worker, thread::current().id());
    assert!(state.all_threads().is_empty());
}

#[test]
fn shutdown_during_startup_with_live_backend_stops_it_once_on_worker() {
    let dir = TempDir::new("shutdown-during-sync");
    let config_path = dir.config_path();
    write_v1(&config_path, &base_v1_config());
    let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::SyncEngine);
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open_with_observer(config_path, Box::new(engine), options(), gate)
        .expect("open");

    let worker = entered_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("worker reached SyncEngine barrier");
    assert_eq!(shared.lock().expect("state").start_calls, 1);
    assert!(shared.lock().expect("state").running);

    let handle = session.shutdown_nonblocking();
    release_tx.send(()).expect("release sync phase");
    handle.join().expect("worker joined");

    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 1);
    assert_eq!(state.stop_calls, 1);
    assert!(
        !state.running,
        "backend must not remain alive after shutdown"
    );
    assert_eq!(state.threads_for("start"), vec![worker]);
    assert_eq!(state.threads_for("stop"), vec![worker]);
    assert!(
        state
            .all_threads()
            .iter()
            .all(|thread_id| *thread_id == worker)
    );
}

#[test]
fn shutdown_nonblocking_when_ready_joins_cleanly() {
    let dir = TempDir::new("shutdown-ready-nonblocking");
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(dir.config_path(), Box::new(engine), options()).expect("open");
    wait_ready(&session);
    let handle = session.shutdown_nonblocking();
    handle.join().expect("join");
    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 1);
    assert_eq!(state.stop_calls, 1);
    assert!(!state.running);
}

#[test]
fn shutdown_flushes_pending_coalesced_commands_and_persistence() {
    let dir = TempDir::new("shutdown-pending");
    let config_path = dir.config_path();
    write_v1(&config_path, &base_v1_config());
    let (engine, shared) = FakeEngine::new();
    let session = AppSession::open(
        config_path.clone(),
        Box::new(engine),
        SessionOptions {
            coalesce_window: Duration::from_millis(100),
            persist_debounce: Duration::from_secs(5),
        },
    )
    .expect("open");
    wait_ready(&session);
    let worker = shared.lock().expect("state").threads_for("start")[0];

    session
        .submit(AppCommand::SetMaster { master: 0.35 })
        .expect("queue coalescable command");
    // No snapshot/sleep here: shutdown must flush both the pending command and
    // the dirty persistence without relying on debounce timers.
    session.shutdown().expect("shutdown");

    let loaded = match load_config(&config_path).expect("load flushed config") {
        sonora_store::LoadedConfig::V1(config) => config,
        other => panic!("expected V1, got {other:?}"),
    };
    assert_eq!(loaded.master, 0.35);
    assert_eq!(dir.entries(), vec!["config.json".to_owned()]);

    let state = shared.lock().expect("state");
    assert_eq!(state.start_calls, 1);
    assert_eq!(state.stop_calls, 1);
    assert!(!state.running);
    let master_threads = state.threads_for("set_master");
    assert_eq!(master_threads.len(), 2, "startup sync + flushed command");
    assert!(master_threads.iter().all(|thread_id| *thread_id == worker));
    assert!(
        state
            .all_threads()
            .iter()
            .all(|thread_id| *thread_id == worker)
    );
}

#[test]
fn concurrent_shutdown_or_drop_during_startup_never_leaves_live_backend() {
    let caller = thread::current().id();
    for iteration in 0..8 {
        let dir = TempDir::new(&format!("race-startup-{iteration}"));
        let (gate, entered_rx, release_tx) = PhaseGateObserver::new(StartupPhase::StartBackend);
        let (engine, shared) = FakeEngine::new();
        let session =
            AppSession::open_with_observer(dir.config_path(), Box::new(engine), options(), gate)
                .expect("open");

        let worker = entered_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("worker reached StartBackend barrier");
        assert_ne!(worker, caller);

        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let shutdown_thread = thread::spawn(move || {
            ready_tx.send(()).expect("signal ready");
            if iteration % 2 == 0 {
                session.shutdown().expect("shutdown");
            } else {
                drop(session);
            }
        });
        ready_rx.recv().expect("shutdown/drop thread ready");
        // Race the release of the startup barrier against the shutdown/drop.
        release_tx.send(()).expect("release start phase");
        shutdown_thread.join().expect("shutdown/drop thread joined");

        let state = shared.lock().expect("state");
        assert!(
            !state.running,
            "iteration {iteration}: backend still running"
        );
        assert!(state.start_calls <= 1);
        assert_eq!(
            state.stop_calls, state.start_calls,
            "iteration {iteration}: started backend must be stopped exactly once"
        );
        assert!(
            state
                .all_threads()
                .iter()
                .all(|thread_id| *thread_id == worker),
            "iteration {iteration}: engine touched off worker thread"
        );
        assert!(!state.all_threads().contains(&caller));
    }
}
