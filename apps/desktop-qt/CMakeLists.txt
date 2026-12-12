cmake_minimum_required(VERSION 3.24)

project(sonora_qt VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2)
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

qt_add_executable(sonora-qt cpp/main.cpp)
target_link_libraries(sonora-qt PRIVATE sonora_qt_qml_module)

# A Rust `staticlib` does not carry its native `-l` dependencies, so the C++
# linker must be told about PipeWire explicitly. CMake asks pkg-config for the
# exact flags instead of hard-coding a distribution-specific path.
find_package(PkgConfig REQUIRED)
pkg_check_modules(PIPEWIRE REQUIRED IMPORTED_TARGET libpipewire-0.3)
target_link_libraries(sonora-qt PRIVATE PkgConfig::PIPEWIRE)

qt_import_qml_plugins(sonora-qt)

install(TARGETS sonora-qt RUNTIME DESTINATION bin)
