import QtQuick
import io.sonora.qt

// Dashboard card used on Home. Header (icon + title + chevron) is fixed; pages
// put their real facts in the default `content` slot.
Rectangle {
    id: root

    property string icon: "home"
    property string title: ""
    property color accentColor: Theme.accent

    default property alias content: body.data

    signal activated()

    implicitWidth: 1
    implicitHeight: 126
    radius: Theme.radiusLg
    color: hover.hovered ? Theme.raised : Theme.panel
    border.width: 1
    border.color: hover.hovered ? Theme.borderStrong : Theme.border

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
        id: iconTile

        x: 15
        y: 15
        width: 34
        height: 34
        radius: Theme.radiusMd
        color: Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.10)

        Icon {
            anchors.centerIn: parent
            name: root.icon
            size: 18
            color: root.accentColor
        }
    }

    Text {
        x: 59
        y: 24
        width: parent.width - 90
        text: root.title
        color: Theme.text
        elide: Text.ElideRight
        font.family: Type.family
        font.pixelSize: Type.title
        font.weight: Type.weightSemiBold
    }

    Icon {
        anchors.right: parent.right
        anchors.rightMargin: 15
        y: 24
        name: "chevronRight"
        size: 15
        color: Theme.textDim
    }

    Item {
        id: body

        x: 15
        y: 60
        width: parent.width - 30
        height: parent.height - 72
    }

    HoverHandler {
        id: hover
    }
}
