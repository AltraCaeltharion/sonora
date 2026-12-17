import QtQuick
import io.sonora.qt

Item {
    EmptyState {
        anchors.fill: parent
        iconName: "routing"
        title: qsTranslate("Sonora", "In progress")
        body: qsTranslate("Sonora", "Live node diagnostics and routing helpers arrive in stage F7, wired to the real PipeWire graph.")
    }
}
