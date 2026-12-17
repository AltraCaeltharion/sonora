import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import io.sonora.qt
import io.sonora.core

// Application shell: navigation rail + shared header + page stack + persistent
// status bar. Pages stay alive in the StackLayout, and EngineController is
// created exactly once for the window.
ApplicationWindow {
    id: window

    width: 1160
    height: 740
    minimumWidth: 940
    minimumHeight: 600
    visible: true
    color: Theme.bg
    opacity: Preferences.transparency
    // Qt appends the application display name ("— Sonora") to the title.
    title: window.pageTitle

    readonly property var pageIds: ["home", "effects", "soundboard", "devices",
                                    "settings", "about", "help"]
    property string page: "home"

    readonly property string pageTitle: window.titleFor(window.page)
    readonly property string pageHint: window.hintFor(window.page)
    readonly property string pageIcon: window.iconFor(window.page)

    function titleFor(id) {
        switch (id) {
        case "effects":
            return qsTranslate("Sonora", "Effects");
        case "soundboard":
            return qsTranslate("Sonora", "Soundboard");
        case "devices":
            return qsTranslate("Sonora", "Devices");
        case "settings":
            return qsTranslate("Sonora", "Settings");
        case "about":
            return qsTranslate("Sonora", "About");
        case "help":
            return qsTranslate("Sonora", "Help");
        default:
            return qsTranslate("Sonora", "Home");
        }
    }

    function hintFor(id) {
        switch (id) {
        case "effects":
            return qsTranslate("Sonora", "Shape and enhance your sound");
        case "soundboard":
            return qsTranslate("Sonora", "Play sounds on demand");
        case "devices":
            return qsTranslate("Sonora", "Audio devices and routing");
        case "settings":
            return qsTranslate("Sonora", "Make SONORA yours");
        case "about":
            return qsTranslate("Sonora", "Version, license and runtime information");
        case "help":
            return qsTranslate("Sonora", "Guides for the current build");
        default:
            return qsTranslate("Sonora", "Audio workspace overview");
        }
    }

    function iconFor(id) {
        switch (id) {
        case "about":
            return "about";
        case "help":
            return "help";
        default:
            return id;
        }
    }

    function go(id) {
        if (window.pageIds.indexOf(id) !== -1)
            window.page = id;
    }

    function initialPage() {
        return window.pageIds.indexOf(Preferences.startTab) !== -1
                ? Preferences.startTab : "home";
    }

    function isTextInput(item) {
        return !!item && item.hasOwnProperty("cursorVisible");
    }

    // Map Qt key values to the canonical names stored by the Svelte
    // soundboard (KeyboardEvent.code): letters, digits, F-keys, named keys,
    // punctuation and numpad keys, including shifted punctuation.
    function keyNameFor(key, keypad) {
        if (keypad) {
            if (key >= Qt.Key_0 && key <= Qt.Key_9)
                return "Num" + (key - Qt.Key_0);
            switch (key) {
            case Qt.Key_Plus: return "Num+";
            case Qt.Key_Minus: return "Num-";
            case Qt.Key_Asterisk: return "Num*";
            case Qt.Key_Slash: return "Num/";
            case Qt.Key_Period:
            case Qt.Key_Delete: return "Num.";
            case Qt.Key_Enter: return "NumEnter";
            case Qt.Key_Insert: return "Num0";
            case Qt.Key_End: return "Num1";
            case Qt.Key_Down: return "Num2";
            case Qt.Key_PageDown: return "Num3";
            case Qt.Key_Left: return "Num4";
            case Qt.Key_Clear: return "Num5";
            case Qt.Key_Right: return "Num6";
            case Qt.Key_Home: return "Num7";
            case Qt.Key_Up: return "Num8";
            case Qt.Key_PageUp: return "Num9";
            default: break;
            }
        }
        if (key >= Qt.Key_A && key <= Qt.Key_Z)
            return String.fromCharCode(key);
        if (key >= Qt.Key_0 && key <= Qt.Key_9)
            return String.fromCharCode(key);
        if (key >= Qt.Key_F1 && key <= Qt.Key_F35)
            return "F" + (key - Qt.Key_F1 + 1);
        switch (key) {
        case Qt.Key_Space: return "Space";
        case Qt.Key_Return: return "Enter";
        case Qt.Key_Enter: return "NumEnter";
        case Qt.Key_Tab:
        case Qt.Key_Backtab: return "Tab";
        case Qt.Key_Backspace: return "Backspace";
        case Qt.Key_Delete: return "Delete";
        case Qt.Key_Insert: return "Insert";
        case Qt.Key_Home: return "Home";
        case Qt.Key_End: return "End";
        case Qt.Key_PageUp: return "PageUp";
        case Qt.Key_PageDown: return "PageDown";
        case Qt.Key_Escape: return "Esc";
        case Qt.Key_Up: return "Up";
        case Qt.Key_Down: return "Down";
        case Qt.Key_Left: return "Left";
        case Qt.Key_Right: return "Right";
        case Qt.Key_Minus:
        case Qt.Key_Underscore: return "-";
        case Qt.Key_Equal:
        case Qt.Key_Plus: return "=";
        case Qt.Key_BracketLeft:
        case Qt.Key_BraceLeft: return "[";
        case Qt.Key_BracketRight:
        case Qt.Key_BraceRight: return "]";
        case Qt.Key_Semicolon:
        case Qt.Key_Colon: return ";";
        case Qt.Key_Apostrophe:
        case Qt.Key_QuoteDbl: return "'";
        case Qt.Key_Comma:
        case Qt.Key_Less: return ",";
        case Qt.Key_Period:
        case Qt.Key_Greater: return ".";
        case Qt.Key_Slash:
        case Qt.Key_Question: return "/";
        case Qt.Key_Backslash:
        case Qt.Key_Bar: return "\\";
        case Qt.Key_QuoteLeft:
        case Qt.Key_AsciiTilde: return "`";
        case Qt.Key_Exclam: return "1";
        case Qt.Key_At: return "2";
        case Qt.Key_NumberSign: return "3";
        case Qt.Key_Dollar: return "4";
        case Qt.Key_Percent: return "5";
        case Qt.Key_AsciiCircum: return "6";
        case Qt.Key_Ampersand: return "7";
        case Qt.Key_Asterisk: return "8";
        case Qt.Key_ParenLeft: return "9";
        case Qt.Key_ParenRight: return "0";
        default: return "";
        }
    }

    function comboForKey(key, modifiers) {
        const keypad = (modifiers & Qt.KeypadModifier) !== 0;
        const name = window.keyNameFor(key, keypad);
        if (name === "")
            return "";
        const parts = [];
        if (modifiers & Qt.ControlModifier)
            parts.push("Ctrl");
        if (modifiers & Qt.AltModifier)
            parts.push("Alt");
        if (modifiers & Qt.ShiftModifier)
            parts.push("Shift");
        if (modifiers & Qt.MetaModifier)
            parts.push("Meta");
        parts.push(name);
        return parts.join("+");
    }

    function handlePadHotkey(event) {
        if (event.isAutoRepeat || window.isTextInput(window.activeFocusItem))
            return false;
        const combo = window.comboForKey(event.key, event.modifiers);
        if (combo === "")
            return false;
        let pads = [];
        try {
            pads = JSON.parse(engine.padsJson || "[]");
        } catch (error) {
            return false;
        }
        if (!Array.isArray(pads))
            return false;
        const wanted = combo.toLowerCase();
        for (let i = 0; i < pads.length; i++) {
            const stored = String(pads[i].hotkey || "").trim().toLowerCase();
            if (stored !== "" && stored === wanted) {
                engine.playPad(pads[i].id);
                return true;
            }
        }
        return false;
    }

    Component.onCompleted: {
        window.page = window.initialPage();
        contentColumn.forceActiveFocus();
    }

    background: Rectangle {
        color: Theme.bg
    }

    EngineController {
        id: engine
    }

    RowLayout {
        id: shell

        anchors.fill: parent
        spacing: 0

        // Pad hotkeys are matched on the focused window, like the Svelte
        // shell, and skipped while a text field (including the hotkey editor)
        // owns the keyboard. Global registration stays in stage F7.
        Keys.onPressed: (event) => {
            if (window.handlePadHotkey(event))
                event.accepted = true;
        }

        Sidebar {
            Layout.fillHeight: true
            engine: engine
            current: window.page
            onNavigate: (id) => window.go(id)
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            Item {
                id: contentColumn

                Layout.fillWidth: true
                Layout.fillHeight: true
                focus: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Theme.contentPadding
                    anchors.rightMargin: Theme.contentPadding
                    anchors.topMargin: 18
                    anchors.bottomMargin: 14
                    spacing: 14

                    HeaderBar {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Theme.headerHeight
                        engine: engine
                        pageIcon: window.pageIcon
                        title: window.pageTitle
                        subtitle: window.pageHint
                        onSettingsRequested: window.go("settings")
                    }

                    StackLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        currentIndex: window.pageIds.indexOf(window.page)

                        HomePage {
                            engine: engine
                            onNavigate: (id) => window.go(id)
                        }

                        EffectsPage {
                            engine: engine
                        }

                        SoundboardPage {
                            engine: engine
                        }

                        DevicesPage {
                            engine: engine
                        }

                        SettingsPage {
                            engine: engine
                            onNavigate: (id) => window.go(id)
                        }

                        AboutPage {
                            engine: engine
                            onNavigate: (id) => window.go(id)
                        }

                        HelpPage {
                            engine: engine
                        }
                    }
                }
            }

            StatusBar {
                Layout.fillWidth: true
                Layout.preferredHeight: Theme.footerHeight
                engine: engine
            }
        }
    }
}
