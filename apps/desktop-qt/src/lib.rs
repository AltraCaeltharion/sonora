//! Qt 6 / QML front-end for Sonora.
//!
//! F0 spike: prove that `sonora-engine` can be driven from QML through a
//! CXX-Qt bridge, with real engine status and real meter data delivered from a
//! worker thread onto the Qt event loop.
//!
//! The audio engine is not modified by this crate; it is used through its
//! public API only.

pub mod engine_controller;
