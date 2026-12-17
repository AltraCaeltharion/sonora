import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt

// Help and short operating guides. Written for the current build, so nothing
// here promises a feature that is not connected yet.
Item {
    id: page

    required property EngineController engine

    signal navigate(string id)

    readonly property var topics: [
        {
            "icon": "play",
            "title": qsTranslate("Sonora", "Getting started"),
            "body": qsTranslate("Sonora", "Sonora runs beside PipeWire. Start the application, wait for the engine pill to read Running, then open Effects or Soundboard. Your existing applications keep using their normal devices.")
        },
        {
            "icon": "mic",
            "title": qsTranslate("Sonora", "Audio setup"),
            "body": qsTranslate("Sonora", "The engine captures your microphone and publishes sonora.effects.input and sonora.effects.output. Pick Sonora as the microphone in your chat application to hear the processed voice.")
        },
        {
            "icon": "effects",
            "title": qsTranslate("Sonora", "Effects"),
            "body": qsTranslate("Sonora", "The Output chain shapes what other applications receive; the Input chain shapes your own microphone. Bypass All compares the processed signal with the dry one. The full editor arrives in stage F3.")
        },
        {
            "icon": "soundboard",
            "title": qsTranslate("Sonora", "Soundboard"),
            "body": qsTranslate("Sonora", "Pads play short clips into the same processed bus, so listeners hear them with the same effects as your voice. Import WAV, MP3, OGG or FLAC files. The pad grid and editor arrive in stage F7.")
        },
        {
            "icon": "alert",
            "title": qsTranslate("Sonora", "Troubleshooting"),
            "body": qsTranslate("Sonora", "If the pill reads Stopped, check that PipeWire is running and that the Sonora nodes exist in pw-cli ls Node. The last engine error is shown in Preferences → Advanced.")
        }
    ]

    Flickable {
        id: scroller

        anchors.fill: parent
        contentWidth: width
        contentHeight: content.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: content

            width: scroller.width - 2
            height: implicitHeight
            spacing: 14

            Panel {
                Layout.fillWidth: true
                padding: 18

                ColumnLayout {
                    width: parent.width
                    height: implicitHeight
                    spacing: 6

                    Text {
                        text: qsTranslate("Sonora", "Help and guides")
                        color: Theme.text
                        font.family: Type.family
                        font.pixelSize: Type.heading
                        font.weight: Type.weightSemiBold
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Short, practical notes for the current Qt build. The migration plan tracks what is still on the way.")
                        color: Theme.textMuted
                        wrapMode: Text.WordWrap
                        font.family: Type.family
                        font.pixelSize: Type.body
                    }
                }
            }

            Repeater {
                model: page.topics

                Panel {
                    required property var modelData

                    Layout.fillWidth: true
                    padding: 16

                    RowLayout {
                        width: parent.width
                        height: implicitHeight
                        spacing: 13

                        Rectangle {
                            Layout.preferredWidth: 34
                            Layout.preferredHeight: 34
                            Layout.alignment: Qt.AlignTop
                            radius: Theme.radiusMd
                            color: Theme.accentSoft
                            border.width: 1
                            border.color: Theme.accentLine

                            Icon {
                                anchors.centerIn: parent
                                name: modelData.icon
                                size: 17
                                color: Theme.accent
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 4

                            Text {
                                text: modelData.title
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            Text {
                                Layout.fillWidth: true
                                text: modelData.body
                                color: Theme.textMuted
                                wrapMode: Text.WordWrap
                                font.family: Type.family
                                font.pixelSize: Type.body
                                lineHeight: 1.45
                            }
                        }
                    }
                }
            }
        }
    }
}
