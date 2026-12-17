import QtQuick
import io.sonora.qt

// Small status chip: live / rebooting / offline / connecting.
Rectangle {
    id: root

    property string status: "offline" // live | rebooting | offline | connecting
    property string label: ""

    implicitWidth: row.implicitWidth + 22
    implicitHeight: 26
    radius: 999

    readonly property color tone: {
        switch (status) {
        case "live":
            return Theme.accent;
        case "rebooting":
            return Theme.warning;
        case "offline":
            return Theme.danger;
        default:
            return Theme.textMuted;
        }
    }

    color: {
        switch (status) {
        case "live":
            return Theme.accentSoft;
        case "rebooting":
            return Theme.warningSoft;
        case "offline":
            return Theme.dangerSoft;
        default:
            return Theme.surface;
        }
    }
    border.width: 1
    border.color: Qt.rgba(tone.r, tone.g, tone.b, 0.38)

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 7

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 7
            height: 7
            radius: 4
            color: root.tone
        }

        Text {
            text: root.label
            color: root.tone
            font.family: Type.family
            font.pixelSize: Type.label
            font.weight: Type.weightMedium
        }
    }
}
