//! Caller-facing session handle. All startup, disk and engine work runs on
//! the dedicated worker thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sonora_store::{LoadedConfig, MigrationReport, RestoreOutcome};

use crate::commands::{AppCommand, CommandAck, CommandId};
use crate::engine_adapter::EngineBackend;
use crate::error::AppError;
use crate::lifecycle::{SessionOptions, SessionRequest, WorkerInit, spawn_worker};
use crate::startup::{StartupFailure, StartupObserver, StartupStatus, StartupStatusCell};
use crate::state::{StartupInspection, StateSnapshot};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Handle used by the UI/controller thread.
///
/// Opening a session creates channels and spawns one dedicated worker thread;
/// the caller never runs `inspect_config`, `load_config`, validation, backend
/// `start`, or engine sync. Startup status is available without blocking and
/// can be awaited explicitly by non-UI callers.
pub struct AppSession {
    tx: Sender<SessionRequest>,
    ack_rx: Receiver<CommandAck>,
    next_id: AtomicU64,
    join: Option<JoinHandle<()>>,
    startup_state: Arc<StartupStatusCell>,
    shutdown_requested: Arc<AtomicBool>,
    closed: Mutex<bool>,
}

impl AppSession {
    /// Spawn the session worker and return immediately with startup in
    /// progress. No disk or backend operation runs on the caller thread.
    pub fn open(
        config_path: impl Into<PathBuf>,
        backend: Box<dyn EngineBackend>,
        options: SessionOptions,
    ) -> Result<Self, AppError> {
        Self::open_internal(config_path.into(), backend, options, None)
    }

    /// Spawn the session worker with an optional startup-phase observer.
    ///
    /// Observer callbacks execute on the worker thread. Production callers
    /// normally use [`AppSession::open`].
    pub fn open_with_observer(
        config_path: impl Into<PathBuf>,
        backend: Box<dyn EngineBackend>,
        options: SessionOptions,
        observer: Arc<dyn StartupObserver>,
    ) -> Result<Self, AppError> {
        Self::open_internal(config_path.into(), backend, options, Some(observer))
    }

    fn open_internal(
        config_path: PathBuf,
        backend: Box<dyn EngineBackend>,
        options: SessionOptions,
        observer: Option<Arc<dyn StartupObserver>>,
    ) -> Result<Self, AppError> {
        let (tx, requests) = mpsc::channel::<SessionRequest>();
        let (acks, ack_rx) = mpsc::channel::<CommandAck>();
        let startup_state = Arc::new(StartupStatusCell::new());
        let shutdown_requested = Arc::new(AtomicBool::new(false));

        let init = WorkerInit {
            config_path,
            backend,
            options,
            observer,
            shutdown_requested: Arc::clone(&shutdown_requested),
        };
        let join = spawn_worker(init, requests, acks, Arc::clone(&startup_state))?;

        Ok(Self {
            tx,
            ack_rx,
            next_id: AtomicU64::new(1),
            join: Some(join),
            startup_state,
            shutdown_requested,
            closed: Mutex::new(false),
        })
    }

    /// Non-blocking startup status read. Returns [`StartupStatus::Starting`]
    /// while the worker is inspecting/loading the config, starting the
    /// backend or syncing engine state.
    pub fn startup_status(&self) -> StartupStatus {
        self.startup_state.status()
    }

    /// Wait for the terminal startup notification (`Ready` or `Failed`).
    ///
    /// Returns immediately when a terminal status has already been published,
    /// and may be called from multiple threads.
    pub fn wait_for_startup(&self, timeout: Duration) -> Result<StartupStatus, AppError> {
        self.startup_state.wait(timeout)
    }

    /// Explicit blocking convenience for non-UI callers.
    ///
    /// Succeeds with the startup inspection once the worker has finished
    /// startup. A failed startup or a wait timeout is returned as a
    /// [`StartupFailure`] wrapping the typed [`AppError`].
    pub fn wait_until_ready(&self, timeout: Duration) -> Result<StartupInspection, StartupFailure> {
        match self.wait_for_startup(timeout) {
            Ok(StartupStatus::Ready(inspection)) => Ok(inspection),
            Ok(StartupStatus::Failed(failure)) => Err(failure),
            Ok(StartupStatus::Starting) => Err(StartupFailure::new(AppError::Worker(
                "startup reported a non-terminal status".into(),
            ))),
            Err(error) => Err(StartupFailure::new(error)),
        }
    }

