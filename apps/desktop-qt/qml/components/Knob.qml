import QtQuick
import io.sonora.qt

// Rotary control for later plugin editors: drag vertically (Shift = fine),
// mouse wheel, arrow keys, double click to reset. The arc is drawn from the
// real value, not animated decoration.
Item {
    id: root

    property real value: 0.5
    property real from: 0
    property real to: 1
    property real defaultValue: 0.5
    property string suffix: ""
    property int decimals: 2
    property color tintColor: Theme.accent
    property color trackColor: Theme.border
    property color hubColor: Theme.panel

    signal moved(real value)

    implicitWidth: 64
    implicitHeight: 64
    activeFocusOnTab: true

    readonly property real ratio: {
        if (to === from)
            return 0;
        return Math.max(0, Math.min(1, (value - from) / (to - from)));
    }
    readonly property string display: {
        const text = Math.abs(value) >= 100 ? value.toFixed(0)
                                           : value.toFixed(decimals);
        return text + suffix;
    }

    function setValue(next: real) {
        const clamped = Math.max(from, Math.min(to, next));
        if (clamped === value)
            return;
        value = clamped;
        moved(value);
    }

    Canvas {
        id: canvas
        anchors.fill: parent
        antialiasing: true

        Connections {
            target: root
            function onRatioChanged() {
                canvas.requestPaint();
            }
            function onTintColorChanged() {
                canvas.requestPaint();
            }
            function onTrackColorChanged() {
                canvas.requestPaint();
            }
            function onHubColorChanged() {
                canvas.requestPaint();
            }
            function onActiveFocusChanged() {
                canvas.requestPaint();
            }
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.reset();
            const cx = width / 2;
            const cy = height / 2;
            const radius = Math.min(width, height) / 2 - 6;
            const start = Math.PI * 0.75;
            const span = Math.PI * 1.5;

            ctx.lineCap = "round";
            ctx.lineWidth = 4;
            ctx.strokeStyle = root.trackColor;
            ctx.beginPath();
            ctx.arc(cx, cy, radius, start, start + span);
            ctx.stroke();

            if (root.ratio > 0.001) {
                ctx.strokeStyle = root.tintColor;
                ctx.beginPath();
                ctx.arc(cx, cy, radius, start, start + span * root.ratio);
                ctx.stroke();
            }

            ctx.beginPath();
            ctx.arc(cx, cy, radius - 7, 0, Math.PI * 2);
            ctx.fillStyle = root.hubColor;
            ctx.fill();
            ctx.lineWidth = 1;
            ctx.strokeStyle = root.activeFocus ? root.tintColor : Theme.borderStrong;
            ctx.stroke();

            const angle = start + span * root.ratio;
            ctx.beginPath();
            ctx.lineWidth = 2.4;
            ctx.strokeStyle = root.tintColor;
            ctx.moveTo(cx + Math.cos(angle) * (radius - 14),
                       cy + Math.sin(angle) * (radius - 14));
            ctx.lineTo(cx + Math.cos(angle) * (radius - 6),
                       cy + Math.sin(angle) * (radius - 6));
            ctx.stroke();
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height / 2 + 3
        text: root.display
        color: Theme.textMuted
        font.family: Type.mono
        font.pixelSize: 9
    }

    MouseArea {
        id: drag
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.SizeVerCursor

        property real lastY: 0

        onPressed: (mouse) => {
            lastY = mouse.y;
            root.forceActiveFocus();
        }
        onPositionChanged: (mouse) => {
            if (!drag.pressed)
                return;
            const delta = lastY - mouse.y;
            lastY = mouse.y;
            const fine = (mouse.modifiers & Qt.ShiftModifier) !== 0 ? 0.2 : 1;
            const step = (root.to - root.from) * (delta / 180) * fine;
            root.setValue(root.value + step);
        }
        onDoubleClicked: root.setValue(root.defaultValue)
    }

    WheelHandler {
        onWheel: (event) => {
            const fine = (event.modifiers & Qt.ShiftModifier) !== 0 ? 0.2 : 1;
            const step = (root.to - root.from) * 0.02 * fine
                         * (event.angleDelta.y > 0 ? 1 : -1);
            root.setValue(root.value + step);
        }
    }

    Keys.onUpPressed: root.setValue(root.value + (root.to - root.from) / 100)
    Keys.onDownPressed: root.setValue(root.value - (root.to - root.from) / 100)
    Keys.onLeftPressed: root.setValue(root.value - (root.to - root.from) / 100)
    Keys.onRightPressed: root.setValue(root.value + (root.to - root.from) / 100)
}
