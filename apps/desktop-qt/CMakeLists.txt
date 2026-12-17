cmake_minimum_required(VERSION 3.24)

project(sonora_qt VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 6.5 REQUIRED COMPONENTS
  Core Gui Qml Quick QuickControls2 LinguistTools)
qt_standard_project_setup(REQUIRES 6.5)

# CXX-Qt re-uses Corrosion to let CMake drive the Cargo build.
find_package(CxxQt QUIET)
if(NOT CxxQt_FOUND)
  include(FetchContent)
  FetchContent_Declare(
    CxxQt
    GIT_REPOSITORY https://github.com/kdab/cxx-qt-cmake.git
    GIT_TAG main
  )
  FetchContent_MakeAvailable(CxxQt)
endif()

cxx_qt_import_crate(
  MANIFEST_PATH "${CMAKE_CURRENT_SOURCE_DIR}/Cargo.toml"
  CRATES sonora_qt
  LOCKED
  QT_MODULES Qt::Core Qt::Gui Qt::Qml Qt::QuickControls2
)

cxx_qt_import_qml_module(
  sonora_qt_qml_module
  URI "io.sonora.qt"
  SOURCE_CRATE sonora_qt
)

qt_add_executable(sonora-qt
  cpp/main.cpp
  cpp/preferences.cpp
  cpp/preferences.h
)
target_link_libraries(sonora-qt PRIVATE
  sonora_qt_qml_module
  Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickControls2
)

# A Rust `staticlib` does not carry its native `-l` dependencies, so the C++
# linker must be told about PipeWire explicitly. CMake asks pkg-config for the
# exact flags instead of hard-coding a distribution-specific path.
find_package(PkgConfig REQUIRED)
pkg_check_modules(PIPEWIRE REQUIRED IMPORTED_TARGET libpipewire-0.3)
target_link_libraries(sonora-qt PRIVATE PkgConfig::PIPEWIRE)

# --- Translations -----------------------------------------------------------
# The catalogues are generated once by scripts/gen-i18n.py and committed.
# lrelease compiles them, and the .qm files are embedded so the binary can be
# moved and packaged (AppImage/Flatpak) without a translations directory.
set(SONORA_QM_DIR "${CMAKE_CURRENT_BINARY_DIR}/translations")
qt_add_lrelease(
  TS_FILES
    "${CMAKE_CURRENT_SOURCE_DIR}/i18n/sonora_en.ts"
    "${CMAKE_CURRENT_SOURCE_DIR}/i18n/sonora_id.ts"
    "${CMAKE_CURRENT_SOURCE_DIR}/i18n/sonora_ja.ts"
    "${CMAKE_CURRENT_SOURCE_DIR}/i18n/sonora_es.ts"
  QM_OUTPUT_DIRECTORY "${SONORA_QM_DIR}"
  QM_FILES_OUTPUT_VARIABLE SONORA_QM_FILES
  LRELEASE_TARGET sonora_lrelease
)
qt_add_resources(sonora-qt "sonora_i18n"
  PREFIX "/i18n"
  BASE "${SONORA_QM_DIR}"
  FILES ${SONORA_QM_FILES}
)

# --- Brand assets -----------------------------------------------------------
# The official logo files live outside the source tree; copies are embedded so
# the packaged application never depends on the developer's home directory.
qt_add_resources(sonora-qt "sonora_assets"
  PREFIX "/assets"
  BASE "${CMAKE_CURRENT_SOURCE_DIR}/assets"
  FILES
    "${CMAKE_CURRENT_SOURCE_DIR}/assets/sonora_logo.png"
    "${CMAKE_CURRENT_SOURCE_DIR}/assets/sonora_logo_transparent.png"
)

qt_import_qml_plugins(sonora-qt)

install(TARGETS sonora-qt RUNTIME DESTINATION bin)
