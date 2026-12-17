import QtQuick
import io.sonora.qt
import io.sonora.core

// 184 px navigation rail from the reference design: brand lock-up on top, five
// destinations, then About/Help and the live engine state at the bottom.
// Pages live in a StackLayout, so switching never destroys a page.
Rectangle {
    id: root

    required property EngineController engine
    property string current: "home"

    signal navigate(string id)

    implicitWidth: Theme.sidebarWidth
    color: Theme.sidebar

    Rectangle {
        anchors.right: parent.right
        width: 1
        height: parent.height
        color: Theme.border
    }

    Column {
        id: nav

        anchors.top: parent.top
        anchors.topMargin: 20
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width - 20
        spacing: 26

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 8
            spacing: 9

            Logo {
                anchors.verticalCenter: parent.verticalCenter
                size: 24
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "SONORA"
                color: Theme.text
                font.family: Type.family
                font.pixelSize: 15
                font.weight: Type.weightBold
                font.letterSpacing: 3.6
            }
        }

        Column {
            width: parent.width
            spacing: 3

            Repeater {
                model: [
                    { "id": "home", "icon": "home", "label": qsTranslate("Sonora", "Home") },
                    { "id": "effects", "icon": "effects", "label": qsTranslate("Sonora", "Effects") },
                    { "id": "soundboard", "icon": "soundboard", "label": qsTranslate("Sonora", "Soundboard") },
                    { "id": "devices", "icon": "devices", "label": qsTranslate("Sonora", "Devices") },
                    { "id": "settings", "icon": "settings", "label": qsTranslate("Sonora", "Settings") }
                ]

                delegate: Item {
                    id: navItem

                    required property var modelData

                    readonly property bool selected: root.current === modelData.id

                    width: nav.width
                    height: 44
                    activeFocusOnTab: true

                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusMd
                        color: navItem.selected ? Theme.accentSoft
                                               : hover.hovered ? Qt.rgba(1, 1, 1, 0.035)
                                                               : "transparent"

                        Behavior on color {
                            ColorAnimation {
                                duration: Theme.durFast
                            }
                        }
                    }

                    Rectangle {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: 3
                        height: 22
                        radius: 2
                        color: Theme.accent
                        visible: navItem.selected
                    }

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 1
                        radius: Theme.radiusMd
                        color: "transparent"
                        border.width: 2
                        border.color: Theme.accent
                        visible: navItem.activeFocus
                    }

                    Row {
                        anchors.left: parent.left
                        anchors.leftMargin: 15
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 11

                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: navItem.modelData.icon
                            size: 19
                            color: navItem.selected ? Theme.accent : Theme.textMuted
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: navItem.modelData.label
                            color: navItem.selected ? Theme.text : Theme.textMuted
                            font.family: Type.family
                            font.pixelSize: 13
                            font.weight: navItem.selected ? Type.weightSemiBold
                                                          : Type.weightMedium
                        }
                    }

                    HoverHandler {
                        id: hover
                        cursorShape: Qt.PointingHandCursor
                    }

                    TapHandler {
                        onTapped: root.navigate(navItem.modelData.id)
                    }

                    Keys.onSpacePressed: root.navigate(navItem.modelData.id)
                    Keys.onReturnPressed: root.navigate(navItem.modelData.id)
                    Keys.onEnterPressed: root.navigate(navItem.modelData.id)
                }
            }
        }
    }

    Column {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width - 20
        spacing: 3

        Repeater {
            model: [
                { "id": "about", "icon": "about", "label": qsTranslate("Sonora", "About") },
                { "id": "help", "icon": "help", "label": qsTranslate("Sonora", "Help") }
            ]

            delegate: Item {
                id: footItem

                required property var modelData

                readonly property bool selected: root.current === modelData.id

                width: nav.width
                height: 40
                activeFocusOnTab: true

                Accessible.role: Accessible.Button
                Accessible.name: modelData.label

                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusMd
                    color: footItem.selected ? Theme.accentSoft
                                            : footHover.hovered ? Qt.rgba(1, 1, 1, 0.035)
                                                                : "transparent"
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: Theme.radiusMd
                    color: "transparent"
                    border.width: 2
                    border.color: Theme.accent
                    visible: footItem.activeFocus
                }

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 15
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 11

                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: footItem.modelData.icon
                        size: 17
                        color: footItem.selected ? Theme.accent : Theme.textDim
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: footItem.modelData.label
                        color: footItem.selected ? Theme.text : Theme.textMuted
                        font.family: Type.family
                        font.pixelSize: 12
                    }
                }

                HoverHandler {
                    id: footHover
                    cursorShape: Qt.PointingHandCursor
                }

                TapHandler {
                    onTapped: root.navigate(footItem.modelData.id)
                }

                Keys.onSpacePressed: root.navigate(footItem.modelData.id)
                Keys.onReturnPressed: root.navigate(footItem.modelData.id)
            }
        }

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width - 16
            height: 1
            color: Theme.border
        }

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.right: parent.right
            anchors.rightMargin: 10
            height: 26
            spacing: 7

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 6
                height: 6
                radius: 3
                color: root.engine.running ? Theme.accent : Theme.textDim
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: root.engine.running ? qsTranslate("Sonora", "engine live")
                                          : qsTranslate("Sonora", "engine offline")
                color: Theme.textDim
                font.family: Type.family
                font.pixelSize: 10
            }
        }

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10
            spacing: 6

            Text {
                text: "Qt " + Preferences.qtVersion.split(".").slice(0, 2).join(".")
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 9
            }

            Text {
                text: "·"
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 9
            }

            Text {
                text: "v" + Preferences.appVersion
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 9
            }
        }
    }
}
