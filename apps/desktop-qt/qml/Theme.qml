pragma Singleton

// Sonora design tokens — "Minimalist Professional Audio Studio".
//
// The palette follows the official SONORA reference sheets: near-black
// backgrounds, layered graphite cards, one neon-lime accent. Three themes
// (Dark, Light, Purple) share the same geometry and typography; only the colour
// tokens change, so a theme switch repaints the whole interface live.

import QtQuick
import io.sonora.core

QtObject {
    id: theme

    readonly property bool reducedMotion: Preferences.reduceMotion
    readonly property string themeId: Preferences.theme

    readonly property bool light: theme.themeId === "light"
    readonly property bool purple: theme.themeId === "purple"

    // --- Palette ---------------------------------------------------------
    readonly property color bg: light ? "#F1F3F6" : purple ? "#14111D" : "#101113"
    readonly property color sidebar: light ? "#FFFFFF" : purple ? "#110E18" : "#0D0E11"
    readonly property color surface: light ? "#FFFFFF" : purple ? "#1B1626" : "#17191D"
    readonly property color panel: light ? "#FFFFFF" : purple ? "#211B30" : "#1D2025"
    readonly property color raised: light ? "#F4F6F9" : purple ? "#2B233F" : "#25282E"
    readonly property color well: light ? "#E9EDF2" : purple ? "#0E0B15" : "#0B0C0E"
    readonly property color border: light ? "#DDE2E9" : purple ? "#372D4C" : "#30343A"
    readonly property color borderStrong: light ? "#C6CDD7" : purple ? "#4A3D66" : "#3E444C"

    readonly property color text: light ? "#16181D" : "#F2F3F5"
    readonly property color textMuted: light ? "#5A616C" : purple ? "#B5AACB" : "#A3A7AF"
    readonly property color textDim: light ? "#8A919C" : purple ? "#877C9D" : "#777D86"

    readonly property color accent: Preferences.accentColor
    readonly property color accentInk: "#0B1206"
    readonly property color accentSoft: Qt.rgba(accent.r, accent.g, accent.b, light ? 0.16 : 0.12)
    readonly property color accentLine: Qt.rgba(accent.r, accent.g, accent.b, 0.36)
    readonly property color accentHover: Qt.lighter(accent, 1.10)
    readonly property color accentPressed: Qt.darker(accent, 1.12)
    readonly property color accentHighlight: Qt.lighter(accent, 1.18)

    readonly property color danger: "#F04444"
    readonly property color dangerSoft: Qt.rgba(0.94, 0.27, 0.27, 0.12)
    readonly property color warning: "#FFC46B"
    readonly property color warningSoft: Qt.rgba(1.0, 0.77, 0.42, 0.12)

    readonly property color shadow: Qt.rgba(0, 0, 0, light ? 0.10 : 0.35)

    // --- Geometry --------------------------------------------------------
    readonly property int radiusSm: 8
    readonly property int radiusMd: 10
    readonly property int radiusLg: 14
    readonly property int radiusXl: 18
    readonly property int radiusPill: 999

    readonly property int space1: 4
    readonly property int space2: 8
    readonly property int space3: 12
    readonly property int space4: 16
    readonly property int space5: 20
    readonly property int space6: 24
    readonly property int space8: 32

    readonly property int sidebarWidth: 184
    readonly property int headerHeight: 74
    readonly property int footerHeight: 62
    readonly property int contentPadding: 26
    readonly property int targetHeight: 34
    readonly property int minTarget: 32

    // --- Motion ----------------------------------------------------------
    readonly property int durFast: reducedMotion ? 0 : 120
    readonly property int durBase: reducedMotion ? 0 : 160
    readonly property int durSlow: reducedMotion ? 0 : 180
}
