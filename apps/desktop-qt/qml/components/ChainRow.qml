import QtQuick
import io.sonora.qt

// One module in the effects chain: drag handle, icon, name, description,
// enable switch and the per-module actions. All actions are wired to the engine
// by the page; this component never invents state.
Rectangle {
    id: root

    property string icon: "effects"
    property string title: ""
    property string subtitle: ""
    property string kind: "eq" // eq | limiter | extra
    property bool moduleOn: true
    property bool selected: false
    property bool removable: false

    signal toggleRequested()
    signal configureRequested()
    signal removeRequested()

    implicitHeight: 58
    radius: Theme.radiusMd
    color: selected ? Theme.accentSoft : hover.hovered ? Theme.raised : "transparent"
    border.width: 1
    border.color: selected ? Theme.accentLine : "transparent"

    Row {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 8
        spacing: 11

        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: "waveform"
            size: 13
            color: Theme.textDim
        }

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 30
            height: 30
            radius: Theme.radiusSm
            color: Theme.accentSoft

            Icon {
                anchors.centerIn: parent
                name: root.icon
                size: 16
                color: Theme.accent
            }
        }

        Column {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 150
            spacing: 2

            Text {
                width: parent.width
                text: root.title
                color: Theme.text
                elide: Text.ElideRight
                font.family: Type.family
                font.pixelSize: 13
                font.weight: Type.weightMedium
            }

            Text {
                width: parent.width
                text: root.subtitle
                color: Theme.textDim
                elide: Text.ElideRight
                font.family: Type.family
                font.pixelSize: 11
            }
        }

        Item { width: 1; height: 1 }

        AppSwitch {
            anchors.verticalCenter: parent.verticalCenter
            checked: root.moduleOn
            onToggled: root.toggleRequested()
        }

        AppButton {
            anchors.verticalCenter: parent.verticalCenter
            variant: "ghost"
            iconOnly: true
            iconName: "settings"
            iconSize: 16
            implicitHeight: 30
            implicitWidth: 30
            onClicked: root.configureRequested()
        }

        AppButton {
            anchors.verticalCenter: parent.verticalCenter
            variant: "ghost"
            iconOnly: true
            iconName: "close"
            iconSize: 14
            implicitHeight: 30
            implicitWidth: 30
            visible: root.removable
            onClicked: root.removeRequested()
        }
    }

    HoverHandler {
        id: hover
    }
}
