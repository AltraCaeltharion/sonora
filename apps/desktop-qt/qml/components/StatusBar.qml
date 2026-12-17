import QtQuick
import QtQuick.Layouts
import io.sonora.qt

// Persistent bottom status bar: real input/output meters, engine state and the
// real master gain. Buffer/latency are marked as unavailable instead of being
// invented.
Rectangle {
    id: root

    required property EngineController engine

    implicitHeight: Theme.footerHeight
    color: Theme.surface

    Rectangle {
        anchors.top: parent.top
        width: parent.width
        height: 1
        color: Theme.border
    }

    function dbText(level) {
        if (!(level > 0.0005))
            return "−∞ dB";
        return (20 * Math.log10(level)).toFixed(1) + " dB";
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 22
        anchors.rightMargin: 22
        spacing: 18

        RowLayout {
            Layout.preferredWidth: 250
            spacing: 9

            Text {
                text: qsTranslate("Sonora", "Input")
                color: Theme.textMuted
                font.family: Type.family
                font.pixelSize: 11
                font.weight: Type.weightMedium
            }

            LevelMeter {
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                level: root.engine.micLeft
            }

            Text {
                Layout.preferredWidth: 62
                text: root.dbText(root.engine.micLeft)
                horizontalAlignment: Text.AlignRight
                color: Theme.textMuted
                font.family: Type.mono

            }
        }

        Rectangle {
            width: 1
            height: 24
            color: Theme.border
        }

        RowLayout {
            Layout.preferredWidth: 250
            spacing: 9

            Text {
                text: qsTranslate("Sonora", "Output")
                color: Theme.textMuted
                font.family: Type.family
                font.pixelSize: 11
                font.weight: Type.weightMedium
            }

            LevelMeter {
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                level: Math.max(root.engine.peakLeft, root.engine.peakRight)
            }

            Text {
                Layout.preferredWidth: 62
                text: root.dbText(Math.max(root.engine.peakLeft, root.engine.peakRight))
                horizontalAlignment: Text.AlignRight
                color: Theme.textMuted
                font.family: Type.mono

            }
        }

        Rectangle {
            width: 1
            height: 24
            color: Theme.border
        }

        RowLayout {
            Layout.preferredWidth: 120
            spacing: 7

            Icon {
                name: "waveform"
                size: 15
                color: Theme.textDim
            }

            Text {
                text: qsTranslate("Sonora", "Latency")
                color: Theme.textDim
                font.family: Type.family
                font.pixelSize: 11
            }

            Text {
                text: "— ms"
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 11
            }
        }

        Item {
            Layout.fillWidth: true
        }

        RowLayout {
            spacing: 7

            Rectangle {
                width: 6
                height: 6
                radius: 3
                color: root.engine.running ? Theme.accent : Theme.danger
            }

            Text {
                text: qsTranslate("Sonora", "Audio Engine") + ": "
                      + (root.engine.running ? qsTranslate("Sonora", "Running")
                                             : qsTranslate("Sonora", "Stopped"))
                color: Theme.textMuted
                font.family: Type.family
                font.pixelSize: 11
            }
        }

        RowLayout {
            Layout.preferredWidth: 200
            spacing: 8

            Icon {
                name: "volume"
                size: 16
                color: Theme.textMuted
            }

            AppSlider {
                id: volume

                Layout.fillWidth: true
                implicitHeight: 26
                from: 0
                to: 1
                stepSize: 0.01
                value: 1

                Component.onCompleted: value = root.engine.master
                Connections {
                    target: root.engine
                    function onMasterChanged() {
                        if (!volume.pressed)
                            volume.value = root.engine.master;
                    }
                }
                onMoved: root.engine.requestMaster(value)
            }

            Text {
                Layout.preferredWidth: 38
                text: Math.round(volume.value * 100) + "%"
                horizontalAlignment: Text.AlignRight
                color: Theme.text
                font.family: Type.mono

            }
        }
    }
}
