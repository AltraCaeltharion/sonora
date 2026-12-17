import QtQuick
import QtQuick.Layouts
import io.sonora.qt

// Label on the left, value on the right. Used by the engine and about panels.
RowLayout {
    id: root

    property string label: ""
    property string value: ""
    property bool mono: false
    property color valueColor: Theme.text

    Layout.fillWidth: true
    spacing: 16

    Text {
        Layout.fillWidth: true
        text: root.label
        color: Theme.textMuted
        font.family: Type.family
        font.pixelSize: Type.body
        wrapMode: Text.Wrap
    }

    Text {
        Layout.maximumWidth: 380
        text: root.value
        color: root.valueColor
        horizontalAlignment: Text.AlignRight
        elide: Text.ElideMiddle
        font.family: root.mono ? Type.mono : Type.family
        font.pixelSize: Type.body
    }
}
