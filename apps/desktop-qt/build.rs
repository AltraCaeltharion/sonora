//! CXX-Qt build step: generates the C++ side of the QML module.
//!
//! Every `.qml` file below `qml/` is registered in the `io.sonora.qt` module;
//! `Theme.qml` and `Type.qml` are registered as singletons. The module URI must
//! match the `import` statements in QML and `cxx_qt_import_qml_module` in
//! `CMakeLists.txt`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

const MODULE: &str = "io.sonora.qt";

fn collect_qml(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|err| {
        panic!("cannot read {}: {err}", dir.display());
    }) {
        let path = entry
            .unwrap_or_else(|err| panic!("cannot read an entry of {}: {err}", dir.display()))
            .path();
        if path.is_dir() {
            collect_qml(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("qml") {
            files.push(path);
        }
    }
}

fn main() {
    println!("cargo::rerun-if-changed=qml");

    let mut files = Vec::new();
    collect_qml(Path::new("qml"), &mut files);
    files.sort();

    let mut module = QmlModule::new(MODULE);
    for path in files {
        let singleton = matches!(
            path.file_name().and_then(|name| name.to_str()),
            Some("Theme.qml") | Some("Type.qml")
        );
        module = module.qml_file(QmlFile::from(&path).singleton(singleton));
    }

    CxxQtBuilder::new_qml_module(module)
        .qt_module("Qml")
        .files(["src/engine_controller.rs"])
        .build();
}
