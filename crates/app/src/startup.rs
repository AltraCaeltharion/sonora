//! Asynchronous, worker-owned startup lifecycle and startup status API.

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use sonora_store::{
    ConfigCondition, ConfigFormat, InspectionReport, LoadedConfig, StoreError, ValidationReport,
    inspect_config, load_config,
};

use crate::dispatcher::SessionRuntime;
use crate::engine_adapter::EngineBackend;
use crate::error::AppError;
use crate::state::{AppState, StartupInspection, StoreStatus};

/// Observable startup phases executed on the session worker thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupPhase {
    InspectConfig,
    LoadConfig,
    ValidateAndClamp,
    StartBackend,
    SyncEngine,
}

/// Boundary event for a [`StartupPhase`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupPhaseEvent {
    Started,
    Finished,
}

/// Optional observer for startup phase boundaries.
///
/// Observer callbacks run synchronously on the session worker thread. They are
/// intended for diagnostics/telemetry and deterministic lifecycle tests; they
/// must not call back into the session.
pub trait StartupObserver: Send + Sync {
    fn on_phase(&self, _phase: StartupPhase, _event: StartupPhaseEvent) {}
}

impl<F> StartupObserver for F
where
    F: Fn(StartupPhase, StartupPhaseEvent) + Send + Sync,
{
    fn on_phase(&self, phase: StartupPhase, event: StartupPhaseEvent) {
        self(phase, event);
    }
}

/// Cloneable startup failure wrapper.
///
/// [`AppError`] is not globally cloneable because storage I/O errors are not
/// cloneable. The startup result keeps the original error behind an `Arc` so
/// callers can inspect the typed error and status notifications can be shared.
#[derive(Debug, Clone)]
pub struct StartupFailure {
    error: Arc<AppError>,
}

impl StartupFailure {
    pub fn new(error: AppError) -> Self {
        Self {
            error: Arc::new(error),
        }
    }

    /// Inspect the original typed startup error.
    pub fn error(&self) -> &AppError {
        &self.error
    }

    /// Human-readable failure message.
    pub fn message(&self) -> String {
        self.error.to_string()
    }
}

impl fmt::Display for StartupFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for StartupFailure {}

/// Explicit startup lifecycle state exposed to session callers.
#[derive(Debug, Clone)]
pub enum StartupStatus {
    Starting,
    Ready(StartupInspection),
    Failed(StartupFailure),
}

impl StartupStatus {
    pub fn is_starting(&self) -> bool {
        matches!(self, Self::Starting)
    }

    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }

    /// Inspection details when startup succeeded.
    pub fn inspection(&self) -> Option<&StartupInspection> {
        match self {
            Self::Ready(inspection) => Some(inspection),
            Self::Starting | Self::Failed(_) => None,
        }
    }

    /// Typed failure when startup failed.
    pub fn failure(&self) -> Option<&StartupFailure> {
        match self {
            Self::Failed(failure) => Some(failure),
            Self::Starting | Self::Ready(_) => None,
        }
    }
}

/// Shared, worker-published startup status.
///
/// The worker is the only writer; any number of callers may read the current
/// status without blocking or wait for the terminal `Ready`/`Failed` state.
pub(crate) struct StartupStatusCell {
    status: Mutex<StartupStatus>,
    changed: Condvar,
}

impl StartupStatusCell {
    pub(crate) fn new() -> Self {
        Self {
            status: Mutex::new(StartupStatus::Starting),
            changed: Condvar::new(),
        }
    }

    pub(crate) fn status(&self) -> StartupStatus {
        let guard = match self.status.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clone()
    }

    pub(crate) fn publish(&self, status: StartupStatus) {
        let mut guard = match self.status.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = status;
        self.changed.notify_all();
    }

    pub(crate) fn wait(&self, timeout: Duration) -> Result<StartupStatus, AppError> {
        let deadline = Instant::now() + timeout;
        let mut guard = match self.status.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        loop {
            if !guard.is_starting() {
                return Ok(guard.clone());
            }
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return Err(AppError::Worker(
                    "timed out waiting for session startup".into(),
                ));
            };
            let (next, wait_result) = match self.changed.wait_timeout(guard, remaining) {
                Ok(result) => result,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next;
            if wait_result.timed_out() && guard.is_starting() {
                return Err(AppError::Worker(
                    "timed out waiting for session startup".into(),
                ));
            }
        }
    }
}

struct PhaseGuard<'a> {
    observer: Option<&'a dyn StartupObserver>,
    phase: StartupPhase,
}

impl<'a> PhaseGuard<'a> {
    fn new(observer: Option<&'a dyn StartupObserver>, phase: StartupPhase) -> Self {
        if let Some(observer) = observer {
            observer.on_phase(phase, StartupPhaseEvent::Started);
        }
        Self { observer, phase }
    }
}

