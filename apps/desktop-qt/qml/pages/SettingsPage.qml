import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt
import io.sonora.core

// Preferences, rebuilt as the reference layout: a category column on the left
// and one content panel on the right. Every control here is connected either to
// Preferences (Qt side) or to the live engine; features without a backend are
// labelled instead of simulated.
Item {
    id: page

    required property EngineController engine

    signal navigate(string id)

    property string category: "appearance"
    property string appearanceTab: "theme"
    property var pads: []
    property var preset: ({})

    readonly property var languageIds: ["en", "id", "ja", "es"]
    readonly property var languageLabels: {
        const out = [];
        for (let i = 0; i < Preferences.languages.length; i++)
            out.push(Preferences.languages[i].label);
        return out;
    }

    readonly property var categories: [
        { "id": "appearance", "icon": "settings", "title": qsTranslate("Sonora", "Appearance"),
          "hint": qsTranslate("Sonora", "Theme, style and interface") },
        { "id": "language", "icon": "about", "title": qsTranslate("Sonora", "Language"),
          "hint": qsTranslate("Sonora", "Set your preferred language") },
        { "id": "audio", "icon": "volume", "title": qsTranslate("Sonora", "Audio"),
          "hint": qsTranslate("Sonora", "Devices, routing and volume") },
        { "id": "effects", "icon": "effects", "title": qsTranslate("Sonora", "Effects"),
          "hint": qsTranslate("Sonora", "DSP and processing options") },
        { "id": "hotkeys", "icon": "soundboard", "title": qsTranslate("Sonora", "Hotkeys"),
          "hint": qsTranslate("Sonora", "Customize soundboard shortcuts") },
        { "id": "advanced", "icon": "cpu", "title": qsTranslate("Sonora", "Advanced"),
          "hint": qsTranslate("Sonora", "Performance and debugging") }
    ]

    readonly property var startTabs: ["home", "effects", "soundboard", "devices", "settings"]
    readonly property var startLabels: [
        qsTranslate("Sonora", "Home"),
        qsTranslate("Sonora", "Effects"),
        qsTranslate("Sonora", "Soundboard"),
        qsTranslate("Sonora", "Devices"),
        qsTranslate("Sonora", "Settings")
    ]

    function refreshPads() {
        try {
            page.pads = JSON.parse(page.engine.padsJson || "[]");
        } catch (error) {
            page.pads = [];
        }
        try {
            page.preset = JSON.parse(page.engine.presetJson || "{}") || ({});
        } catch (error) {
            page.preset = ({});
        }
    }

    Component.onCompleted: refreshPads()

    Connections {
        target: page.engine
        function onPadsJsonChanged() { page.refreshPads(); }
        function onPresetJsonChanged() { page.refreshPads(); }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 14

        // --- Category column ----------------------------------------------
        Panel {
            Layout.preferredWidth: 268
            Layout.fillHeight: true
            padding: 10

            ColumnLayout {
                width: parent.width
                height: parent.height
                spacing: 4

                Repeater {
                    model: page.categories

                    delegate: Rectangle {
                        id: categoryRow

                        required property var modelData

                        Layout.fillWidth: true
                        Layout.preferredHeight: 62
                        radius: Theme.radiusMd
                        color: page.category === modelData.id ? Theme.accentSoft
                               : categoryHover.hovered ? Theme.raised : "transparent"
                        border.width: 1
                        border.color: page.category === modelData.id ? Theme.accentLine
                                                                     : "transparent"

                        Rectangle {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            width: 3
                            height: 28
                            radius: 2
                            color: Theme.accent
                            visible: page.category === modelData.id
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 11

                            Rectangle {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 34
                                radius: Theme.radiusMd
                                color: page.category === modelData.id ? Theme.accentSoft
                                                                      : Theme.well

                                Icon {
                                    anchors.centerIn: parent
                                    name: categoryRow.modelData.icon
                                    size: 17
                                    color: page.category === categoryRow.modelData.id ? Theme.accent
                                                                                       : Theme.textMuted
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1

                                Text {
                                    Layout.fillWidth: true
                                    text: categoryRow.modelData.title
                                    color: Theme.text
                                    elide: Text.ElideRight
                                    font.family: Type.family
                                    font.pixelSize: 12
                                    font.weight: Type.weightSemiBold
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: categoryRow.modelData.hint
                                    color: Theme.textDim
                                    elide: Text.ElideRight
                                    font.family: Type.family
                                    font.pixelSize: 9
                                }
                            }

                            Icon {
                                name: "chevronRight"
                                size: 13
                                color: Theme.textDim
                            }
                        }

                        HoverHandler { id: categoryHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: page.category = categoryRow.modelData.id }
                    }
                }

                Item { Layout.fillHeight: true }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Theme.border
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.leftMargin: 8
                    Layout.rightMargin: 8
                    spacing: 7

                    Rectangle {
                        width: 6
                        height: 6
                        radius: 3
                        color: page.engine.running ? Theme.accent : Theme.danger
                    }

                    Text {
                        Layout.fillWidth: true
                        text: page.engine.running ? qsTranslate("Sonora", "Engine running")
                                                  : qsTranslate("Sonora", "Engine stopped")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 9
                    }
                }
            }
        }

        // --- Content ------------------------------------------------------
        Panel {
            Layout.fillWidth: true
            Layout.fillHeight: true
            padding: 18

            Flickable {
                anchors.fill: parent
                contentWidth: width
                contentHeight: body.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                StackLayout {
                    id: body

                    width: parent.width
                    currentIndex: {
                        for (let i = 0; i < page.categories.length; i++)
                            if (page.categories[i].id === page.category)
                                return i;
                        return 0;
                    }

                    // ==========================================================
                    // Appearance
                    // ==========================================================
                    ColumnLayout {
                        spacing: 12

                        Text {
                            text: qsTranslate("Sonora", "Appearance")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 4

                            Repeater {
                                model: [
                                    { "id": "theme", "label": qsTranslate("Sonora", "Theme"), "icon": "settings" },
                                    { "id": "accent", "label": qsTranslate("Sonora", "Accent"), "icon": "waveform" },
                                    { "id": "interface", "label": qsTranslate("Sonora", "Interface"), "icon": "devices" },
                                    { "id": "wallpaper", "label": qsTranslate("Sonora", "Wallpaper"), "icon": "external" }
                                ]

                                delegate: Rectangle {
                                    required property var modelData

                                    Layout.preferredHeight: 36
                                    implicitWidth: tabLabel.implicitWidth + 28
                                    radius: Theme.radiusMd
                                    color: page.appearanceTab === modelData.id ? Theme.accentSoft
                                           : appearanceTabHover.hovered ? Theme.raised : "transparent"
                                    border.width: 1
                                    border.color: page.appearanceTab === modelData.id ? Theme.accentLine : "transparent"

                                    Row {
                                        id: tabLabel

                                        anchors.centerIn: parent
                                        spacing: 7

                                        Icon {
                                            anchors.verticalCenter: parent.verticalCenter
                                            name: modelData.icon
                                            size: 14
                                            color: page.appearanceTab === modelData.id ? Theme.accent : Theme.textMuted
                                        }

                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: modelData.label
                                            color: page.appearanceTab === modelData.id ? Theme.text : Theme.textMuted
                                            font.family: Type.family
                                            font.pixelSize: 11
                                        }
                                    }

                                    HoverHandler { id: appearanceTabHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: page.appearanceTab = modelData.id }
                                }
                            }

                            Item { Layout.fillWidth: true }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.border
                        }

                        // Theme cards
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: page.appearanceTab === "theme"
                            spacing: 14

                            Text {
                                text: qsTranslate("Sonora", "Theme")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            GridLayout {
                                Layout.fillWidth: true
                                columns: 3
                                columnSpacing: 12

                                Repeater {
                                    model: [
                                        { "id": "dark", "label": qsTranslate("Sonora", "Dark"),
                                          "hint": qsTranslate("Sonora", "Clean and modern"),
                                          "top": "#23262B", "bottom": "#0D0E10" },
                                        { "id": "light", "label": qsTranslate("Sonora", "Light"),
                                          "hint": qsTranslate("Sonora", "Clean and minimal"),
                                          "top": "#F7F8FA", "bottom": "#CDD3DC" },
                                        { "id": "purple", "label": qsTranslate("Sonora", "Purple"),
                                          "hint": qsTranslate("Sonora", "Elegant and stylish"),
                                          "top": "#3A2A5C", "bottom": "#120E1D" }
                                    ]

                                    delegate: Rectangle {
                                        id: themeCard

                                        required property var modelData

                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 132
                                        radius: Theme.radiusLg
                                        color: Theme.panel
                                        border.width: Preferences.theme === modelData.id ? 2 : 1
                                        border.color: Preferences.theme === modelData.id ? Theme.accent : Theme.border

                                        Rectangle {
                                            anchors.fill: parent
                                            anchors.margins: 1
                                            anchors.bottomMargin: 39
                                            radius: Theme.radiusLg - 1
                                            gradient: Gradient {
                                                GradientStop { position: 0.0; color: themeCard.modelData.top }
                                                GradientStop { position: 1.0; color: themeCard.modelData.bottom }
                                            }
                                        }

                                        Rectangle {
                                            anchors.top: parent.top
                                            anchors.right: parent.right
                                            anchors.margins: 9
                                            width: 20
                                            height: 20
                                            radius: 10
                                            color: Theme.accent
                                            visible: Preferences.theme === themeCard.modelData.id

                                            Icon {
                                                anchors.centerIn: parent
                                                name: "check"
                                                size: 11
                                                color: Theme.accentInk
                                            }
                                        }

                                        Text {
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.bottom: hint.top
                                            anchors.leftMargin: 11
                                            anchors.rightMargin: 11
                                            anchors.bottomMargin: 2
                                            text: themeCard.modelData.label
                                            color: Theme.text
                                            font.family: Type.family
                                            font.pixelSize: 12
                                            font.weight: Type.weightSemiBold
                                        }

                                        Text {
                                            id: hint

                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.bottom: parent.bottom
                                            anchors.leftMargin: 11
                                            anchors.rightMargin: 11
                                            anchors.bottomMargin: 9
                                            text: themeCard.modelData.hint
                                            color: Theme.textDim
                                            elide: Text.ElideRight
                                            font.family: Type.family
                                            font.pixelSize: 9
                                        }

                                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: Preferences.theme = themeCard.modelData.id }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 1
                                color: Theme.border
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: qsTranslate("Sonora", "Transparency")
                                        color: Theme.text
                                        font.family: Type.family
                                        font.pixelSize: 12
                                        font.weight: Type.weightMedium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: qsTranslate("Sonora", "Adjust window transparency level")
                                        color: Theme.textDim
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppSlider {
                                    id: transparencySlider

                                    Layout.preferredWidth: 220
                                    implicitHeight: 26
                                    from: 0.55
                                    to: 1
                                    stepSize: 0.01
                                    value: Preferences.transparency
                                    onMoved: Preferences.transparency = value
                                }

                                Text {
                                    Layout.preferredWidth: 42
                                    horizontalAlignment: Text.AlignRight
                                    text: Math.round(transparencySlider.value * 100) + "%"
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: qsTranslate("Sonora", "Blur effect")
                                        color: Theme.text
                                        font.family: Type.family
                                        font.pixelSize: 12
                                        font.weight: Type.weightMedium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: qsTranslate("Sonora", "Background blur needs a compositor hook that is not connected yet.")
                                        color: Theme.textDim
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppSwitch {
                                    checked: false
                                    enabled: false
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: qsTranslate("Sonora", "Animations")
                                        color: Theme.text
                                        font.family: Type.family
                                        font.pixelSize: 12
                                        font.weight: Type.weightMedium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: qsTranslate("Sonora", "Enable smooth animations and transitions")
                                        color: Theme.textDim
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppSwitch {
                                    checked: !Preferences.reduceMotion
                                    onToggled: Preferences.reduceMotion = !checked
                                }
                            }
                        }

                        // Accent
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: page.appearanceTab === "accent"
                            spacing: 14

                            Text {
                                text: qsTranslate("Sonora", "Accent colour")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            RowLayout {
                                spacing: 12

                                Repeater {
                                    model: [
                                        { "id": "lime", "color": "#8BEA35", "label": qsTranslate("Sonora", "Lime") },
                                        { "id": "sky", "color": "#5AB0FF", "label": qsTranslate("Sonora", "Sky") },
                                        { "id": "violet", "color": "#B18CFF", "label": qsTranslate("Sonora", "Violet") },
                                        { "id": "amber", "color": "#FFC46B", "label": qsTranslate("Sonora", "Amber") },
                                        { "id": "rose", "color": "#FF7A9C", "label": qsTranslate("Sonora", "Rose") }
                                    ]

                                    delegate: Rectangle {
                                        required property var modelData

                                        width: 42
                                        height: 42
                                        radius: 21
                                        color: modelData.color
                                        border.width: Preferences.accent === modelData.id ? 3 : 1
                                        border.color: Preferences.accent === modelData.id ? Theme.text : Theme.border

                                        Icon {
                                            anchors.centerIn: parent
                                            name: "check"
                                            size: 16
                                            color: "#0B1206"
                                            visible: Preferences.accent === modelData.id
                                        }

                                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: Preferences.accent = modelData.id }
                                    }
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 86
                                radius: Theme.radiusLg
                                color: Theme.well
                                border.width: 1
                                border.color: Theme.border

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.margins: 14
                                    spacing: 12

                                    Rectangle {
                                        width: 44
                                        height: 44
                                        radius: Theme.radiusMd
                                        color: Theme.accentSoft
                                        border.width: 1
                                        border.color: Theme.accentLine

                                        Icon {
                                            anchors.centerIn: parent
                                            name: "waveform"
                                            size: 22
                                            color: Theme.accent
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 3

                                        Text {
                                            text: qsTranslate("Sonora", "Preview")
                                            color: Theme.text
                                            font.family: Type.family
                                            font.pixelSize: 12
                                            font.weight: Type.weightSemiBold
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: qsTranslate("Sonora", "The accent is used for active states, meters and the engine pill.")
                                            color: Theme.textDim
                                            wrapMode: Text.WordWrap
                                            font.family: Type.family
                                            font.pixelSize: 10
                                        }
                                    }

                                    AppButton {
                                        text: qsTranslate("Sonora", "Primary")
                                        variant: "primary"
                                    }
                                }
                            }
                        }

                        // Interface
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: page.appearanceTab === "interface"
                            spacing: 14

                            Text {
                                text: qsTranslate("Sonora", "Interface")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: qsTranslate("Sonora", "Open at")
                                        color: Theme.text
                                        font.family: Type.family
                                        font.pixelSize: 12
                                        font.weight: Type.weightMedium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: qsTranslate("Sonora", "Page shown when the window opens")
                                        color: Theme.textDim
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppCombo {
                                    Layout.preferredWidth: 190
                                    model: page.startLabels
                                    currentIndex: Math.max(0, page.startTabs.indexOf(Preferences.startTab))
                                    onActivated: Preferences.startTab = page.startTabs[currentIndex]
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Text {
                                        text: qsTranslate("Sonora", "Reduced motion")
                                        color: Theme.text
                                        font.family: Type.family
                                        font.pixelSize: 12
                                        font.weight: Type.weightMedium
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: qsTranslate("Sonora", "Disable transitions and meter animations")
                                        color: Theme.textDim
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppSwitch {
                                    checked: Preferences.reduceMotion
                                    onToggled: Preferences.reduceMotion = checked
                                }
                            }
                        }

                        // Wallpaper
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: page.appearanceTab === "wallpaper"
                            spacing: 10

                            Text {
                                text: qsTranslate("Sonora", "Wallpaper")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            EmptyState {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 200
                                iconName: "external"
                                title: qsTranslate("Sonora", "Wallpaper is not part of this build")
                                body: qsTranslate("Sonora", "A custom background for the window arrives with the decoration stage. The theme cards already change the full palette.")
                            }
                        }
                    }

                    // ==========================================================
                    // Language
                    // ==========================================================
                    ColumnLayout {
                        spacing: 14

                        Text {
                            text: qsTranslate("Sonora", "Language")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "The interface changes immediately. Technical node names stay in English.")
                            color: Theme.textMuted
                            wrapMode: Text.WordWrap
                            font.family: Type.family
                            font.pixelSize: Type.body
                        }

                        AppCombo {
                            Layout.preferredWidth: 240
                            model: page.languageLabels
                            currentIndex: Math.max(0, page.languageIds.indexOf(Preferences.language))
                            Component.onCompleted: currentIndex = Math.max(0, page.languageIds.indexOf(Preferences.language))
                            Connections {
                                target: Preferences
                                function onLanguageChanged() {
                                    // `currentIndex` is recomputed by the binding above.
                                }
                            }
                            onActivated: Preferences.language = page.languageIds[currentIndex]
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.border
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            FactRow {
                                Layout.fillWidth: true
                                label: qsTranslate("Sonora", "Current language")
                                value: page.languageLabels[Math.max(0, page.languageIds.indexOf(Preferences.language))]
                            }

                            AppButton {
                                text: qsTranslate("Sonora", "Reset interface")
                                variant: "ghost"
                                onClicked: Preferences.reset()
                            }
                        }
                    }

                    // ==========================================================
                    // Audio
                    // ==========================================================
                    ColumnLayout {
                        spacing: 12

                        Text {
                            text: qsTranslate("Sonora", "Audio")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Engine status")
                            value: page.engine.running ? qsTranslate("Sonora", "Running")
                                                       : qsTranslate("Sonora", "Stopped")
                            valueColor: page.engine.running ? Theme.accent : Theme.danger
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Sample rate")
                            value: page.engine.sampleRate > 0
                                   ? (page.engine.sampleRate / 1000).toFixed(1) + " kHz" : "—"
                            mono: true
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Buffer size")
                            value: qsTranslate("Sonora", "Not reported by the engine")
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Input device")
                            value: page.engine.inputDevice
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Monitor device")
                            value: page.engine.outputDevice
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.border
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12

                            Text {
                                Layout.preferredWidth: 110
                                text: qsTranslate("Sonora", "Master volume")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: 12
                                font.weight: Type.weightMedium
                            }

                            AppSlider {
                                id: masterSlider

                                Layout.fillWidth: true
                                implicitHeight: 26
                                from: 0
                                to: 1
                                stepSize: 0.01
                                value: page.engine.master

                                Connections {
                                    target: page.engine
                                    function onMasterChanged() {
                                        if (!masterSlider.pressed)
                                            masterSlider.value = page.engine.master;
                                    }
                                }
                                onMoved: page.engine.requestMaster(value)
                            }

                            Text {
                                Layout.preferredWidth: 44
                                horizontalAlignment: Text.AlignRight
                                text: Math.round(masterSlider.value * 100) + "%"
                                color: Theme.text
                                font.family: Type.mono
                                font.pixelSize: 10
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Device selection and monitoring live on the Devices page.")
                                color: Theme.textDim
                                wrapMode: Text.WordWrap
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            AppButton {
                                text: qsTranslate("Sonora", "Open devices")
                                iconName: "devices"
                                onClicked: page.navigate("devices")
                            }
                        }
                    }

                    // ==========================================================
                    // Effects
                    // ==========================================================
                    ColumnLayout {
                        spacing: 12

                        Text {
                            text: qsTranslate("Sonora", "Effects")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "Global gains are applied to the live preset. Per-band editing lives on the Effects page.")
                            color: Theme.textMuted
                            wrapMode: Text.WordWrap
                            font.family: Type.family
                            font.pixelSize: Type.body
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12

                            Text {
                                Layout.preferredWidth: 110
                                text: qsTranslate("Sonora", "Preamp")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: 12
                            }

                            AppSlider {
                                id: preampSlider

                                Layout.fillWidth: true
                                from: -24
                                to: 24
                                stepSize: 0.5
                                value: page.preset.preamp_db || 0
                                onMoved: page.engine.updatePreamp(value)
                            }

                            Text {
                                Layout.preferredWidth: 52
                                horizontalAlignment: Text.AlignRight
                                text: preampSlider.value.toFixed(1) + " dB"
                                color: Theme.text
                                font.family: Type.mono
                                font.pixelSize: 10
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12

                            Text {
                                Layout.preferredWidth: 110
                                text: qsTranslate("Sonora", "Output gain")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: 12
                            }

                            AppSlider {
                                id: outputGainSlider

                                Layout.fillWidth: true
                                from: -24
                                to: 24
                                stepSize: 0.5
                                value: page.preset.output_gain_db || 0
                                onMoved: page.engine.updateOutputGain(value)
                            }

                            Text {
                                Layout.preferredWidth: 52
                                horizontalAlignment: Text.AlignRight
                                text: outputGainSlider.value.toFixed(1) + " dB"
                                color: Theme.text
                                font.family: Type.mono
                                font.pixelSize: 10
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "A global bypass switch is not exposed by the engine yet; disable modules individually on the Effects page.")
                                color: Theme.textDim
                                wrapMode: Text.WordWrap
                                font.family: Type.family
                                font.pixelSize: 10
                            }

                            AppButton {
                                text: qsTranslate("Sonora", "Open effects")
                                iconName: "effects"
                                onClicked: page.navigate("effects")
                            }
                        }
                    }

                    // ==========================================================
                    // Hotkeys
                    // ==========================================================
                    ColumnLayout {
                        spacing: 12

                        Text {
                            text: qsTranslate("Sonora", "Hotkeys")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        Text {
                            Layout.fillWidth: true
                            text: qsTranslate("Sonora", "Pad hotkeys are stored with the preset. Global registration needs the shortcut service planned for stage F7.")
                            color: Theme.textMuted
                            wrapMode: Text.WordWrap
                            font.family: Type.family
                            font.pixelSize: Type.body
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 4

                            Repeater {
                                model: page.pads

                                Rectangle {
                                    required property var modelData

                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 40
                                    radius: Theme.radiusMd
                                    color: Theme.surface
                                    border.width: 1
                                    border.color: Theme.border

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        spacing: 10

                                        Icon { name: "soundboard"; size: 14; color: Theme.accent }

                                        Text {
                                            Layout.fillWidth: true
                                            text: modelData.name
                                            color: Theme.text
                                            elide: Text.ElideRight
                                            font.family: Type.family
                                            font.pixelSize: 11
                                        }

                                        Text {
                                            text: modelData.hotkey || qsTranslate("Sonora", "Unassigned")
                                            color: modelData.hotkey ? Theme.accent : Theme.textDim
                                            font.family: Type.mono
                                            font.pixelSize: 10
                                        }
                                    }
                                }
                            }

                            EmptyState {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 120
                                visible: page.pads.length === 0
                                iconName: "soundboard"
                                title: qsTranslate("Sonora", "No pads yet")
                                body: qsTranslate("Sonora", "Import a pad on the Soundboard page to assign a hotkey.")
                            }
                        }
                    }

                    // ==========================================================
                    // Advanced
                    // ==========================================================
                    ColumnLayout {
                        spacing: 12

                        Text {
                            text: qsTranslate("Sonora", "Advanced")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: Type.heading
                            font.weight: Type.weightSemiBold
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Sink node")
                            value: page.engine.sink
                            mono: true
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Source node")
                            value: page.engine.source
                            mono: true
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Chain loaded")
                            value: page.engine.chainLoaded ? qsTranslate("Sonora", "Yes")
                                                           : qsTranslate("Sonora", "No")
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Last action")
                            value: page.engine.lastAction !== "" ? page.engine.lastAction : "—"
                            mono: true
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.border
                        }

                        Text {
                            text: qsTranslate("Sonora", "Engine error")
                            color: Theme.text
                            font.family: Type.family
                            font.pixelSize: 12
                            font.weight: Type.weightMedium
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 68
                            radius: Theme.radiusMd
                            color: Theme.well
                            border.width: 1
                            border.color: Theme.border

                            Text {
                                anchors.fill: parent
                                anchors.margins: 10
                                text: page.engine.error !== "" ? page.engine.error
                                                               : qsTranslate("Sonora", "No engine errors reported.")
                                color: page.engine.error !== "" ? Theme.danger : Theme.textDim
                                wrapMode: Text.WordWrap
                                font.family: Type.mono
                                font.pixelSize: 10
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.border
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Platform")
                            value: Preferences.platform + " · " + Preferences.desktopEnvironment
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Qt version")
                            value: Preferences.qtVersion
                            mono: true
                        }

                        FactRow {
                            Layout.fillWidth: true
                            label: qsTranslate("Sonora", "Version")
                            value: "v" + Preferences.appVersion
                            mono: true
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            Item { Layout.fillWidth: true }

                            AppButton {
                                text: qsTranslate("Sonora", "Reset preferences")
                                variant: "danger"
                                onClicked: Preferences.reset()
                            }
                        }
                    }
                }
            }
        }
    }
}
