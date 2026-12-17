import QtQuick
import io.sonora.qt

// Compact quick-action row used in the Home panel.
Rectangle {
    id: root

    property string icon: "settings"
    property string label: ""

    signal activated()

    implicitHeight: 44
    radius: Theme.radiusMd
    color: hover.hovered ? Theme.raised : Theme.surface
    border.width: 1
    border.color: Theme.border

    Behavior on color {
        ColorAnimation {
            duration: Theme.durFast
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.activated()
    }

    Rectangle {
        x: 10
        anchors.verticalCenter: parent.verticalCenter
        width: 28
        height: 28
        radius: Theme.radiusSm
        color: Theme.accentSoft

        Icon {
            anchors.centerIn: parent
            name: root.icon
            size: 15
            color: Theme.accent
        }
    }

    Text {
        anchors.verticalCenter: parent.verticalCenter
        x: 48
        width: parent.width - 76
        text: root.label
        color: Theme.text
        elide: Text.ElideRight
        font.family: Type.family
        font.pixelSize: 12
        font.weight: Type.weightMedium
    }

    Icon {
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        name: "chevronRight"
        size: 13
        color: Theme.textDim
    }

    HoverHandler {
        id: hover
    }
}
