import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt

// Devices and routing, driven by the real PipeWire node list reported by the
// engine. Selecting a microphone or monitor device is applied immediately;
// stream gain and mute come from the same engine snapshot as the status bar.
Item {
    id: page

    required property EngineController engine

    property var sinks: []
    property var sources: []
    property var streams: []
    property var monitor: ({})

    readonly property string micNode: page.engine.mic

    function refresh() {
        try {
            const devices = JSON.parse(page.engine.devicesJson || "{}");
            page.sinks = devices.sinks || [];
            page.sources = devices.sources || [];
        } catch (error) {
            page.sinks = [];
            page.sources = [];
        }
        try {
            page.monitor = JSON.parse(page.engine.monitorJson || "{}") || ({});
        } catch (error) {
            page.monitor = ({});
        }
        try {
            page.streams = JSON.parse(page.engine.streamsJson || "[]");
        } catch (error) {
            page.streams = [];
        }
    }

    function monitorModeId() {
        return page.monitor && page.monitor.mode ? String(page.monitor.mode) : "off";
    }

    Component.onCompleted: refresh()

    Connections {
        target: page.engine
        function onDevicesJsonChanged() { page.refresh(); }
        function onMonitorJsonChanged() { page.refresh(); }
        function onStreamsJsonChanged() { page.refresh(); }
    }

    Flickable {
        id: scroller

        anchors.fill: parent
        contentWidth: width
        contentHeight: content.implicitHeight + 6
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ColumnLayout {
            id: content

            width: scroller.width - (devicesScroll.visible ? 12 : 0)
            height: implicitHeight
            spacing: 14

            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 300
                spacing: 14

                // --- Microphone --------------------------------------------
                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 320
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 9

                            Icon { name: "mic"; size: 17; color: Theme.accent }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0

                                Text {
                                    text: qsTranslate("Sonora", "Microphone")
                                    color: Theme.text
                                    font.family: Type.family
                                    font.pixelSize: Type.title
                                    font.weight: Type.weightSemiBold
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: qsTranslate("Sonora", "Captured by the effects chain")
                                    color: Theme.textDim
                                    elide: Text.ElideRight
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }
                            }

                            LevelMeter {
                                Layout.preferredWidth: 68
                                Layout.preferredHeight: 8
                                level: page.engine.micLeft
                            }
                        }

                        ListView {
                            id: sourceList

                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 4
                            model: [{ name: "", description: qsTranslate("Sonora", "System default"), default: true }]
                                   .concat(page.sources)

                            delegate: Rectangle {
                                required property var modelData

                                readonly property bool active: (modelData.name === "" && page.micNode.length === 0)
                                                               || modelData.name === page.micNode

                                width: sourceList.width
                                height: 42
                                radius: Theme.radiusMd
                                color: active ? Theme.accentSoft : sourceHover.hovered ? Theme.raised : Theme.surface
                                border.width: 1
                                border.color: active ? Theme.accentLine : Theme.border

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 11
                                    anchors.rightMargin: 11
                                    spacing: 8

                                    Rectangle {
                                        width: 7
                                        height: 7
                                        radius: 4
                                        color: active ? Theme.accent : Theme.textDim
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.description
                                            color: Theme.text
                                            elide: Text.ElideRight
                                            font.family: Type.family
                                            font.pixelSize: 11
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.name.length > 0 ? modelData.name
                                                                            : qsTranslate("Sonora", "Follows the system setting")
                                            color: Theme.textDim
                                            elide: Text.ElideMiddle
                                            font.family: Type.mono
                                            font.pixelSize: 9
                                        }
                                    }

                                    Text {
                                        text: active ? qsTranslate("Sonora", "Selected") : ""
                                        color: Theme.accent
                                        font.family: Type.family
                                        font.pixelSize: 9
                                    }
                                }

                                HoverHandler { id: sourceHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: page.engine.selectMicSource(modelData.name) }
                            }
                        }
                    }
                }

                // --- Output and monitoring ---------------------------------
                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 320
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 8

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 9

                            Icon { name: "headphones"; size: 17; color: Theme.accent }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0

                                Text {
                                    text: qsTranslate("Sonora", "Monitoring")
                                    color: Theme.text
                                    font.family: Type.family
                                    font.pixelSize: Type.title
                                    font.weight: Type.weightSemiBold
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: qsTranslate("Sonora", "Where the processed signal is auditioned")
                                    color: Theme.textDim
                                    elide: Text.ElideRight
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 4

                            Repeater {
                                model: [
                                    { "id": "off", "label": qsTranslate("Sonora", "Off") },
                                    { "id": "loopback", "label": qsTranslate("Sonora", "Loopback") },
                                    { "id": "tone", "label": qsTranslate("Sonora", "Test tone") }
                                ]

                                delegate: Rectangle {
                                    required property var modelData

                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 30
                                    radius: Theme.radiusSm
                                    color: page.monitorModeId() === modelData.id ? Theme.accentSoft
                                           : modeHover.hovered ? Theme.raised : Theme.surface
                                    border.width: 1
                                    border.color: page.monitorModeId() === modelData.id ? Theme.accentLine
                                                                                        : Theme.border

                                    Text {
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        color: page.monitorModeId() === modelData.id ? Theme.accent : Theme.textMuted
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }

                                    HoverHandler { id: modeHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: page.engine.updateMonitor(modelData.id) }
                                }
                            }
                        }

                        ListView {
                            id: sinkList

                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 4
                            model: [{ name: "", description: qsTranslate("Sonora", "System default"), default: true }]
                                   .concat(page.sinks)

                            delegate: Rectangle {
                                required property var modelData

                                readonly property bool active: (modelData.name === ""
                                                                && (!page.monitor.device || page.monitor.device.length === 0))
                                                               || modelData.name === page.monitor.device

                                width: sinkList.width
                                height: 42
                                radius: Theme.radiusMd
                                color: active ? Theme.accentSoft : sinkHover.hovered ? Theme.raised : Theme.surface
                                border.width: 1
                                border.color: active ? Theme.accentLine : Theme.border

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 11
                                    anchors.rightMargin: 11
                                    spacing: 8

                                    Rectangle {
                                        width: 7
                                        height: 7
                                        radius: 4
                                        color: active ? Theme.accent : Theme.textDim
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.description
                                            color: Theme.text
                                            elide: Text.ElideRight
                                            font.family: Type.family
                                            font.pixelSize: 11
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.name.length > 0 ? modelData.name
                                                                            : qsTranslate("Sonora", "Follows the system setting")
                                            color: Theme.textDim
                                            elide: Text.ElideMiddle
                                            font.family: Type.mono
                                            font.pixelSize: 9
                                        }
                                    }

                                    Text {
                                        text: active ? qsTranslate("Sonora", "Selected") : ""
                                        color: Theme.accent
                                        font.family: Type.family
                                        font.pixelSize: 9
                                    }
                                }

                                HoverHandler { id: sinkHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: page.engine.selectMonitorDevice(modelData.name) }
                            }
                        }
                    }
                }
            }

            // --- Application streams --------------------------------------
            Panel {
                Layout.fillWidth: true
                Layout.preferredHeight: 230
                padding: 14

                ColumnLayout {
                    width: parent.width
                    height: parent.height
                    spacing: 6

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 9

                        Icon { name: "streams"; size: 16; color: Theme.accent }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "Application streams")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.title
                            font.weight: Type.weightSemiBold
                        }

                        Text {
                            text: page.streams.length + " " + qsTranslate("Sonora", "active")
                            color: Theme.textDim
                            font.family: Type.family
                            font.pixelSize: 10
                        }
                    }

                    ListView {
                        id: streamView

                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 4
                        model: page.streams

                        delegate: RowLayout {
                            required property var modelData

                            width: streamView.width
                            height: 38
                            spacing: 9

                            Icon {
                                name: modelData.playback ? "volume" : "mic"
                                size: 14
                                color: Theme.accent
                                opacity: modelData.muted ? 0.4 : 1
                            }

                            Text {
                                Layout.preferredWidth: 140
                                text: modelData.app || modelData.name
                                color: Theme.text
                                elide: Text.ElideRight
                                font.family: Type.family
                                font.pixelSize: 11
                            }

                            Text {
                                Layout.fillWidth: true
                                text: modelData.title || modelData.name
                                color: Theme.textDim
                                elide: Text.ElideRight
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            AppSlider {
                                Layout.preferredWidth: 150
                                implicitHeight: 22
                                from: 0
                                to: 1.5
                                stepSize: 0.01
                                value: modelData.volume
                                onMoved: page.engine.updateStreamVolume(modelData.id, value)
                            }

                            Text {
                                Layout.preferredWidth: 36
                                horizontalAlignment: Text.AlignRight
                                text: Math.round(modelData.volume * 100) + "%"
                                color: Theme.textMuted
                                font.family: Type.mono
                                font.pixelSize: 9
                            }

                            AppButton {
                                variant: modelData.muted ? "primary" : "ghost"
                                iconOnly: true
                                iconName: "volume"
                                iconSize: 13
                                implicitHeight: 26
                                implicitWidth: 26
                                onClicked: page.engine.updateStreamMute(modelData.id, !modelData.muted)
                            }
                        }

                        EmptyState {
                            anchors.fill: parent
                            visible: streamView.count === 0
                            iconName: "streams"
                            title: qsTranslate("Sonora", "No application streams")
                            body: qsTranslate("Sonora", "Play audio in another application to see it here.")
                        }
                    }
                }
            }
        }

        ScrollBar.vertical: ScrollBar {
            id: devicesScroll
            policy: ScrollBar.AsNeeded
            contentItem: Rectangle { implicitWidth: 6; radius: 3; color: Theme.border }
            background: Item {}
        }
    }
}
