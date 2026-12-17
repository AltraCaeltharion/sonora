import QtQuick
import io.sonora.qt

// Centred placeholder for pages that are not built yet. The body text explains
// what is coming and why, instead of leaving dead controls on screen.
Item {
    id: root

    property string iconName: "effects"
    property string title: ""
    property string body: ""
    default property alias extra: extraColumn.data

    implicitWidth: 420
    implicitHeight: column.implicitHeight

    Column {
        id: column
        anchors.centerIn: parent
        width: Math.min(root.width - 48, 460)
        spacing: 12

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 56
            height: 56
            radius: 18
            color: Theme.accentSoft
            border.width: 1
            border.color: Theme.accentLine

            Icon {
                anchors.centerIn: parent
                name: root.iconName
                size: 24
                color: Theme.accent
            }
        }

        Text {
            width: parent.width
            visible: text.length > 0
            text: root.title
            horizontalAlignment: Text.AlignHCenter
            color: Theme.text
            font.family: Type.family
            font.pixelSize: Type.heading
            font.weight: Type.weightSemiBold
        }

        Text {
            width: parent.width
            visible: text.length > 0
            text: root.body
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            color: Theme.textMuted
            font.family: Type.family
            font.pixelSize: Type.body
            lineHeight: 1.45
        }

        Column {
            id: extraColumn
            width: parent.width
            spacing: 8
        }
    }
}
