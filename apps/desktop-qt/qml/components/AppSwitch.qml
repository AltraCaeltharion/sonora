import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Compact toggle switch. A label is placed next to it by the page, so the
// control itself stays 42×24 and can be aligned in a row.
Switch {
    id: control

    implicitWidth: 42
    implicitHeight: 24
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    spacing: 0

    indicator: Rectangle {
        implicitWidth: 42
        implicitHeight: 24
        x: control.leftPadding
        y: control.topPadding + (control.availableHeight - height) / 2
        radius: 12

        color: control.checked ? Theme.accent : Theme.well
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? Theme.accent
                                          : control.checked ? Theme.accent : Theme.border

        Rectangle {
            x: control.checked ? parent.width - width - 3 : 3
            y: 3
            width: 18
            height: 18
            radius: 9
            color: control.checked ? Theme.accentInk : Theme.textMuted

            Behavior on x {
                NumberAnimation {
                    duration: Theme.durBase
                    easing: Easing.OutCubic
                }
            }
        }

        Behavior on color {
            ColorAnimation {
                duration: Theme.durFast
            }
        }
    }

    contentItem: Item {}
}
