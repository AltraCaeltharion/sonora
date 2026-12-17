import QtQuick
import QtQuick.Layouts
import io.sonora.qt

// Shared page header. Left: page icon and title. Right: the real engine state,
// sample rate, the values the engine does not report yet (buffer/latency,
// clearly marked), the current preset and the global actions.
Item {
    id: root

    required property EngineController engine
    property string pageIcon: "home"
    property string title: ""
    property string subtitle: ""

    signal settingsRequested()

    implicitHeight: Theme.headerHeight

    readonly property string engineState: {
        if (root.engine.starting)
            return "connecting";
        if (!root.engine.running)
            return "offline";
        if (!root.engine.chainLoaded)
            return "rebooting";
        return "live";
    }

    readonly property string stateLabel: {
        switch (engineState) {
        case "live":
            return qsTranslate("Sonora", "Running");
        case "rebooting":
            return qsTranslate("Sonora", "Restarting");
        case "offline":
            return qsTranslate("Sonora", "Stopped");
        default:
            return qsTranslate("Sonora", "Connecting");
        }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 14

        Rectangle {
            Layout.preferredWidth: 44
            Layout.preferredHeight: 44
            Layout.alignment: Qt.AlignVCenter
            radius: Theme.radiusLg
            color: Theme.accentSoft
            border.width: 1
            border.color: Theme.accentLine

            Icon {
                anchors.centerIn: parent
                name: root.pageIcon
                size: 22
                color: Theme.accent
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignVCenter
            spacing: 2

            Text {
                text: root.title
                color: Theme.text
                font.family: Type.family
                font.pixelSize: Type.heading
                font.weight: Type.weightSemiBold
                font.letterSpacing: -0.2
            }

            Text {
                Layout.fillWidth: true
                text: root.subtitle
                color: Theme.textMuted
                elide: Text.ElideRight
                font.family: Type.family
                font.pixelSize: 12
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignVCenter
            spacing: 12

            StatusPill {
                status: root.engineState
                label: "PipeWire · " + root.stateLabel
            }

            Row {
                spacing: 12
                visible: root.width > 880

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 1
                    height: 18
                    color: Theme.border
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.engine.sampleRate > 0
                          ? (root.engine.sampleRate / 1000).toFixed(1) + " kHz"
                          : "— kHz"
                    color: root.engine.sampleRate > 0 ? Theme.text : Theme.textDim
                    font.family: Type.mono

                }

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 1
                    height: 18
                    color: Theme.border
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "— samples"
                    color: Theme.textDim
                    font.family: Type.mono

                }

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 1
                    height: 18
                    color: Theme.border
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "— ms"
                    color: Theme.textDim
                    font.family: Type.mono

                }

                Tip {
                    visible: metricsHover.hovered
                    text: qsTranslate("Sonora", "Buffer size and latency are not reported by the engine yet.")
                }

                HoverHandler {
                    id: metricsHover
                }
            }

            Rectangle {
                id: presetChip

                Layout.preferredWidth: 152
                Layout.preferredHeight: 34
                radius: Theme.radiusMd
                color: presetHover.hovered ? Theme.raised : Theme.surface
                border.width: 1
                border.color: Theme.border

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 11
                    anchors.rightMargin: 9
                    spacing: 7

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTranslate("Sonora", "Preset")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 68
                        text: root.engine.presetName !== "" ? root.engine.presetName : "—"
                        color: Theme.text
                        elide: Text.ElideRight
                        font.family: Type.family
                        font.pixelSize: 12
                    }

                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: "chevron"
                        size: 13
                        color: Theme.textDim
                    }
                }

                HoverHandler {
                    id: presetHover
                    cursorShape: Qt.PointingHandCursor
                }

                Tip {
                    visible: presetHover.hovered
                    text: qsTranslate("Sonora", "Named presets and preset files arrive with the preset store in stage F3.")
                }
            }

            AppButton {
                variant: "ghost"
                iconOnly: true
                iconName: "download"
                iconSize: 17
                enabled: false
                Tip {
                    visible: parentHover.hovered
                    text: qsTranslate("Sonora", "Preset export arrives with the preset store in stage F3.")
                }
                HoverHandler {
                    id: parentHover
                }
            }

            AppButton {
                variant: "ghost"
                iconOnly: true
                iconName: "upload"
                iconSize: 17
                enabled: false
                Tip {
                    visible: importHover.hovered
                    text: qsTranslate("Sonora", "Preset import arrives with the preset store in stage F3.")
                }
                HoverHandler {
                    id: importHover
                }
            }

            AppButton {
                variant: "ghost"
                iconOnly: true
                iconName: "settings"
                iconSize: 17
                onClicked: root.settingsRequested()
            }
        }
    }
}
