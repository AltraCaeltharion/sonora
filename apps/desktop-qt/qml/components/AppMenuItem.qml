import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Menu entry restyled for Sonora. The Qt Basic delegate paints a bright
// highlight that does not belong to the dark palette, so the row background and
// the text are replaced here while keyboard navigation is kept.
MenuItem {
    id: root

    implicitHeight: 34
    leftPadding: 12
    rightPadding: 12
    spacing: 8

    contentItem: Text {
        text: root.text
        color: !root.enabled ? Theme.textDim
                             : root.highlighted ? Theme.text : Theme.textMuted
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.family: Type.family
        font.pixelSize: Type.body
    }

    background: Rectangle {
        anchors.fill: parent
        anchors.margins: 3
        radius: Theme.radiusSm
        color: root.highlighted ? Theme.accentSoft : "transparent"
        border.width: root.highlighted ? 1 : 0
        border.color: Theme.accentLine
    }
}
