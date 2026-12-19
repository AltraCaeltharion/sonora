//! Worker-thread lifecycle loop for the session runtime.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sonora_core::Mode;

use crate::commands::{AppCommand, CommandAck, CommandId, CommandOutcome};
use crate::dispatcher::{Coalescer, PendingCommand, SessionRuntime};
use crate::engine_adapter::EngineBackend;
use crate::error::AppError;
use crate::startup::{
    StartupFailure, StartupObserver, StartupStatus, StartupStatusCell, initialize_runtime,
};
use crate::state::StateSnapshot;

/// Configurable coalescing and persistence timing for a session.
#[derive(Debug, Clone, Copy)]
pub struct SessionOptions {
    /// Window during which repeated updates of the same control collapse to
    /// the last value.
    pub coalesce_window: Duration,
    /// Quiet period after the last state change before V1 persistence runs.
    pub persist_debounce: Duration,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            coalesce_window: Duration::from_millis(8),
            persist_debounce: Duration::from_millis(150),
        }
    }
}

/// Ownership bundle transferred from the caller to the session worker.
pub(crate) struct WorkerInit {
    pub config_path: PathBuf,
    pub backend: Box<dyn EngineBackend>,
    pub options: SessionOptions,
    pub observer: Option<Arc<dyn StartupObserver>>,
    pub shutdown_requested: Arc<AtomicBool>,
}

/// Messages accepted by the session worker thread.
pub(crate) enum SessionRequest {
    Command {
        id: CommandId,
        command: AppCommand,
    },
    Snapshot {
        reply: Sender<Result<StateSnapshot, AppError>>,
    },
    FlushPersistence {
        reply: Sender<Result<bool, AppError>>,
    },
    DryRunMigration {
        reply: Sender<Result<sonora_store::MigrationReport, AppError>>,
    },
    MigrateConfig {
        reply: Sender<Result<sonora_store::MigrationReport, AppError>>,
    },
    RestoreBackup {
        backup: std::path::PathBuf,
        reply: Sender<Result<sonora_store::RestoreOutcome, AppError>>,
    },
    Shutdown {
        reply: Option<Sender<Result<(), AppError>>>,
    },
}

pub(crate) fn spawn_worker(
    init: WorkerInit,
    requests: Receiver<SessionRequest>,
    acks: Sender<CommandAck>,
    startup_state: Arc<StartupStatusCell>,
) -> Result<JoinHandle<()>, AppError> {
    thread::Builder::new()
        .name("sonora-app-session".into())
        .spawn(move || {
            worker_loop(init, requests, acks, startup_state);
        })
        .map_err(|error| AppError::Worker(format!("failed to spawn session worker: {error}")))
}

fn worker_loop(
    init: WorkerInit,
    requests: Receiver<SessionRequest>,
    acks: Sender<CommandAck>,
    startup_state: Arc<StartupStatusCell>,
) {
    let WorkerInit {
        config_path,
        backend,
        options,
        observer,
        shutdown_requested,
    } = init;

    let startup = initialize_runtime(
        &config_path,
        backend,
        options.persist_debounce,
        observer.as_deref(),
        &shutdown_requested,
    );

    match startup {
        Ok((runtime, inspection)) => {
            startup_state.publish(StartupStatus::Ready(inspection));
            runtime_loop(runtime, options.coalesce_window, requests, acks);
        }
        Err(error) => {
            let status = StartupStatus::Failed(StartupFailure::new(error));
            let reason = status
                .failure()
                .map_or_else(|| "startup failed".to_owned(), StartupFailure::to_string);
            startup_state.publish(status);
            not_ready_loop(requests, acks, &reason);
        }
    }
}

fn not_ready_error(reason: &str) -> AppError {
    AppError::NotReady(format!("startup failed: {reason}"))
}

