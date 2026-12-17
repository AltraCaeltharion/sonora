import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt

// Effects workspace. Everything shown here comes from the live engine: the
// response curve, the equalizer bands, the limiter state and the extra modules
// in the preset. FFT bins are not exposed by the engine yet, so the analyser
// controls that need them stay disabled with an explicit explanation.
Item {
    id: page

    required property EngineController engine

    property string tab: "output"
    property var preset: ({})
    property var bands: []
    property var curve: []
    property var streams: []
    property int selectedBand: 0
    property string selectedModule: "eq"

    readonly property var extras: page.preset && page.preset.extras ? page.preset.extras : []
    readonly property bool eqEnabled: page.bands.some(b => b.enabled)

    function refresh() {
        let parsed = null;
        try {
            parsed = JSON.parse(page.engine.presetJson || "null");
        } catch (error) {
            parsed = null;
        }
        page.preset = parsed || ({});
        page.bands = (page.preset.bands || []).map(b => ({
            freq: b.freq,
            gainDb: b.gain_db,
            q: b.q,
            kind: b.kind,
            enabled: b.enabled
        }));
        try {
            page.curve = JSON.parse(page.engine.curveJson || "[]");
        } catch (error) {
            page.curve = [];
        }
        try {
            page.streams = JSON.parse(page.engine.streamsJson || "[]");
        } catch (error) {
            page.streams = [];
        }
        if (page.selectedBand >= page.bands.length)
            page.selectedBand = 0;
    }

    function replaceArray(items) {
        page.bands = items;
        page.preset = Object.assign({}, page.preset, { bands: items.map(b => ({
            freq: b.freq,
            gain_db: b.gainDb,
            q: b.q,
            kind: b.kind,
            enabled: b.enabled
        })) });
    }

    function setGain(index, value) {
        if (index < 0 || index >= page.bands.length)
            return;
        const next = page.bands.slice();
        next[index] = Object.assign({}, next[index], { gainDb: value });
        page.replaceArray(next);
    }

    function bandLabel(kind) {
        switch (kind) {
        case "LowShelf":
            return qsTranslate("Sonora", "Low shelf");
        case "HighShelf":
            return qsTranslate("Sonora", "High shelf");
        case "HighPass":
            return qsTranslate("Sonora", "High pass");
        case "LowPass":
            return qsTranslate("Sonora", "Low pass");
        default:
            return qsTranslate("Sonora", "Peaking");
        }
    }

    function bandKindId(kind) {
        switch (kind) {
        case "LowShelf":
            return "low_shelf";
        case "HighShelf":
            return "high_shelf";
        case "HighPass":
            return "high_pass";
        case "LowPass":
            return "low_pass";
        default:
            return "peaking";
        }
    }

    function extraTitle(kind) {
        switch (kind) {
        case "compressor":
            return qsTranslate("Sonora", "Compressor");
        case "reverb":
            return qsTranslate("Sonora", "Reverb");
        case "noise_gate":
            return qsTranslate("Sonora", "Noise gate");
        case "limiter":
            return qsTranslate("Sonora", "Limiter");
        case "gain":
            return qsTranslate("Sonora", "Gain");
        case "convolver":
            return qsTranslate("Sonora", "Convolver");
        case "dc_block":
            return qsTranslate("Sonora", "DC blocker");
        default:
            return kind;
        }
    }

    function extraIcon(kind) {
        switch (kind) {
        case "compressor":
            return "effects";
        case "reverb":
            return "waveform";
        case "noise_gate":
            return "mic";
        case "limiter":
            return "headphones";
        default:
            return "cpu";
        }
    }

    Component.onCompleted: refresh()

    Connections {
        target: page.engine
        function onPresetJsonChanged() { page.refresh(); }
        function onCurveJsonChanged() {
            try {
                page.curve = JSON.parse(page.engine.curveJson || "[]");
            } catch (error) {
                page.curve = [];
            }
        }
        function onStreamsJsonChanged() {
            try {
                page.streams = JSON.parse(page.engine.streamsJson || "[]");
            } catch (error) {
                page.streams = [];
            }
        }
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

            width: scroller.width - (effectsScroll.visible ? 12 : 0)
            height: implicitHeight
            spacing: 14

            // --- Analyser --------------------------------------------------
            Panel {
                Layout.fillWidth: true
                Layout.preferredHeight: 218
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

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0

                            Text {
                                text: qsTranslate("Sonora", "Frequency response")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Real equalizer response from the engine. FFT bins are not exposed yet.")
                                color: Theme.textDim
                                elide: Text.ElideRight
                                font.family: Type.family
                                font.pixelSize: 10
                            }
                        }

                        Text {
                            text: qsTranslate("Sonora", "FFT")
                            color: Theme.textDim
                            font.family: Type.family
                            font.pixelSize: 10
                        }

                        AppCombo {
                            Layout.preferredWidth: 86
                            implicitHeight: 30
                            enabled: false
                            model: ["4096", "2048", "1024"]
                            Tip {
                                visible: fftHover.hovered
                                text: qsTranslate("Sonora", "The engine does not report FFT bins yet.")
                            }
                            HoverHandler { id: fftHover }
                        }

                        Text {
                            text: qsTranslate("Sonora", "Smoothing")
                            color: Theme.textDim
                            font.family: Type.family
                            font.pixelSize: 10
                        }

                        AppCombo {
                            Layout.preferredWidth: 96
                            implicitHeight: 30
                            enabled: false
                            model: [qsTranslate("Sonora", "Medium")]
                        }

                        Row {
                            spacing: 5
                            AppSwitch { checked: false; enabled: false }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTranslate("Sonora", "Peak hold")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }
                        }

                        Row {
                            spacing: 5
                            AppSwitch { checked: false; enabled: false }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: qsTranslate("Sonora", "Freeze")
                                color: Theme.textDim
                                font.family: Type.family
                                font.pixelSize: 10
                            }
                        }
                    }

                    FrequencyGraph {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        curve: page.curve
                        bands: page.bands
                        interactive: false
                    }
                }
            }

            // --- Chain tabs ------------------------------------------------
            RowLayout {
                Layout.fillWidth: true
                spacing: 4

                Repeater {
                    model: [
                        { "id": "output", "label": qsTranslate("Sonora", "Output"), "icon": "volume" },
                        { "id": "input", "label": qsTranslate("Sonora", "Input"), "icon": "mic" },
                        { "id": "players", "label": qsTranslate("Sonora", "Players"), "icon": "play" },
                        { "id": "recorders", "label": qsTranslate("Sonora", "Recorders"), "icon": "headphones" }
                    ]

                    delegate: Item {
                        id: tabItem

                        required property var modelData

                        Layout.preferredWidth: tabRow.implicitWidth + 26
                        Layout.preferredHeight: 38
                        implicitWidth: tabRow.implicitWidth + 26

                        Rectangle {
                            anchors.fill: parent
                            anchors.bottomMargin: 2
                            radius: Theme.radiusMd
                            color: page.tab === tabItem.modelData.id ? Theme.accentSoft
                                   : tabHover.hovered ? Theme.raised : "transparent"
                        }

                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            width: parent.width - 12
                            height: 2
                            radius: 1
                            color: Theme.accent
                            visible: page.tab === tabItem.modelData.id
                        }

                        Row {
                            id: tabRow

                            anchors.centerIn: parent
                            spacing: 8

                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                name: tabItem.modelData.icon
                                size: 16
                                color: page.tab === tabItem.modelData.id ? Theme.accent : Theme.textMuted
                            }

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: tabItem.modelData.label
                                color: page.tab === tabItem.modelData.id ? Theme.text : Theme.textMuted
                                font.family: Type.family
                                font.pixelSize: 12
                                font.weight: page.tab === tabItem.modelData.id ? Type.weightSemiBold
                                                                               : Type.weightMedium
                            }
                        }

                        HoverHandler { id: tabHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: page.tab = tabItem.modelData.id }
                    }
                }

                Item { Layout.fillWidth: true }

                AppButton {
                    visible: page.tab === "output"
                    variant: "ghost"
                    text: qsTranslate("Sonora", "Bypass all")
                    iconName: "reset"
                    enabled: false
                    Tip {
                        visible: bypassHover.hovered
                        text: qsTranslate("Sonora", "A global bypass is not available in the engine yet.")
                    }
                    HoverHandler { id: bypassHover }
                }
            }

            // --- Output chain + equalizer ----------------------------------
            // The engine runs one shared chain, so only Output edits it. The
            // Input tab shows the shared-chain note instead of a second control.
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 396
                spacing: 14
                visible: page.tab === "output"

                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 5
                    Layout.minimumWidth: 330
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 8
                        clip: true

                        RowLayout {
                            Layout.fillWidth: true

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0

                                Text {
                                    text: qsTranslate("Sonora", "Effects chain")
                                    color: Theme.text
                                    font.family: Type.family
                                    font.pixelSize: Type.title
                                    font.weight: Type.weightSemiBold
                                }

                                Text {
                                    text: qsTranslate("Sonora", "Manage the modules and their order")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }
                            }

                            AppButton {
                                id: addEffectButton

                                text: qsTranslate("Sonora", "Add effect")
                                iconName: "plus"
                                onClicked: addMenu.popup(addEffectButton, 0,
                                                         addEffectButton.height + 6)
                            }
                        }

                        Column {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            spacing: 2

                            ChainRow {
                                width: parent.width
                                icon: "effects"
                                title: qsTranslate("Sonora", "Equalizer")
                                subtitle: page.bands.length + " " + qsTranslate("Sonora", "bands")
                                kind: "eq"
                                moduleOn: page.eqEnabled
                                selected: page.selectedModule === "eq"
                                onToggleRequested: page.engine.updateEq(!page.eqEnabled)
                                onConfigureRequested: page.selectedModule = "eq"
                            }

                            ChainRow {
                                width: parent.width
                                icon: "headphones"
                                title: qsTranslate("Sonora", "Limiter")
                                subtitle: qsTranslate("Sonora", "Prevent clipping")
                                kind: "limiter"
                                moduleOn: page.preset.limiter ? page.preset.limiter.enabled : false
                                selected: page.selectedModule === "limiter"
                                onToggleRequested: page.engine.updateLimiter(!(page.preset.limiter && page.preset.limiter.enabled))
                                onConfigureRequested: page.selectedModule = "limiter"
                            }

                            Repeater {
                                model: page.extras

                                ChainRow {
                                    required property var modelData

                                    width: parent.width
                                    icon: page.extraIcon(modelData.kind)
                                    title: page.extraTitle(modelData.kind)
                                    subtitle: modelData.ir ? modelData.ir : qsTranslate("Sonora", "Additional module")
                                    kind: "extra"
                                    moduleOn: modelData.enabled
                                    selected: page.selectedModule === String(modelData.id)
                                    removable: true
                                    onToggleRequested: page.engine.updateExtra(modelData.id, !modelData.enabled)
                                    onConfigureRequested: page.selectedModule = String(modelData.id)
                                    onRemoveRequested: page.engine.removeExtra(modelData.id)
                                }
                            }
                        }
                    }
                }

                Panel {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredWidth: 6
                    Layout.minimumWidth: 380
                    padding: 14

                    ColumnLayout {
                        width: parent.width
                        height: parent.height
                        spacing: 8

                        // Equalizer header
                        RowLayout {
                            Layout.fillWidth: true
                            visible: page.selectedModule === "eq"

                            Icon { name: "waveform"; size: 17; color: Theme.accent }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0

                                Text {
                                    text: qsTranslate("Sonora", "Equalizer")
                                    color: Theme.text
                                    font.family: Type.family
                                    font.pixelSize: Type.title
                                    font.weight: Type.weightSemiBold
                                }

                                Text {
                                    text: qsTranslate("Sonora", "Drag a point or use the controls")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }
                            }

                            AppSwitch {
                                checked: page.eqEnabled
                                onToggled: page.engine.updateEq(!page.eqEnabled)
                            }
                        }

                        // Limiter header
                        RowLayout {
                            Layout.fillWidth: true
                            visible: page.selectedModule === "limiter"

                            Icon { name: "headphones"; size: 17; color: Theme.accent }

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "Limiter")
                                color: Theme.text
                                font.family: Type.family
                                font.pixelSize: Type.title
                                font.weight: Type.weightSemiBold
                            }

                            AppSwitch {
                                checked: page.preset.limiter ? page.preset.limiter.enabled : false
                                onToggled: page.engine.updateLimiter(!(page.preset.limiter && page.preset.limiter.enabled))
                            }
                        }

                        FrequencyGraph {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.minimumHeight: 150
                            visible: page.selectedModule === "eq"
                            curve: page.curve
                            bands: page.bands
                            interactive: true
                            onBandMoved: (index, gainDb) => page.setGain(index, gainDb)
                            onBandSelected: (index) => page.selectedBand = index
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: page.selectedModule === "eq"
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                AppCombo {
                                    id: kindCombo

                                    Layout.preferredWidth: 140
                                    implicitHeight: 30
                                    model: [qsTranslate("Sonora", "Peaking"),
                                            qsTranslate("Sonora", "Low shelf"),
                                            qsTranslate("Sonora", "High shelf"),
                                            qsTranslate("Sonora", "High pass"),
                                            qsTranslate("Sonora", "Low pass")]
                                    currentIndex: {
                                        const kinds = ["Peaking", "LowShelf", "HighShelf", "HighPass", "LowPass"];
                                        const band = page.bands[page.selectedBand];
                                        return band ? Math.max(0, kinds.indexOf(band.kind)) : 0;
                                    }
                                    onActivated: {
                                        const kinds = ["peaking", "low_shelf", "high_shelf", "high_pass", "low_pass"];
                                        page.engine.setBandKind(page.selectedBand, kinds[kindCombo.currentIndex]);
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    text: page.bands[page.selectedBand]
                                          ? (page.bands[page.selectedBand].freq >= 1000
                                             ? (page.bands[page.selectedBand].freq / 1000).toFixed(2) + " kHz"
                                             : Math.round(page.bands[page.selectedBand].freq) + " Hz")
                                          : "—"
                                    color: Theme.textMuted
                                    font.family: Type.mono
                                    font.pixelSize: 11
                                }

                                Text {
                                    text: page.bands[page.selectedBand]
                                          ? (page.bands[page.selectedBand].gainDb > 0 ? "+" : "")
                                            + page.bands[page.selectedBand].gainDb.toFixed(1) + " dB"
                                          : "—"
                                    color: Theme.accent
                                    font.family: Type.mono
                                    font.pixelSize: 11
                                }

                                AppButton {
                                    text: qsTranslate("Sonora", "Reset")
                                    variant: "ghost"
                                    implicitHeight: 30
                                    onClicked: page.engine.resetEq()
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.preferredWidth: 42
                                    text: qsTranslate("Sonora", "Gain")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }

                                AppSlider {
                                    id: bandGainSlider

                                    Layout.fillWidth: true
                                    implicitHeight: 26
                                    from: -15
                                    to: 15
                                    stepSize: 0.1
                                    value: page.bands[page.selectedBand] ? page.bands[page.selectedBand].gainDb : 0
                                    onMoved: page.engine.setBandGain(page.selectedBand, value)
                                }

                                Text {
                                    Layout.preferredWidth: 52
                                    horizontalAlignment: Text.AlignRight
                                    text: bandGainSlider.value.toFixed(1) + " dB"
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.preferredWidth: 42
                                    text: qsTranslate("Sonora", "Q factor")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }

                                AppSlider {
                                    id: bandQSlider

                                    Layout.fillWidth: true
                                    implicitHeight: 26
                                    from: 0.2
                                    to: 10
                                    stepSize: 0.1
                                    value: page.bands[page.selectedBand] ? page.bands[page.selectedBand].q : 1
                                    onMoved: page.engine.setBandQ(page.selectedBand, value)
                                }

                                Text {
                                    Layout.preferredWidth: 52
                                    horizontalAlignment: Text.AlignRight
                                    text: bandQSlider.value.toFixed(1)
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.preferredWidth: 42
                                    text: qsTranslate("Sonora", "Frequency")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 10
                                }

                                AppSlider {
                                    id: bandFreqSlider

                                    Layout.fillWidth: true
                                    implicitHeight: 26
                                    from: Math.log(20)
                                    to: Math.log(20000)
                                    stepSize: 0.01
                                    value: page.bands[page.selectedBand]
                                           ? Math.log(page.bands[page.selectedBand].freq) : Math.log(1000)
                                    onMoved: page.engine.setBandFreq(page.selectedBand, Math.exp(value))
                                }

                                Text {
                                    Layout.preferredWidth: 52
                                    horizontalAlignment: Text.AlignRight
                                    text: page.bands[page.selectedBand] && Math.exp(bandFreqSlider.value) >= 1000
                                          ? (Math.exp(bandFreqSlider.value) / 1000).toFixed(1) + "k"
                                          : Math.round(Math.exp(bandFreqSlider.value)) + "Hz"
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }
                        }

                        // Limiter controls
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            visible: page.selectedModule === "limiter"
                            spacing: 14

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 1
                                color: Theme.border
                            }

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "The brick-wall limiter protects the virtual microphone from clipping. Threshold and release are applied to the live chain.")
                                color: Theme.textMuted
                                wrapMode: Text.WordWrap
                                font.family: Type.family
                                font.pixelSize: Type.body
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.preferredWidth: 80
                                    text: qsTranslate("Sonora", "Threshold")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 11
                                }

                                AppSlider {
                                    id: limiterThresholdSlider

                                    Layout.fillWidth: true
                                    from: -24
                                    to: 0
                                    stepSize: 0.5
                                    value: page.preset.limiter ? page.preset.limiter.threshold_db : -1
                                    onMoved: page.engine.updateLimiterThreshold(value)
                                }

                                Text {
                                    Layout.preferredWidth: 46
                                    horizontalAlignment: Text.AlignRight
                                    text: limiterThresholdSlider.value.toFixed(1) + " dB"
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10

                                Text {
                                    Layout.preferredWidth: 80
                                    text: qsTranslate("Sonora", "Release")
                                    color: Theme.textDim
                                    font.family: Type.family
                                    font.pixelSize: 11
                                }

                                AppSlider {
                                    id: limiterReleaseSlider

                                    Layout.fillWidth: true
                                    from: 10
                                    to: 1000
                                    stepSize: 5
                                    value: page.preset.limiter ? page.preset.limiter.release_ms : 120
                                    onMoved: page.engine.updateLimiterRelease(value)
                                }

                                Text {
                                    Layout.preferredWidth: 46
                                    horizontalAlignment: Text.AlignRight
                                    text: Math.round(limiterReleaseSlider.value) + " ms"
                                    color: Theme.text
                                    font.family: Type.mono
                                    font.pixelSize: 10
                                }
                            }

                            Item { Layout.fillHeight: true }
                        }

                        // Extra module explanation
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            visible: page.selectedModule !== "eq" && page.selectedModule !== "limiter"
                            spacing: 12

                            Text {
                                Layout.fillWidth: true
                                text: qsTranslate("Sonora", "This module is hosted by PipeWire. Enable it in the chain list; parameters keep the values stored in the preset.")
                                color: Theme.textMuted
                                wrapMode: Text.WordWrap
                                font.family: Type.family
                                font.pixelSize: Type.body
                            }

                            FactRow {
                                Layout.fillWidth: true
                                label: qsTranslate("Sonora", "Module")
                                value: {
                                    for (let i = 0; i < page.extras.length; i++)
                                        if (String(page.extras[i].id) === page.selectedModule)
                                            return page.extraTitle(page.extras[i].kind);
                                    return "—";
                                }
                            }

                            Item { Layout.fillHeight: true }
                        }
                    }
                }
            }

            // --- Shared input explanation ---------------------------------
            Panel {
                Layout.fillWidth: true
                Layout.preferredHeight: 396
                visible: page.tab === "input"
                padding: 14

                EmptyState {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 48, 460)
                    iconName: "mic"
                    title: qsTranslate("Sonora", "Input chain is shared")
                    body: qsTranslate("Sonora", "The engine currently runs one chain for the virtual microphone. A separate input chain is tracked for stage F3.")
                }
            }

            // --- Players / recorders --------------------------------------
            Panel {
                Layout.fillWidth: true
                Layout.preferredHeight: 360
                Layout.fillHeight: true
                visible: page.tab === "players" || page.tab === "recorders"
                padding: 14

                ColumnLayout {
                    width: parent.width
                    height: parent.height
                    spacing: 8

                    Text {
                        text: page.tab === "players" ? qsTranslate("Sonora", "Playback streams")
                                                      : qsTranslate("Sonora", "Recording streams")
                        color: Theme.text
                        font.family: Type.family
                        font.pixelSize: Type.title
                        font.weight: Type.weightSemiBold
                    }

                    Text {
                        Layout.fillWidth: true
                        text: qsTranslate("Sonora", "Live PipeWire streams reported by the engine. Volume and mute are applied immediately.")
                        color: Theme.textDim
                        font.family: Type.family
                        font.pixelSize: 10
                    }

                    ListView {
                        id: streamList

                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 4
                        model: page.streams.filter(stream => stream.playback === (page.tab === "players"))

                        delegate: Rectangle {
                            required property var modelData

                            width: streamList.width
                            height: 48
                            radius: Theme.radiusMd
                            color: Theme.surface
                            border.width: 1
                            border.color: Theme.border

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 10
                                spacing: 10

                                Icon {
                                    name: modelData.playback ? "volume" : "mic"
                                    size: 15
                                    color: Theme.accent
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1

                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.app || modelData.name
                                        color: Theme.text
                                        elide: Text.ElideRight
                                        font.family: Type.family
                                        font.pixelSize: 12
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        text: modelData.title || modelData.name
                                        color: Theme.textDim
                                        elide: Text.ElideRight
                                        font.family: Type.family
                                        font.pixelSize: 10
                                    }
                                }

                                AppSlider {
                                    id: streamVolumeSlider

                                    Layout.preferredWidth: 130
                                    implicitHeight: 24
                                    from: 0
                                    to: 1.5
                                    stepSize: 0.01
                                    value: modelData.volume
                                    onMoved: page.engine.updateStreamVolume(modelData.id, value)
                                }

                                AppButton {
                                    variant: modelData.muted ? "primary" : "ghost"
                                    iconOnly: true
                                    iconName: "volume"
                                    iconSize: 14
                                    implicitHeight: 28
                                    implicitWidth: 28
                                    onClicked: page.engine.updateStreamMute(modelData.id, !modelData.muted)
                                }
                            }
                        }

                        EmptyState {
                            anchors.fill: parent
                            visible: streamList.count === 0
                            iconName: page.tab === "players" ? "volume" : "mic"
                            title: page.tab === "players" ? qsTranslate("Sonora", "No playback streams")
                                                          : qsTranslate("Sonora", "No recording streams")
                            body: qsTranslate("Sonora", "Start audio in another application and it will appear here.")
                        }
                    }
                }
            }
        }

        ScrollBar.vertical: ScrollBar {
            id: effectsScroll
            policy: ScrollBar.AsNeeded
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: Theme.border
            }
            background: Item {}
        }
    }

    Menu {
        id: addMenu

        width: 220
        background: Rectangle {
            color: Theme.panel
            radius: Theme.radiusMd
            border.width: 1
            border.color: Theme.borderStrong
        }

        AppMenuItem {
            text: qsTranslate("Sonora", "Compressor")
            onTriggered: page.engine.addExtra("compressor")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "Reverb")
            onTriggered: page.engine.addExtra("reverb")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "Noise gate")
            onTriggered: page.engine.addExtra("noise_gate")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "Limiter")
            onTriggered: page.engine.addExtra("limiter")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "Gain")
            onTriggered: page.engine.addExtra("gain")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "Convolver")
            onTriggered: page.engine.addExtra("convolver")
        }
        AppMenuItem {
            text: qsTranslate("Sonora", "DC blocker")
            onTriggered: page.engine.addExtra("dc_block")
        }
    }
}