    /// Submit a typed command without blocking on engine or disk work.
    ///
    /// Commands submitted before startup completes are queued in order. They
    /// execute only after startup is `Ready`; if startup fails, each receives
    /// a `Rejected(AppError::NotReady)` acknowledgement with the failure reason.
    pub fn submit(&self, command: AppCommand) -> Result<CommandId, AppError> {
        let id = CommandId::new(self.next_id.fetch_add(1, Ordering::Relaxed));
        self.send_request(SessionRequest::Command { id, command })?;
        Ok(id)
    }

    /// Send a request while consulting the shutdown submission gate.
    ///
    /// Once shutdown starts, no new request is accepted; every request accepted
    /// before shutdown was enqueued before the Shutdown message and is handled
    /// (or explicitly rejected) by the worker.
    fn send_request(&self, request: SessionRequest) -> Result<(), AppError> {
        let closed = match self.closed.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if *closed {
            return Err(AppError::Worker("session is shutting down".into()));
        }
        self.tx
            .send(request)
            .map_err(|_| AppError::Worker("session worker is not running".into()))
    }

    /// Wait for the next acknowledgement with a timeout.
    pub fn recv_ack_timeout(&self, timeout: Duration) -> Result<CommandAck, AppError> {
        self.ack_rx
            .recv_timeout(timeout)
            .map_err(|error| match error {
                RecvTimeoutError::Timeout => {
                    AppError::Worker("timed out waiting for command acknowledgement".into())
                }
                RecvTimeoutError::Disconnected => {
                    AppError::Worker("session worker acknowledgement channel closed".into())
                }
            })
    }

    /// Non-blocking acknowledgement poll.
    pub fn try_recv_ack(&self) -> Option<CommandAck> {
        self.ack_rx.try_recv().ok()
    }

