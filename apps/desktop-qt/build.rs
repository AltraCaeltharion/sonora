//! CXX-Qt build step: generates the C++ side of the QML module.
//!
//! The QML module URI here must match the `import` statement in `qml/Main.qml`
//! and the URI passed to `cxx_qt_import_qml_module` in `CMakeLists.txt`.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("io.sonora.qt").qml_file("qml/Main.qml"))
        .qt_module("Qml")
        .files(["src/engine_controller.rs"])
        .build();
}
