//! Application orchestration layer for SONORA.
//!
//! `sonora-app` sits between UI bridges (Qt/Tauri) and the foundation crates
//! (`sonora-core`, `sonora-store`, `sonora-engine`). It owns session state,
//! typed command dispatch with coalescing, unified validation/clamping,
//! debounced V1 persistence, explicit legacy migration/restore and clean
//! worker-thread lifecycle. It contains no UI toolkit, Qt, Tauri or PipeWire
//! dependency.

pub mod commands;
pub mod dispatcher;
pub mod engine_adapter;
pub mod error;
pub mod lifecycle;
pub mod session;
pub mod startup;
pub mod state;
pub mod validation;

pub use commands::{AppCommand, CoalesceKey, CommandAck, CommandId, CommandOutcome};
pub use dispatcher::{Coalescer, PendingCommand, SessionRuntime};
pub use engine_adapter::{EngineBackend, LiveEngineBackend};
pub use error::AppError;
pub use lifecycle::SessionOptions;
pub use session::{AppSession, ShutdownHandle};
pub use startup::{
    StartupFailure, StartupObserver, StartupPhase, StartupPhaseEvent, StartupStatus,
};
pub use state::{AppState, StartupInspection, StateSnapshot, StoreStatus};
