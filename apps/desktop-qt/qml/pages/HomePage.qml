import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt
import io.sonora.core

// Home dashboard, reconstructed from the reference sheet with real engine data:
// status, sample rate, devices, active modules, pad count, output/input level
// history, current preset and system facts.
Item {
    id: page

    required property EngineController engine

    signal navigate(string id)

    readonly property int barCount: 44
    property var levels: Array(44).fill(0)
    property bool visualiseInput: false

    Timer {
        interval: 40
        repeat: true
        running: page.visible
        onTriggered: {
            const level = page.visualiseInput
                        ? page.engine.micLeft
                        : Math.max(page.engine.peakLeft, page.engine.peakRight);
            const next = page.levels.slice(1);
            next.push(level);
            page.levels = next;
        }
    }

    function barHeight(level, plotHeight) {
        if (!(level > 0.0004))
            return 2;
        const db = 20 * Math.log10(level);
        const norm = Math.max(0, Math.min(1, (db + 60) / 60));
        return Math.max(2, norm * plotHeight);
    }

    function statusText() {
        if (page.engine.starting)
            return qsTranslate("Sonora", "Connecting");
        return page.engine.running ? qsTranslate("Sonora", "Running")
                                   : qsTranslate("Sonora", "Stopped");
    }

    Flickable {
        id: scroller

        anchors.fill: parent
        contentWidth: width
        contentHeight: content.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: content

            width: scroller.width - (homeScroll.visible ? 12 : 0)
            height: implicitHeight
            spacing: 14

            // --- Overview cards --------------------------------------------
            RowLayout {
                Layout.fillWidth: true
                spacing: 14

                HomeCard {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    icon: "waveform"
                    title: qsTranslate("Sonora", "Audio Engine")
                    onActivated: page.navigate("settings")

                    Row {
                        anchors.left: parent.left
                        spacing: 6

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 7
                            height: 7
                            radius: 4
                            color: page.engine.running ? Theme.accent : Theme.danger
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: page.statusText()
                            color: page.engine.running ? Theme.accent : Theme.danger
                            font.family: Type.family

                            font.weight: Type.weightMedium
                        }
                    }

                    Row {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        spacing: 10

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Sample rate")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                text: page.engine.sampleRate > 0
                                      ? (page.engine.sampleRate / 1000).toFixed(1) + " kHz"
                                      : "—"
                                color: Theme.text
                                font.family: Type.mono

                            }
                        }

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Latency")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                text: "— ms"
                                color: Theme.textDim
                                font.family: Type.mono

                            }
                        }
                    }
                }

                HomeCard {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    icon: "headphones"
                    title: qsTranslate("Sonora", "Audio Devices")
                    onActivated: page.navigate("devices")

                    Row {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 10

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Input")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                width: parent.width
                                text: page.engine.inputDevice
                                color: Theme.text
                                elide: Text.ElideRight
                                font.family: Type.family
                                font.pixelSize: 12
                            }
                        }

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Output")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                width: parent.width
                                text: page.engine.outputDevice
                                color: Theme.text
                                elide: Text.ElideRight
                                font.family: Type.family
                                font.pixelSize: 12
                            }
                        }
                    }
                }

                HomeCard {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    icon: "effects"
                    title: qsTranslate("Sonora", "Active effects")
                    onActivated: page.navigate("effects")

                    Row {
                        anchors.left: parent.left
                        spacing: 6

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 7
                            height: 7
                            radius: 4
                            color: Theme.accent
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: page.engine.activeEffectsCount + " "
                                  + qsTranslate("Sonora", "Effects")
                            color: Theme.accent
                            font.family: Type.family
                            font.pixelSize: 12
                            font.weight: Type.weightMedium
                        }
                    }

                    Row {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        spacing: 10

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Equalizer")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                text: page.engine.bandCount + " "
                                      + qsTranslate("Sonora", "bands")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: 12
                            }
                        }

                        Column {
                            width: (parent.width - 10) / 2
                            spacing: 2

                            Text {
                                text: qsTranslate("Sonora", "Modules")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            Text {
                                text: page.engine.extraCount
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: 12
                            }
                        }
                    }
                }

                HomeCard {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    icon: "soundboard"
                    title: qsTranslate("Sonora", "Soundboard")
                    onActivated: page.navigate("soundboard")

                    Row {
                        anchors.left: parent.left
                        spacing: 6

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 7
                            height: 7
                            radius: 4
                            color: page.engine.padsCount > 0 ? Theme.accent : Theme.textDim
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: page.engine.padsCount + " " + qsTranslate("Sonora", "Pads")
                            color: Theme.textMuted
                            font.family: Type.family
                            font.pixelSize: 12
                        }
                    }

                    RowLayout {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        spacing: 9

                        AppButton {
                            variant: "primary"
                            iconOnly: true
                            iconName: "play"
                            iconSize: 13
                            implicitHeight: 28
                            implicitWidth: 28
                            enabled: page.engine.padsCount > 0
                            onClicked: page.engine.playFirstPad()
                        }

                        Text {
                            Layout.fillWidth: true
                            text: page.engine.padsCount > 0
                                  ? qsTranslate("Sonora", "Ready to play")
                                  : qsTranslate("Sonora", "No pads yet")
                            color: Theme.textMuted
                            elide: Text.ElideRight
                            font.family: Type.family
                            font.pixelSize: 12
                        }
                    }
                }
            }

            // --- Visualisation + quick actions ----------------------------
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 196
                spacing: 14

                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 2
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 9

                            Icon {
                                name: "waveform"
                                size: 17
                                color: Theme.accent
                            }

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Audio visualization")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            AppCombo {
                                id: sourceCombo

                                Layout.preferredWidth: 112
                                implicitHeight: 32
                                model: [qsTranslate("Sonora", "Output"),
                                        qsTranslate("Sonora", "Input")]
                                currentIndex: 0
                                onActivated: page.visualiseInput = sourceCombo.currentIndex === 1
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true

                            Repeater {
                                model: 4

                                Rectangle {
                                    required property int index

                                    y: Math.round((parent.height - 2) * index / 3)
                                    width: parent.width
                                    height: 1
                                    color: Qt.rgba(1, 1, 1, 0.045)
                                }
                            }

                            Row {
                                anchors.fill: parent
                                clip: true

                                Repeater {
                                    model: page.barCount

                                    Rectangle {
                                        required property int index

                                        width: parent.width / page.barCount
                                        height: page.barHeight(page.levels[index],
                                                               parent.height - 6)
                                        y: parent.height - height
                                        radius: 1.5
                                        color: Theme.accent
                                        opacity: 0.55 + 0.45 * (index / page.barCount)
                                    }
                                }
                            }
                        }
                    }
                }

                Panel {
                    Layout.fillHeight: true
                    Layout.preferredWidth: 1
                    Layout.minimumWidth: 320
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 10

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 9

                            Icon {
                                name: "external"
                                size: 16
                                color: Theme.accent
                            }

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Quick actions")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }
                        }

                        GridLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            columns: 2
                            rowSpacing: 9
                            columnSpacing: 9

                            QuickAction {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                icon: "effects"
                                label: qsTranslate("Sonora", "Effects")
                                onActivated: page.navigate("effects")
                            }

                            QuickAction {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                icon: "soundboard"
                                label: qsTranslate("Sonora", "Soundboard")
                                onActivated: page.navigate("soundboard")
                            }

                            QuickAction {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                icon: "settings"
                                label: qsTranslate("Sonora", "Settings")
                                onActivated: page.navigate("settings")
                            }

                            QuickAction {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                icon: "devices"
                                label: qsTranslate("Sonora", "Devices")
                                onActivated: page.navigate("devices")
                            }
                        }
                    }
                }
            }

            // --- Preset / system / branding --------------------------------
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 196
                spacing: 14

                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 2
                    Layout.minimumWidth: 210
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: implicitHeight
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Current preset")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            Text {
                                text: page.engine.presetName
                                color: Theme.accent
                                font.family: Type.family
                                font.pixelSize: 12
                                font.weight: Type.weightMedium
                            }
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Equalizer")
                            value: page.engine.bandCount + " "
                                   + qsTranslate("Sonora", "bands")
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Limiter")
                            value: page.engine.limiterActive
                                   ? qsTranslate("Sonora", "On")
                                   : page.engine.limiterEnabled && !page.engine.limiterAvailable
                                     ? qsTranslate("Sonora", "Not installed")
                                     : qsTranslate("Sonora", "Off")
                            valueColor: page.engine.limiterActive ? Theme.accent : Theme.textMuted
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Extra modules")
                            value: page.engine.extraCount
                        }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "Named presets and preset files arrive with the preset store in stage F3.")
                            color: Theme.textDim
                            wrapMode: Text.WordWrap
                            font.family: Type.family
                            font.pixelSize: 11
                        }
                    }
                }

                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 3
                    Layout.minimumWidth: 300
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: implicitHeight
                        spacing: 7

                        Text {
                            text: qsTranslate("Sonora", "System info")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.title
                            font.weight: Type.weightSemiBold
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Desktop environment")
                            value: Preferences.desktopEnvironment
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Operating system")
                            value: Preferences.osName
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Kernel")
                            value: Preferences.kernelVersion
                            mono: true
                        }

                        FactRow {
                            label: qsTranslate("Sonora", "Version")
                            value: "v" + Preferences.appVersion
                            mono: true
                        }
                    }
                }

                Panel {
                    Layout.fillHeight: true
                    Layout.preferredWidth: 1
                    Layout.minimumWidth: 170
                    padding: 14

                    Column {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        spacing: 7

                        Logo {
                            anchors.horizontalCenter: parent.horizontalCenter
                            size: 40
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text: "SONORA"
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: 14
                            font.weight: Type.weightBold
                            font.letterSpacing: 3
                        }

                        Text {
                            width: parent.width
                            text: qsTranslate("Sonora", "Feel the Sound. Control It.")
                            color: Theme.textMuted
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            font.family: Type.family
                            font.pixelSize: 10
                        }
                    }
                }
            }
        }

        ScrollBar.vertical: ScrollBar {
            id: homeScroll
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