/// Reject queued requests after startup failed or was cancelled.
///
/// Commands submitted before readiness always receive an acknowledgement. The
/// loop remains alive until shutdown/disconnect so callers can observe the
/// failed status, drain acknowledgements and shut down cleanly.
fn not_ready_loop(requests: Receiver<SessionRequest>, acks: Sender<CommandAck>, reason: &str) {
    while let Ok(request) = requests.recv() {
        match request {
            SessionRequest::Command { id, .. } => {
                let _ = acks.send(CommandAck {
                    id,
                    outcome: CommandOutcome::Rejected(not_ready_error(reason)),
                    state_revision: 0,
                });
            }
            SessionRequest::Snapshot { reply } => {
                let _ = reply.send(Err(not_ready_error(reason)));
            }
            SessionRequest::FlushPersistence { reply } => {
                let _ = reply.send(Err(not_ready_error(reason)));
            }
            SessionRequest::DryRunMigration { reply } => {
                let _ = reply.send(Err(not_ready_error(reason)));
            }
            SessionRequest::MigrateConfig { reply } => {
                let _ = reply.send(Err(not_ready_error(reason)));
            }
            SessionRequest::RestoreBackup { reply, .. } => {
                let _ = reply.send(Err(not_ready_error(reason)));
            }
            SessionRequest::Shutdown { reply } => {
                if let Some(reply) = reply {
                    let _ = reply.send(Ok(()));
                }
                break;
            }
        }
    }
}

fn runtime_loop(
    mut runtime: SessionRuntime,
    coalesce_window: Duration,
    requests: Receiver<SessionRequest>,
    acks: Sender<CommandAck>,
) {
    let mut coalescer = Coalescer::new(coalesce_window);

    loop {
        let next_deadline = next_deadline(&coalescer, &runtime);
        let request = match next_deadline {
            Some(deadline) => {
                let timeout = deadline.saturating_duration_since(Instant::now());
                match requests.recv_timeout(timeout) {
                    Ok(request) => Some(request),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            None => match requests.recv() {
                Ok(request) => Some(request),
                Err(_) => break,
            },
        };

        if let Some(request) = request {
            match request {
                SessionRequest::Command { id, command } => {
                    if command.coalesce_key().is_some() {
                        let superseded =
                            coalescer.push(PendingCommand { id, command }, Instant::now());
                        if let Some(older) = superseded {
                            let _ = acks.send(CommandAck {
                                id: older.id,
                                outcome: CommandOutcome::Coalesced,
                                state_revision: runtime.state_revision,
                            });
                        }
                    } else {
                        flush_pending(&mut coalescer, &mut runtime, &acks);
                        let ack = runtime.execute_command(id, command, Instant::now());
                        let _ = acks.send(ack);
                    }
                }
                SessionRequest::Snapshot { reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = reply.send(Ok(runtime.snapshot()));
                }
                SessionRequest::FlushPersistence { reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = reply.send(runtime.persist_now(Instant::now()));
                }
                SessionRequest::DryRunMigration { reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = reply.send(runtime.dry_run_migration());
                }
                SessionRequest::MigrateConfig { reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = reply.send(runtime.migrate_config());
                }
                SessionRequest::RestoreBackup { backup, reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = reply.send(runtime.restore_backup(&backup));
                }
                SessionRequest::Shutdown { reply } => {
                    flush_pending(&mut coalescer, &mut runtime, &acks);
                    let _ = runtime.persist_now(Instant::now());
                    runtime.stop_backend();
                    if let Some(reply) = reply {
                        let _ = reply.send(Ok(()));
                    }
                    break;
                }
            }
        }

        let now = Instant::now();
        if coalescer.is_due(now) {
            flush_pending(&mut coalescer, &mut runtime, &acks);
        }
        if runtime
            .persist_deadline
            .is_some_and(|deadline| now >= deadline)
        {
            let _ = runtime.persist_now(now);
        }
    }
}

fn next_deadline(coalescer: &Coalescer, runtime: &SessionRuntime) -> Option<Instant> {
    match (coalescer.deadline(), runtime.persist_deadline) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn flush_pending(
    coalescer: &mut Coalescer,
    runtime: &mut SessionRuntime,
    acks: &Sender<CommandAck>,
) {
    if coalescer.is_empty() {
        return;
    }
    let pending = coalescer.drain();
    for PendingCommand { id, command } in pending {
        let ack = runtime.execute_command(id, command, Instant::now());
        let _ = acks.send(ack);
    }
}

/// Keep `Mode` re-exported through this module for command construction.
pub fn all_modes() -> [Mode; 4] {
    Mode::ALL
}