    /// Collect `count` acknowledgements within the timeout.
    pub fn collect_acks(
        &self,
        count: usize,
        timeout: Duration,
    ) -> Result<Vec<CommandAck>, AppError> {
        let deadline = Instant::now() + timeout;
        let mut acks = Vec::with_capacity(count);
        while acks.len() < count {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(AppError::Worker(
                    "timed out collecting command acknowledgements".into(),
                ));
            }
            acks.push(self.recv_ack_timeout(remaining)?);
        }
        Ok(acks)
    }

    /// Convenience for sequential callers: submit and wait for this command's
    /// acknowledgement. Concurrent callers should use `submit` + acks.
    pub fn submit_and_wait(&self, command: AppCommand) -> Result<CommandAck, AppError> {
        let id = self.submit(command)?;
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(AppError::Worker(format!(
                    "timed out waiting for acknowledgement of command {id}"
                )));
            }
            let ack = self.recv_ack_timeout(remaining)?;
            if ack.id == id {
                return Ok(ack);
            }
        }
    }

    /// Read a consistent snapshot from the worker thread.
    pub fn snapshot(&self) -> Result<StateSnapshot, AppError> {
        self.ensure_ready()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_request(SessionRequest::Snapshot { reply: reply_tx })?;
        reply_rx
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| reply_error(error, "state snapshot"))?
    }

    /// Flush pending coalesced commands and persist dirty V1 state immediately.
    pub fn flush_persistence(&self) -> Result<bool, AppError> {
        self.ensure_ready()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_request(SessionRequest::FlushPersistence { reply: reply_tx })?;
        reply_rx
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| reply_error(error, "persistence flush"))?
    }

    /// Explicit non-writing migration inspection.
    pub fn dry_run_migration(&self) -> Result<MigrationReport, AppError> {
        self.ensure_ready()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_request(SessionRequest::DryRunMigration { reply: reply_tx })?;
        reply_rx
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| reply_error(error, "migration dry-run"))?
    }

    /// Explicit V0 -> V1 migration; reloads state on success.
    pub fn migrate_config(&self) -> Result<MigrationReport, AppError> {
        self.ensure_ready()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_request(SessionRequest::MigrateConfig { reply: reply_tx })?;
        reply_rx
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| reply_error(error, "configuration migration"))?
    }

    /// Explicit restore from a validated backup; reloads state on success.
    pub fn restore_backup(
        &self,
        backup_path: impl AsRef<Path>,
    ) -> Result<RestoreOutcome, AppError> {
        self.ensure_ready()?;
        let (reply_tx, reply_rx) = mpsc::channel();
        self.send_request(SessionRequest::RestoreBackup {
            backup: backup_path.as_ref().to_path_buf(),
            reply: reply_tx,
        })?;
        reply_rx
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| reply_error(error, "backup restore"))?
    }

    /// Stop the worker, flush pending state and join the thread.
    ///
    /// This is synchronous and may block the caller until the worker exits.
    /// UI callers should use [`AppSession::shutdown_nonblocking`] instead when
    /// worker-side disk or backend work could stall.
    pub fn shutdown(mut self) -> Result<(), AppError> {
        self.shutdown_inner()
    }

    /// Request shutdown and return immediately without joining the worker.
    ///
    /// The returned [`ShutdownHandle`] owns the worker join handle; the caller
    /// can join it from a non-UI thread or poll [`ShutdownHandle::is_finished`].
    /// Dropping the handle detaches the join handle, while the worker still
    /// drains pending requests and stops the backend once.
    pub fn shutdown_nonblocking(mut self) -> ShutdownHandle {
        self.signal_shutdown();
        let join = self.join.take();
        ShutdownHandle { join }
    }

    fn signal_shutdown(&self) {
        self.shutdown_requested.store(true, Ordering::Release);
        let mut closed = match self.closed.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !*closed {
            *closed = true;
            let _ = self.tx.send(SessionRequest::Shutdown { reply: None });
        }
    }

    fn ensure_ready(&self) -> Result<(), AppError> {
        match self.startup_status() {
            StartupStatus::Ready(_) => Ok(()),
            StartupStatus::Failed(failure) => {
                Err(AppError::NotReady(format!("startup failed: {failure}")))
            }
            StartupStatus::Starting => Err(AppError::NotReady(
                "session startup is still in progress".into(),
            )),
        }
    }

    fn shutdown_inner(&mut self) -> Result<(), AppError> {
        if let Some(join) = self.join.take() {
            self.signal_shutdown();
            match join.join() {
                Ok(()) => Ok(()),
                Err(_) => Err(AppError::Worker("session worker thread panicked".into())),
            }
        } else {
            Ok(())
        }
    }
}

impl Drop for AppSession {
    fn drop(&mut self) {
        let _ = self.shutdown_inner();
    }
}

/// Join handle returned by [`AppSession::shutdown_nonblocking`].
#[must_use = "call join() or poll is_finished() to observe worker shutdown"]
pub struct ShutdownHandle {
    join: Option<JoinHandle<()>>,
}

impl ShutdownHandle {
    /// Non-blocking completion check.
    pub fn is_finished(&self) -> bool {
        self.join.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Wait for the worker thread to exit.
    pub fn join(mut self) -> Result<(), AppError> {
        match self.join.take() {
            Some(join) => match join.join() {
                Ok(()) => Ok(()),
                Err(_) => Err(AppError::Worker("session worker thread panicked".into())),
            },
            None => Ok(()),
        }
    }
}

fn reply_error(error: RecvTimeoutError, operation: &str) -> AppError {
    match error {
        RecvTimeoutError::Timeout => AppError::Worker(format!("timed out waiting for {operation}")),
        RecvTimeoutError::Disconnected => {
            AppError::Worker(format!("worker closed before replying to {operation}"))
        }
    }
}

/// Helper used by tests and future importers: convert a raw legacy config
/// value into a validated V1 config without writing to disk.
pub fn convert_loaded(loaded: &LoadedConfig) -> Result<sonora_store::ConfigV1, AppError> {
    match loaded {
        LoadedConfig::V1(config) => Ok((**config).clone()),
        LoadedConfig::LegacyV0(v0) => Ok(sonora_store::convert_v0_to_v1(v0)?),
    }
}
