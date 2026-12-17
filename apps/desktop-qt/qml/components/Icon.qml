import QtQuick
import QtQuick.Shapes

// Compact line-icon set drawn from SVG path data. Shape paths keep one colour
// per state, stay crisp at any DPI and do not depend on the system icon theme.
Item {
    id: root

    property string name: ""
    property color color: Theme.text
    property int size: 20
    property real strokeWidth: 1.7
    property bool filled: false

    implicitWidth: size
    implicitHeight: size
    visible: name.length > 0

    Shape {
        width: 24
        height: 24
        scale: root.size / 24
        transformOrigin: Item.TopLeft
        antialiasing: true

        ShapePath {
            strokeColor: root.filled ? "transparent" : root.color
            fillColor: root.filled ? root.color : "transparent"
            strokeWidth: root.strokeWidth
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: root.pathFor(root.name)
            }
        }
    }

    function pathFor(name: string): string {
        switch (name) {
        case "home":
            return "M4 10.4 12 4l8 6.4V19a1 1 0 0 1-1 1h-4.2v-6H9.2v6H5a1 1 0 0 1-1-1z";
        case "waveform":
            return "M3 12h1.6l1.5-4.4 2.1 8.8L11 4.6l2.7 14.2 1.8-9.4 1.4 5.2H21";
        case "effects":
            return "M4 7h10 M18 7h2 M4 17h4 M12 17h8 M13.8 7a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0 M7.8 17a2.2 2.2 0 1 0 4.4 0a2.2 2.2 0 1 0-4.4 0";
        case "soundboard":
            return "M6 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z M15 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z M6 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2z M15 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2z";
        case "devices":
            return "M9 3h6a3 3 0 0 1 3 3v12a3 3 0 0 1-3 3H9a3 3 0 0 1-3-3V6a3 3 0 0 1 3-3z M8.8 14a3.2 3.2 0 1 0 6.4 0a3.2 3.2 0 1 0-6.4 0 M9 7h6";
        case "streams":
            return "M4 10v4h3l4 3V7l-4 3H4Z M15 9.5a4 4 0 0 1 0 5 M17.6 7a7.2 7.2 0 0 1 0 10";
        case "routing":
            return "M3.6 6a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0 M15.6 18a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0 M15.6 6a2.4 2.4 0 1 0 4.8 0a2.4 2.4 0 1 0-4.8 0 M8.4 6h7.2 M6 8.4v9.2l9.4-9.4";
        case "settings":
            return "M9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0 M12 3.6v2.2 M12 18.2v2.2 M20.4 12h-2.2 M5.8 12H3.6 M18 6l-1.6 1.6 M7.6 16.4 6 18 M18 18l-1.6-1.6 M7.6 7.6 6 6";
        case "about":
            return "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M12 11v5 M12 7.8h.01";
        case "help":
            return "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M9.4 9.4a2.6 2.6 0 1 1 3.5 2.4c-.7.3-.9.9-.9 1.7 M12 17h.01";
        case "volume":
            return "M4 10v4h3l4 3V7l-4 3H4Z M15.4 9.4a4 4 0 0 1 0 5.2 M17.9 6.9a7.2 7.2 0 0 1 0 10.2";
        case "mic":
            return "M12 3.5a2.8 2.8 0 0 1 2.8 2.8v4.4a2.8 2.8 0 0 1-5.6 0V6.3A2.8 2.8 0 0 1 12 3.5Z M5.5 11a6.5 6.5 0 0 0 13 0 M12 17.5V21";
        case "headphones":
            return "M4 15v-3a8 8 0 0 1 16 0v3 M4 14.5A1.5 1.5 0 0 1 5.5 13H7v6H5.5A1.5 1.5 0 0 1 4 17.5z M20 14.5A1.5 1.5 0 0 0 18.5 13H17v6h1.5a1.5 1.5 0 0 0 1.5-1.5z";
        case "chevron":
            return "M6 9l6 6 6-6";
        case "chevronRight":
            return "M9 6l6 6-6 6";
        case "check":
            return "M5 13l4 4L19 7";
        case "alert":
            return "M12 3l9 17H3z M12 9v5 M12 17h.01";
        case "reset":
            return "M3.5 12a8.5 8.5 0 1 0 2.7-6.2 M3 4v5h5";
        case "play":
            return "M8 5v14l11-7z";
        case "close":
            return "M6 6l12 12 M18 6L6 18";
        case "download":
            return "M12 4v10 M8 11l4 4 4-4 M5 19h14";
        case "upload":
            return "M12 20V10 M8 13l4-4 4 4 M5 5h14";
        case "search":
            return "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14 M16.4 16.4L21 21";
        case "plus":
            return "M12 5v14 M5 12h14";
        case "star":
            return "M12 4l2.4 5 5.6.7-4.1 3.8 1.1 5.5L12 16.2 7 19l1.1-5.5L4 9.7 9.6 9z";
        case "cpu":
            return "M8 8h8v8H8z M4 9h4 M4 15h4 M16 9h4 M16 15h4 M9 4v4 M15 4v4 M9 16v4 M15 16v4";
        case "external":
            return "M14 4h6v6 M20 4l-8 8 M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5";
        default:
            return "";
        }
    }
}
