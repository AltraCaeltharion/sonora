import QtQuick
import QtQuick.Controls.Basic
import io.sonora.qt

// Button with four visual variants and a visible keyboard focus ring.
// Built on Qt Quick Controls so Space/Enter, focus and accessibility work.
Button {
    id: control

    property string variant: "secondary" // primary | secondary | ghost | danger
    property string iconName: ""
    property int iconSize: 16
    property bool iconOnly: false

    implicitHeight: Theme.targetHeight
    implicitWidth: iconOnly
                     ? Theme.targetHeight
                     : Math.max(Theme.targetHeight,
                                contentRow.implicitWidth + leftPadding + rightPadding)
    leftPadding: iconOnly ? 0 : 14
    rightPadding: iconOnly ? 0 : 14
    topPadding: 0
    bottomPadding: 0

    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    font.family: Type.family
    font.pixelSize: Type.label
    font.weight: Type.weightMedium

    readonly property color foreground: {
        if (!enabled)
            return Theme.textDim;
        switch (variant) {
        case "primary":
            return Theme.accentInk;
        case "danger":
            return Theme.danger;
        case "ghost":
            return hovered || activeFocus ? Theme.text : Theme.textMuted;
        default:
            return Theme.text;
        }
    }

    contentItem: Item {
        implicitWidth: contentRow.implicitWidth
        implicitHeight: Math.max(contentRow.implicitHeight, 18)

        Row {
            id: contentRow
            anchors.centerIn: parent
            spacing: 7

            Icon {
                visible: control.iconName.length > 0
                name: control.iconName
                size: control.iconSize
                color: control.foreground
            }

            Text {
                visible: control.text.length > 0
                text: control.text
                color: control.foreground
                font: control.font
            }
        }
    }

    background: Rectangle {
        radius: Theme.radiusMd
        color: {
            if (!control.enabled)
                return Theme.surface;
            switch (control.variant) {
            case "primary":
                return control.down ? Theme.accentPressed
                                    : control.hovered ? Theme.accentHover : Theme.accent;
            case "danger":
                return control.down ? Qt.darker(Theme.dangerSoft, 1.35)
                                    : control.hovered ? Qt.rgba(1, 0.42, 0.42, 0.18)
                                                      : Theme.dangerSoft;
            case "ghost":
                return control.hovered || control.activeFocus ? Theme.raised : "transparent";
            default:
                return control.down ? Theme.well
                                    : control.hovered ? Theme.raised : Theme.surface;
            }
        }
        border.width: control.activeFocus ? 2 : 1
        border.color: {
            if (control.activeFocus)
                return control.variant === "primary" ? Theme.text : Theme.accent;
            if (control.variant === "primary")
                return "transparent";
            if (control.variant === "danger")
                return Qt.rgba(1, 0.42, 0.42, 0.38);
            if (control.variant === "ghost")
                return control.hovered ? Theme.border : "transparent";
            return Theme.border;
        }
        Behavior on color {
            ColorAnimation {
                duration: Theme.durFast
            }
        }
    }

    opacity: enabled ? 1 : 0.5
}
