import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Styled tooltip. Use as a child and call `show(text)` / `hide()`, or attach it
// to a hover handler. Kept separate from Qt's default tooltip so the palette is
// consistent with the rest of the UI.
ToolTip {
    id: root

    delay: 450
    timeout: 4500
    padding: 8
    font.family: Type.family
    font.pixelSize: Type.label

    background: Rectangle {
        color: Theme.panel
        radius: Theme.radiusSm
        border.width: 1
        border.color: Theme.borderStrong
    }

    contentItem: Text {
        text: root.text
        color: Theme.text
        font: root.font
        wrapMode: Text.WordWrap
    }
}
