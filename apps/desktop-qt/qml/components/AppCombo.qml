import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Custom-styled ComboBox. The model is a plain list of strings; pages keep the
// ids in a parallel array and act in `onActivated`.
ComboBox {
    id: control

    implicitWidth: 220
    implicitHeight: Theme.targetHeight
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    font.family: Type.family
    font.pixelSize: Type.body

    leftPadding: 12
    rightPadding: 36
    topPadding: 0
    bottomPadding: 0

    contentItem: Text {
        text: control.displayText
        color: control.enabled ? Theme.text : Theme.textDim
        font: control.font
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }

    background: Rectangle {
        radius: Theme.radiusMd
        color: control.hovered || control.popup.visible ? Theme.raised : Theme.surface
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? Theme.accent : Theme.border

        Behavior on color {
            ColorAnimation {
                duration: Theme.durFast
            }
        }
    }

    indicator: Icon {
        x: control.width - width - 12
        y: (control.height - height) / 2
        name: "chevron"
        size: 16
        color: control.popup.visible ? Theme.accent : Theme.textMuted
    }

    delegate: ItemDelegate {
        id: entry

        required property int index
        required property string modelData

        width: control.width - 8
        height: 34
        text: modelData
        highlighted: control.highlightedIndex === index

        contentItem: Text {
            leftPadding: 8
            text: entry.text
            color: entry.highlighted ? Theme.text : Theme.textMuted
            font.family: Type.family
            font.pixelSize: Type.body
            verticalAlignment: Text.AlignVCenter
        }

        background: Rectangle {
            radius: Theme.radiusSm
            color: entry.highlighted ? Theme.accentSoft : "transparent"
        }
    }

    popup: Popup {
        y: control.height + 6
        width: control.width
        implicitHeight: Math.min(contentItem.implicitHeight + 8, 320)
        padding: 4
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

        background: Rectangle {
            color: Theme.panel
            radius: Theme.radiusMd
            border.width: 1
            border.color: Theme.borderStrong
        }

        contentItem: ListView {
            clip: true
            implicitHeight: contentHeight
            model: control.delegateModel
            currentIndex: control.highlightedIndex
            boundsBehavior: Flickable.StopAtBounds

            ScrollBar.vertical: ScrollBar {
                policy: ScrollBar.AsNeeded

                contentItem: Rectangle {
                    implicitWidth: 6
                    radius: 3
                    color: Theme.border
                }

                background: Item {}
            }
        }
    }
}
