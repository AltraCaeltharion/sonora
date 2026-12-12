# Sonora — Qt 6 / QML front-end

This crate is the **F0 spike** of the Tauri → Qt 6 migration described in
[`docs/qt-migration-plan.md`](../../docs/qt-migration-plan.md). It proves that
`sonora-engine` can be driven from QML, on Wayland and X11, without changing a
single line of the Rust engine or core crate.

The full Effects page (tabs, chain, editors, spectrum, presets) is **not** here
yet. The spike shows real engine status, real sample rate, real soundboard
meters and a real soundboard clip — nothing simulated.

```
apps/desktop-qt/
├── CMakeLists.txt        CMake drives Cargo (Corrosion + CXX-Qt)
├── Cargo.toml            staticlib linked into the Qt executable
├── build.rs              generates the QML module `io.sonora.qt`
├── cpp/main.cpp          QGuiApplication + QQmlApplicationEngine
├── qml/Main.qml          the spike window
└── src/
    ├── lib.rs
    └── engine_controller.rs   EngineController: QML ⇄ worker thread ⇄ engine
```

## Prerequisites

Verified on Arch/CachyOS with Qt **6.12.1**:

```sh
sudo pacman -S --needed qt6-base qt6-declarative pkgconf cmake
```

Rust 1.87+ (workspace `rust-version`), plus the PipeWire development package
that the engine already needs (`pkg-config libpipewire-0.3`).

## Build

```sh
cmake -S apps/desktop-qt -B /tmp/sonora-qt-build -DCMAKE_BUILD_TYPE=RelWithDebInfo
cmake --build /tmp/sonora-qt-build -j"$(nproc)"
```

Keep the build directory outside the source tree (or add it to `.gitignore`).
The first configure fetches `cxx-qt-cmake` via CMake `FetchContent`.

## Run

```sh
# Wayland
./tmp/sonora-qt-build/sonora-qt            # QT_QPA_PLATFORM=wayland

# X11 / XWayland
QT_QPA_PLATFORM=xcb DISPLAY=:0 ./tmp/sonora-qt-build/sonora-qt
```

Use a throw-away config directory when testing, so the real user configuration
is untouched:

```sh
XDG_CONFIG_HOME=/tmp/sonora-qt-test ./tmp/sonora-qt-build/sonora-qt
```

## Verification hooks

These exist only for the spike and are read from the environment:

| Variable | Effect |
| --- | --- |
| `SONORA_QT_SELFTEST=1` | Replays a generated 1.2 s tone through the **real soundboard mixer** every 1.5 s, so the meters show live audio. |
| `SONORA_QT_TRACE=1` | Prints the peaks the bridge receives to stderr, for automated checks. |

The **Play test clip** button and `Ctrl+T` trigger the same path through the Qt
side; the tone is written once to the system temp directory and decoded by
`sonora-engine`.

## Bridge rules (do not weaken)

1. No engine call on the Qt thread. `Engine::start`, playback, status and meter
   reads all happen on the `sonora-qt-bridge` worker.
2. UI → engine calls go through a channel (`WorkerCommand`); the Qt thread never
   blocks on PipeWire, LV2 loading, decoding or config writes.
3. Engine → QML data goes through `CxxQtThread::queue`, i.e. onto the Qt event
   loop. Properties are the normal path; `meterTick(l, r)` also exists as a
   signal.
4. Q_PROPERTY names exposed to QML are camelCase via `cxx_name`; Rust fields
   stay snake_case.
5. A Rust `staticlib` does not carry its native link flags, so CMake links
   `PkgConfig::PIPEWIRE` explicitly.

## F0 results (12 Dec 2026)

| Check | Result |
| --- | --- |
| cxx-qt 0.10 + Qt 6.12.1 + CMake 4.5.1 | build OK |
| QML window + engine status | running, chain loaded, 48000 Hz, sink/source correct |
| Worker → Qt thread | 30 Hz meter frames, no Qt-thread engine calls |
| Real audio | soundboard clip peaks 0.10–0.44, meters 33–57 % on screen |
| Wayland | window, meters and status verified |
| X11 (XWayland) | window, meters and status verified |
| `cargo clippy -p sonora_qt` | clean |
| `qmllint` | clean |
| `cargo test --workspace` | 10/10 |
| Tauri app | still compiles (`cargo check -p sonora-desktop`) |

### Notes

- QML resources are generated into `target/cxxqt` at build time. If a QML-only
  edit does not show up (cross-profile cache), `touch apps/desktop-qt/build.rs`
  and rebuild.
- This crate must not grow into the real UI by accretion: F1 replaces the spike
  window with the design system, shell and pages from the migration plan.
