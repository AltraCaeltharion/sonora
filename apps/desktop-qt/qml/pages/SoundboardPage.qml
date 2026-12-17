import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import io.sonora.qt

// Soundboard: real pads from the engine, real playback, real gain and hotkey
// labels. Favourites and system tags are not stored by the engine yet, so those
// filters explain their status instead of pretending to have content.
Item {
    id: page

    required property EngineController engine

    property var pads: []
    property string filter: "all"
    property string search: ""
    property int selectedId: 0
    property var selectedPad: null

    readonly property var visiblePads: pads.filter(pad => {
        if (filter === "favorites" || filter === "system")
            return false;
        if (search.length > 0
                && pad.name.toLowerCase().indexOf(search.toLowerCase()) === -1)
            return false;
        return true;
    })

    function refresh() {
        let parsed = [];
        try {
            parsed = JSON.parse(page.engine.padsJson || "[]");
        } catch (error) {
            parsed = [];
        }
        page.pads = parsed;
        page.syncSelection();
    }

    function syncSelection() {
        let found = null;
        for (let i = 0; i < page.pads.length; i++) {
            if (page.pads[i].id === page.selectedId)
                found = page.pads[i];
        }
        if (!found && page.pads.length > 0) {
            page.selectedId = page.pads[0].id;
            found = page.pads[0];
        }
        page.selectedPad = found;
    }

    function selectPad(pad) {
        page.selectedId = pad.id;
        page.selectedPad = pad;
    }

    function localPath(url) {
        let path = url.toString();
        if (path.startsWith("file://"))
            path = path.substring(7);
        return decodeURIComponent(path);
    }

    function openPad(id) {
        page.engine.playPad(id);
    }

    Component.onCompleted: refresh()

    Connections {
        target: page.engine
        function onPadsJsonChanged() { page.refresh(); }
    }

    FileDialog {
        id: importDialog

        title: qsTranslate("Sonora", "Add sound pad")
        nameFilters: [qsTranslate("Sonora", "Audio files") + " (*.wav *.flac *.ogg *.mp3 *.m4a)"]
        onAccepted: page.engine.importPad(page.localPath(selectedFile))
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        // --- Toolbar ------------------------------------------------------
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                radius: Theme.radiusMd
                color: searchField.activeFocus ? Theme.raised : Theme.panel
                border.width: searchField.activeFocus ? 2 : 1
                border.color: searchField.activeFocus ? Theme.accent : Theme.border

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 11
                    anchors.rightMargin: 11
                    spacing: 8

                    Icon { name: "search"; size: 15; color: Theme.textDim }

                    TextField {
                        id: searchField

                        Layout.fillWidth: true
                        placeholderText: qsTranslate("Sonora", "Search sound pads")
                        color: Theme.text
                        placeholderTextColor: Theme.textDim
                        background: Item {}
                        font.family: Type.family
                        font.pixelSize: 12
                        selectByMouse: true
                        onTextChanged: page.search = text
                    }
                }
            }

            RowLayout {
                spacing: 4

                Repeater {
                    model: [
                        { "id": "all", "label": qsTranslate("Sonora", "All"), "icon": "soundboard" },
                        { "id": "favorites", "label": qsTranslate("Sonora", "Favorites"), "icon": "star" },
                        { "id": "custom", "label": qsTranslate("Sonora", "Custom"), "icon": "mic" },
                        { "id": "system", "label": qsTranslate("Sonora", "System"), "icon": "settings" }
                    ]

                    delegate: Rectangle {
                        required property var modelData

                        implicitWidth: chipRow.implicitWidth + 24
                        implicitHeight: 36
                        radius: Theme.radiusMd
                        color: page.filter === modelData.id ? Theme.accentSoft
                               : chipHover.hovered ? Theme.raised : "transparent"
                        border.width: 1
                        border.color: page.filter === modelData.id ? Theme.accentLine
                                                                   : "transparent"

                        Row {
                            id: chipRow

                            anchors.centerIn: parent
                            spacing: 7

                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                name: modelData.icon
                                size: 14
                                color: page.filter === modelData.id ? Theme.accent : Theme.textMuted
                            }

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: modelData.label
                                color: page.filter === modelData.id ? Theme.text : Theme.textMuted
                                font.family: Type.family
                                font.pixelSize: 11
                                font.weight: page.filter === modelData.id ? Type.weightSemiBold
                                                                         : Type.weightRegular
                            }
                        }

                        HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: page.filter = modelData.id }
                    }
                }
            }

            AppButton {
                text: qsTranslate("Sonora", "Add pad")
                iconName: "plus"
                onClicked: importDialog.open()
            }
        }

        // Filter explanation
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            visible: page.filter === "favorites" || page.filter === "system"

            Icon { name: "about"; size: 14; color: Theme.textDim }

            Text {
                Layout.fillWidth: true
                text: page.filter === "favorites"
                      ? qsTranslate("Sonora", "Favourites are not stored by the engine yet; every pad is shown under All.")
                      : qsTranslate("Sonora", "Sonora does not ship system pads; imported pads appear under All and Custom.")
                color: Theme.textDim
                wrapMode: Text.WordWrap
                font.family: Type.family
                font.pixelSize: 10
            }
        }

        // --- Grid + editor ------------------------------------------------
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 14

            Flickable {
                id: gridScroller

                Layout.fillWidth: true
                Layout.fillHeight: true
                contentWidth: width
                contentHeight: grid.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Grid {
                    id: grid

                    width: gridScroller.width - (gridScroll.visible ? 12 : 0)
                    columns: Math.max(2, Math.floor((width + 10) / 170))
                    spacing: 10

                    Repeater {
                        model: page.visiblePads

                        PadTile {
                            required property var modelData

                            width: (grid.width - (grid.columns - 1) * grid.spacing) / grid.columns
                            title: modelData.name
                            duration: modelData.duration_s
                            slot: modelData.slot
                            hotkey: modelData.hotkey || ""
                            selected: page.selectedId === modelData.id
                            onSelectRequested: page.selectPad(modelData)
                            onActivated: page.openPad(modelData.id)
                        }
                    }

                    Rectangle {
                        width: (grid.width - (grid.columns - 1) * grid.spacing) / grid.columns
                        height: 158
                        radius: Theme.radiusLg
                        color: addHover.hovered ? Theme.raised : "transparent"
                        border.width: 1
                        border.color: Theme.border

                        Icon {
                            anchors.centerIn: parent
                            name: "plus"
                            size: 24
                            color: Theme.textDim
                        }

                        HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: importDialog.open() }
                    }
                }

                ScrollBar.vertical: ScrollBar {
                    id: gridScroll
                    policy: ScrollBar.AsNeeded
                    contentItem: Rectangle { implicitWidth: 6; radius: 3; color: Theme.border }
                    background: Item {}
                }
            }

            Panel {
                Layout.preferredWidth: 330
                Layout.fillHeight: true
                padding: 14

                ColumnLayout {
                    width: parent.width
                    height: parent.height
                    spacing: 10
                    visible: page.selectedPad !== null

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 9

                        Icon { name: "waveform"; size: 16; color: Theme.accent }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "Pad settings")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.title
                            font.weight: Type.weightSemiBold
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Rectangle {
                            Layout.preferredWidth: 72
                            Layout.preferredHeight: 72
                            radius: Theme.radiusLg
                            color: Theme.accentSoft
                            border.width: 1
                            border.color: Theme.accentLine

                            Icon {
                                anchors.centerIn: parent
                                name: "play"
                                size: 30
                                color: Theme.accent
                            }

                            TapHandler { onTapped: page.engine.playPad(page.selectedId) }
                        }

                        AppButton {
                            text: qsTranslate("Sonora", "Play")
                            iconName: "play"
                            onClicked: page.engine.playPad(page.selectedId)
                        }

                        AppButton {
                            text: qsTranslate("Sonora", "Stop all")
                            variant: "ghost"
                            onClicked: page.engine.stopAllPads()
                        }
                    }

                    Text {
                        text: qsTranslate("Sonora", "Name")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: Theme.radiusMd
                        color: Theme.well
                        border.width: 1
                        border.color: Theme.border

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 11
                            anchors.rightMargin: 11
                            verticalAlignment: Text.AlignVCenter
                            text: page.selectedPad ? page.selectedPad.name : ""
                            color: Theme.text
                            elide: Text.ElideRight
                            font.family: Type.family
                            font.pixelSize: 12
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        Layout.topMargin: 2
                        text: qsTranslate("Sonora", "Volume")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Icon { name: "volume"; size: 15; color: Theme.textMuted }

                        AppSlider {
                            id: padVolumeSlider

                            Layout.fillWidth: true
                            implicitHeight: 26
                            from: 0
                            to: 2
                            stepSize: 0.01
                            value: page.selectedPad ? page.selectedPad.volume : 1
                            onMoved: page.engine.setPadVolume(page.selectedId, value)
                        }

                        Text {
                            Layout.preferredWidth: 38
                            horizontalAlignment: Text.AlignRight
                            text: Math.round(padVolumeSlider.value * 100) + "%"
                            color: Theme.text
                            font.family: Type.mono
                            font.pixelSize: 10
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Hotkey")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    TextField {
                        id: hotkeyField

                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        text: page.selectedPad ? (page.selectedPad.hotkey || "") : ""
                        placeholderText: qsTranslate("Sonora", "Click, then press a combination")
                        color: Theme.text
                        placeholderTextColor: Theme.textDim
                        font.family: Type.mono
                        font.pixelSize: 11
                        selectByMouse: true
                        padding: 10

                        background: Rectangle {
                            radius: Theme.radiusMd
                            color: Theme.well
                            border.width: hotkeyField.activeFocus ? 2 : 1
                            border.color: hotkeyField.activeFocus ? Theme.accent : Theme.border
                        }

                        onEditingFinished: page.engine.setPadHotkey(page.selectedId, text)
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Hotkeys play pads while the Sonora window has focus; global registration arrives with the shortcut service in stage F7.")
                        color: Theme.textDim
                        wrapMode: Text.WordWrap
                        font.family: Type.family
                        font.pixelSize: 9
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "File")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    Text {
                        Layout.fillWidth: true
                        text: page.selectedPad ? page.selectedPad.path : ""
                        color: Theme.textMuted
                        elide: Text.ElideMiddle
                        font.family: Type.mono
                        font.pixelSize: 9
                    }

                    Item { Layout.fillHeight: true }

                    AppButton {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Delete pad")
                        variant: "danger"
                        iconName: "close"
                        onClicked: {
                            page.engine.removePad(page.selectedId);
                            page.selectedId = 0;
                        }
                    }
                }

                EmptyState {
                    anchors.fill: parent
                    visible: page.selectedPad === null
                    iconName: "soundboard"
                    title: qsTranslate("Sonora", "No pad selected")
                    body: qsTranslate("Sonora", "Import a sound or pick a pad to edit its gain and hotkey.")
                }
            }
        }
    }
}
