import QtQuick
import io.sonora.qt

// Horizontal peak meter driven by a linear amplitude (0…1). The visual scale is
// dBFS from −60 to 0, so quiet speech still moves the bar. The gradient is
// anchored to the full track and clipped, so its colours mean absolute level.
Item {
    id: root

    property real level: 0
    property color accentColor: Theme.accent

    implicitWidth: 120
    implicitHeight: 10

    property real shown: {
        if (!(level > 0.0005))
            return 0;
        const db = 20 * Math.log10(level);
        return Math.max(0, Math.min(1, (db + 60) / 60));
    }

    Behavior on shown {
        NumberAnimation {
            duration: Theme.reducedMotion ? 0 : 90
            easing: Easing.OutCubic
        }
    }

    Rectangle {
        id: track
        anchors.fill: parent
        radius: height / 2
        color: Theme.well
        border.width: 1
        border.color: Theme.border

        Item {
            width: Math.max(0, track.width * root.shown)
            height: parent.height
            clip: true

            Rectangle {
                width: track.width
                height: track.height
                radius: track.radius
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop {
                        position: 0.0
                        color: root.accentColor
                    }
                    GradientStop {
                        position: 0.72
                        color: Qt.lighter(root.accentColor, 1.18)
                    }
                    GradientStop {
                        position: 0.9
                        color: Theme.warning
                    }
                    GradientStop {
                        position: 1.0
                        color: Theme.danger
                    }
                }
            }
        }
    }
}
