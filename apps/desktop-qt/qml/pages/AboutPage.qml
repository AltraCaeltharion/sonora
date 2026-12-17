import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt
import io.sonora.core

// About: brand, version and the real runtime facts (no invented build hashes).
Item {
    id: page

    required property EngineController engine

    signal navigate(string id)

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
                padding: 26

                ColumnLayout {
                    width: parent.width
                    height: implicitHeight
                    spacing: 12

                    Logo {
                        Layout.alignment: Qt.AlignHCenter
                        size: 58
                    }

                    Text {
                        Layout.fillWidth: true
                        text: "SONORA"
                        color: Theme.text
                        horizontalAlignment: Text.AlignHCenter
                        font.family: Type.family
                        font.pixelSize: 27
                        font.weight: Type.weightBold
                        font.letterSpacing: 7
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Feel the Sound. Control It.")
                        color: Theme.accent
                        horizontalAlignment: Text.AlignHCenter
                        font.family: Type.family
                        font.pixelSize: 13
                        font.letterSpacing: 0.4
                    }

                    Text {
                        Layout.fillWidth: true
                        Layout.maximumWidth: 560
                        Layout.alignment: Qt.AlignHCenter
                        text: qsTranslate("Sonora", "Sonora is a PipeWire effects chain and soundboard written in Rust, with a Qt 6 interface.")
                        color: Theme.textMuted
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        font.family: Type.family
                        font.pixelSize: Type.body
                        lineHeight: 1.45
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "Version")
                        value: "v" + Preferences.appVersion
                        mono: true
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "License")
                        value: "GPL-3.0-or-later"
                        mono: true
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "Platform")
                        value: Preferences.platform + " · " + Preferences.desktopEnvironment
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "Qt version")
                        value: Preferences.qtVersion
                        mono: true
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "Operating system")
                        value: Preferences.osName
                    }

                    FactRow {
                        label: qsTranslate("Sonora", "Kernel")
                        value: Preferences.kernelVersion
                        mono: true
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        AppButton {
                            text: qsTranslate("Sonora", "Preferences")
                            iconName: "settings"
                            onClicked: page.navigate("settings")
                        }

                        AppButton {
                            text: qsTranslate("Sonora", "Help")
                            iconName: "help"
                            onClicked: page.navigate("help")
                        }

                        Item {
                            Layout.fillWidth: true
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Public repository links will appear here once the project has a remote.")
                        color: Theme.textDim
                        wrapMode: Text.WordWrap
                        font.family: Type.family
                        font.pixelSize: 11
                    }
                }
            }
        }
    }
}
