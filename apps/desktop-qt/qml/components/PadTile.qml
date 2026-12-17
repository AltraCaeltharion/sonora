import QtQuick
import io.sonora.qt

// One soundboard pad. Colour comes from the pad's stored slot, so the grid
// keeps the user's palette after a restart.
Rectangle {
    id: root

    property string title: ""
    property real duration: 0
    property int slot: 0
    property bool selected: false
    property bool playing: false
    property string hotkey: ""

    signal activated()
    signal selectRequested()

    readonly property color slotColor: {
        const palette = ["#8BEA35", "#5AB0FF", "#B18CFF", "#FFC46B", "#FF7A9C",
                         "#4ED6C0", "#FF9F5A", "#9BE564", "#7FA7FF", "#E37CD6"];
        return palette[Math.abs(slot) % palette.length];
    }

    implicitHeight: 158
    radius: Theme.radiusLg
    color: selected ? Theme.accentSoft : hover.hovered ? Theme.raised : Theme.panel
    border.width: selected ? 2 : 1
    border.color: selected ? Theme.accent : Theme.border

    Behavior on color {
        ColorAnimation { duration: Theme.durFast }
    }

    function durationText() {
        const total = Math.max(0, Math.round(root.duration));
        const minutes = Math.floor(total / 60);
        const seconds = total % 60;
        return String(minutes).padStart(2, "0") + ":"
             + String(seconds).padStart(2, "0");
    }

    Rectangle {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: -18
        width: 66
        height: 66
        radius: 33
        color: Qt.rgba(root.slotColor.r, root.slotColor.g, root.slotColor.b, 0.10)

        Icon {
            anchors.centerIn: parent
            name: root.playing ? "volume" : "play"
            size: 30
            color: root.slotColor
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: duration.bottom
        anchors.bottomMargin: 22
        width: parent.width - 20
        text: root.title
        color: Theme.text
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
        font.family: Type.family
        font.pixelSize: 12
        font.weight: Type.weightSemiBold
    }

    Text {
        id: duration

        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        text: root.durationText()
        color: Theme.textDim
        font.family: Type.mono
        font.pixelSize: 10
    }

    Rectangle {
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.margins: 10
        width: Math.max(30, hotkeyText.implicitWidth + 10)
        height: 18
        radius: 9
        color: Theme.well
        visible: root.hotkey.length > 0

        Text {
            id: hotkeyText
            anchors.centerIn: parent
            text: root.hotkey
            color: Theme.textMuted
            font.family: Type.mono
            font.pixelSize: 9
        }
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }

    TapHandler {
        onTapped: {
            root.selectRequested();
            root.activated();
        }
    }
}
