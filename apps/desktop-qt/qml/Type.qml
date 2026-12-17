pragma Singleton

// Typography tokens. The system sans (Noto Sans on the target machine) keeps
// the app native and crisp at 100 % scaling; monospace is reserved for node
// names and measured values.

import QtQuick

QtObject {
    // Qt's bundled tooling metadata omits QQmlApplication.font even though it
    // exists at runtime; keep the system font lookup and silence the false hit.
    // qmllint disable missing-property
    readonly property string family: Qt.application.font.family
    // qmllint enable missing-property
    readonly property string mono: "monospace"

    readonly property int caption: 10
    readonly property int label: 12
    readonly property int body: 13
    readonly property int title: 15
    readonly property int heading: 22
    readonly property int display: 26

    readonly property int weightRegular: Font.Normal
    readonly property int weightMedium: Font.Medium
    readonly property int weightSemiBold: Font.DemiBold
    readonly property int weightBold: Font.Bold
}
