import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Custom-styled horizontal slider. The Qt Quick Controls base keeps keyboard
// interaction and accessibility; only the visuals are Sonora's.
Slider {
    id: control

    implicitWidth: 180
    implicitHeight: 28
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus

    background: Rectangle {
        x: control.leftPadding
        y: control.topPadding + control.availableHeight / 2 - height / 2
        width: control.availableWidth
        height: 4
        radius: 2
        color: Theme.well
        border.width: 1
        border.color: Theme.border

        Rectangle {
            width: Math.max(0, control.visualPosition * parent.width)
            height: parent.height
            radius: parent.radius
            color: Theme.accent
        }
    }

    handle: Rectangle {
        x: control.leftPadding + control.visualPosition
           * (control.availableWidth - width)
        y: control.topPadding + control.availableHeight / 2 - height / 2
        width: 14
        height: 14
        radius: 7
        color: control.pressed ? Theme.accent : Theme.text
        border.width: 2
        border.color: control.activeFocus ? Theme.accent : Theme.panel

        Behavior on color {
            ColorAnimation {
                duration: Theme.durFast
            }
        }
    }
}
