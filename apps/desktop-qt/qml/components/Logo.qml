import QtQuick

// The official SONORA mark, used exactly as delivered. `sourceClipRect` trims
// the transparent padding of the 1254 px master so the mark fills its box
// without touching the asset itself.
Image {
    id: root

    property int size: 28

    readonly property real aspect: 950 / 628

    width: Math.round(size * aspect)
    height: size

    source: "qrc:/assets/sonora_logo_transparent.png"
    sourceClipRect: Qt.rect(152, 304, 950, 628)
    fillMode: Image.PreserveAspectFit
    smooth: true
    mipmap: true

    Accessible.role: Accessible.Graphic
    Accessible.name: "SONORA"
}
