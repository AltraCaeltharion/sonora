import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import io.sonora.qt 1.0

ApplicationWindow {
    id: root
    width: 980
    height: 620
    minimumWidth: 780
    minimumHeight: 480
    visible: true
    title: qsTr("Sonora — Qt bridge spike")
    color: "#111318"

    readonly property color bg: "#111318"
    readonly property color panel: "#1D2129"
    readonly property color border: "#2B303A"
    readonly property color accent: "#A6F542"
    readonly property color text: "#F2F4F5"
    readonly property color textMuted: "#9299A5"

    EngineController {
        id: engine
    }

    // F0 convenience: same action as the "Play test clip" button, reachable
    // from the keyboard so the spike can be verified without a pointer.
    Shortcut {
        sequence: "Ctrl+T"
        context: Qt.WindowShortcut
        onActivated: engine.playTestClip()
    }

    component Fact: RowLayout {
        id: fact
        property string label
        property string value
        Layout.fillWidth: true
        spacing: 12
        Label { text: fact.label; color: root.textMuted; font.pixelSize: 13 }
        Item { Layout.fillWidth: true }
        Label {
            text: fact.value
            color: root.text
            font.pixelSize: 13
            font.family: "monospace"
            elide: Text.ElideRight
        }
    }

    component Meter: Item {
        id: meterRoot
        property string label
        property real level
        Layout.fillWidth: true
        implicitHeight: 34
        ColumnLayout {
            anchors.fill: parent
            spacing: 6
            RowLayout {
                Layout.fillWidth: true
                Label { text: meterRoot.label; color: root.textMuted; font.pixelSize: 12 }
                Item { Layout.fillWidth: true }
                Label {
                    text: (meterRoot.level * 100).toFixed(1) + "%"
                    color: root.text
                    font.pixelSize: 12
                    font.family: "monospace"
                }
            }
            Rectangle {
                Layout.fillWidth: true
                height: 8
                radius: 4
                color: "#0B0D10"
                border.color: root.border
                border.width: 1
                Rectangle {
                    width: Math.max(0, Math.min(1, meterRoot.level)) * parent.width
                    height: parent.height
                    radius: 4
                    color: root.accent
                    Behavior on width { NumberAnimation { duration: 60 } }
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 28
        spacing: 20

        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            Rectangle {
                width: 38
                height: 38
                radius: 10
                color: "#141A10"
                border.color: root.accent
                border.width: 1
                Label {
                    anchors.centerIn: parent
                    text: "S"
                    color: root.accent
                    font.pixelSize: 20
                    font.bold: true
                }
            }

            ColumnLayout {
                spacing: 2
                Label {
                    text: qsTr("Sonora")
                    color: root.text
                    font.pixelSize: 22
                    font.bold: true
                }
                Label {
                    text: qsTr("Qt 6 / QML bridge spike — F0")
                    color: root.textMuted
                    font.pixelSize: 12
                }
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                radius: 999
                color: engine.running ? "#16220E" : "#241A1A"
                border.color: engine.running ? "#3E5C22" : "#5C2A2A"
                border.width: 1
                implicitWidth: statusRow.implicitWidth + 24
                implicitHeight: 32

                RowLayout {
                    id: statusRow
                    anchors.centerIn: parent
                    spacing: 8
                    Rectangle {
                        width: 8
                        height: 8
                        radius: 4
                        color: engine.running ? root.accent : "#B45353"
                    }
                    Label {
                        text: engine.running ? qsTr("Engine running") : qsTr("Engine stopped")
                        color: root.text
                        font.pixelSize: 12
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 236
            radius: 12
            color: root.panel
            border.color: root.border
            border.width: 1

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 20
                spacing: 12

                Label {
                    text: qsTr("Engine status — live, from sonora-engine")
                    color: root.text
                    font.pixelSize: 14
                    font.bold: true
                }

                Fact { label: qsTr("Chain loaded"); value: engine.chainLoaded ? qsTr("yes") : qsTr("no") }
                Fact { label: qsTr("Sample rate"); value: engine.sampleRate > 0 ? engine.sampleRate + " Hz" : "—" }
                Fact { label: qsTr("Sink"); value: engine.sink }
                Fact { label: qsTr("Source"); value: engine.source }
                Fact { label: qsTr("Microphone"); value: engine.mic.length > 0 ? engine.mic : qsTr("system default") }
                Fact { label: qsTr("Bridge frames"); value: engine.ticks.toString() }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 140
            radius: 12
            color: root.panel
            border.color: root.border
            border.width: 1

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 20
                spacing: 12

                Label {
                    text: qsTr("Output peak — real audio, queued from the worker thread")
                    color: root.text
                    font.pixelSize: 14
                    font.bold: true
                }

                Meter { label: qsTr("Left"); level: engine.peakLeft }
                Meter { label: qsTr("Right"); level: engine.peakRight }
            }
        }

        Label {
            Layout.fillWidth: true
            visible: engine.error.length > 0
            text: engine.error
            color: "#E08A8A"
            wrapMode: Text.Wrap
            font.pixelSize: 12
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            Button {
                text: engine.running ? qsTr("Engine running") : qsTr("Start engine")
                enabled: !engine.running && !engine.starting
                onClicked: engine.startEngine()
            }

            Button {
                text: qsTr("Play test clip")
                enabled: engine.running
                onClicked: engine.playTestClip()
            }

            Label {
                text: engine.lastAction
                color: root.textMuted
                font.pixelSize: 11
                elide: Text.ElideRight
                Layout.maximumWidth: 260
            }

            Item { Layout.fillWidth: true }

            Label {
                text: qsTr("Audio is processed by the Rust engine; QML only displays it.")
                color: root.textMuted
                font.pixelSize: 11
            }
        }
    }
}