impl Drop for PhaseGuard<'_> {
    fn drop(&mut self) {
        if let Some(observer) = self.observer {
            observer.on_phase(self.phase, StartupPhaseEvent::Finished);
        }
    }
}

/// Run inspection, load, validation, backend start and initial engine sync on
/// the calling worker thread.
///
/// Cancellation is checked between phases and immediately before starting the
/// backend so a shutdown requested while startup is in progress prevents any
/// late backend start.
pub(crate) fn initialize_runtime(
    config_path: &Path,
    mut backend: Box<dyn EngineBackend>,
    persist_debounce: Duration,
    observer: Option<&dyn StartupObserver>,
    shutdown_requested: &AtomicBool,
) -> Result<(SessionRuntime, StartupInspection), AppError> {
    ensure_not_shutdown(shutdown_requested)?;

    let inspection = {
        let _phase = PhaseGuard::new(observer, StartupPhase::InspectConfig);
        ensure_not_shutdown(shutdown_requested)?;
        inspect_config(config_path)?
    };
    ensure_not_shutdown(shutdown_requested)?;

    let (mut state, startup) = match inspection.condition {
        ConfigCondition::Missing => {
            let state = {
                let _phase = PhaseGuard::new(observer, StartupPhase::ValidateAndClamp);
                ensure_not_shutdown(shutdown_requested)?;
                AppState::missing()?
            };
            (state, StartupInspection::Missing)
        }
        _ => {
            let loaded = {
                let _phase = PhaseGuard::new(observer, StartupPhase::LoadConfig);
                ensure_not_shutdown(shutdown_requested)?;
                load_config(config_path)?
            };
            ensure_not_shutdown(shutdown_requested)?;
            {
                let _phase = PhaseGuard::new(observer, StartupPhase::ValidateAndClamp);
                ensure_not_shutdown(shutdown_requested)?;
                classify_loaded(config_path, inspection, loaded)?
            }
        }
    };
    ensure_not_shutdown(shutdown_requested)?;

    let status = {
        let _phase = PhaseGuard::new(observer, StartupPhase::StartBackend);
        // The observer's "started" callback may block while shutdown is
        // requested; re-check immediately before touching the backend.
        ensure_not_shutdown(shutdown_requested)?;
        match backend.start() {
            Ok(status) => status,
            Err(error) => {
                let _ = backend.stop();
                return Err(error);
            }
        }
    };
    state.engine_status = status;

    // From this point on the runtime owns the backend. Any error or
    // cancellation below drops the runtime, which stops the backend once.
    let mut runtime = SessionRuntime::new(
        state,
        startup.clone(),
        config_path.to_path_buf(),
        backend,
        persist_debounce,
    );
    ensure_not_shutdown(shutdown_requested)?;

    let sync_result = {
        let _phase = PhaseGuard::new(observer, StartupPhase::SyncEngine);
        ensure_not_shutdown(shutdown_requested)?;
        runtime.sync_engine_from_state()
    };
    sync_result?;
    ensure_not_shutdown(shutdown_requested)?;

    Ok((runtime, startup))
}

fn ensure_not_shutdown(shutdown_requested: &AtomicBool) -> Result<(), AppError> {
    if shutdown_requested.load(Ordering::Acquire) {
        Err(AppError::Worker(
            "shutdown requested during session startup".into(),
        ))
    } else {
        Ok(())
    }
}

fn classify_loaded(
    config_path: &Path,
    inspection: InspectionReport,
    loaded: LoadedConfig,
) -> Result<(AppState, StartupInspection), AppError> {
    let mut report = ValidationReport::new();
    for warning in inspection.warnings {
        report.push(warning);
    }
    let unknown_fields = inspection.unknown_fields;
    let format = inspection.format.or_else(|| Some(loaded.format()));

    let (status, startup) = match format {
        Some(ConfigFormat::LegacyV0) => {
            let startup = StartupInspection::LegacyV0ReadOnly {
                warnings: report.warnings().to_vec(),
                unknown_fields: unknown_fields.clone(),
            };
            (StoreStatus::LegacyV0ReadOnly, startup)
        }
        Some(ConfigFormat::V1) => {
            if report.has_warnings() {
                let startup = StartupInspection::ValidWithWarnings {
                    format: ConfigFormat::V1,
                    warnings: report.warnings().to_vec(),
                    unknown_fields: unknown_fields.clone(),
                };
                (StoreStatus::VersionedV1, startup)
            } else {
                (StoreStatus::VersionedV1, StartupInspection::VersionedV1)
            }
        }
        None => {
            return Err(AppError::Store(StoreError::NotFound(
                config_path.to_path_buf(),
            )));
        }
    };

    let state = AppState::from_loaded(loaded, report, unknown_fields, status)?;
    Ok((state, startup))
}
