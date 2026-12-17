import QtQuick
import io.sonora.qt

// Base surface used by every card on the pages. Children are placed in `body`,
// which is inset by `padding`; a child that wants to size the panel should set
// `height: implicitHeight` (see SettingsPage).
Rectangle {
    id: root

    default property alias content: body.data

    property int padding: Theme.space4
    property color fill: Theme.panel
    property color line: Theme.border
    property int cornerRadius: Theme.radiusLg

    color: fill
    radius: cornerRadius
    border.width: 1
    border.color: line

    implicitWidth: body.childrenRect.width + padding * 2
    implicitHeight: body.childrenRect.height + padding * 2

    Item {
        id: body
        anchors.fill: parent
        anchors.margins: root.padding
    }
}
