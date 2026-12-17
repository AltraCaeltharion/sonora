import QtQuick
import QtQuick.Layouts
import io.sonora.qt

// Real output meter, fed by EngineController.peakLeft/peakRight at 30 Hz.
Panel {
    id: root

    required property EngineController engine

    padding: 10

    RowLayout {
        width: parent.width
        height: implicitHeight
        spacing: 12

        Text {
            text: qsTranslate("Sonora", "Output")
            color: Theme.textMuted
            font.family: Type.family
            font.pixelSize: 10
            font.weight: Type.weightSemiBold
            font.letterSpacing: 1.2
            font.capitalization: Font.AllUppercase
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 7

            Text {
                text: "L"
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 10
            }

            LevelMeter {
                Layout.fillWidth: true
                level: root.engine.peakLeft
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 7

            Text {
                text: "R"
                color: Theme.textDim
                font.family: Type.mono
                font.pixelSize: 10
            }

            LevelMeter {
                Layout.fillWidth: true
                level: root.engine.peakRight
            }
        }

        Row {
            spacing: 10
            visible: root.width > 720

            Repeater {
                model: ["-60", "-30", "-12", "0"]

                Text {
                    required property string modelData
                    text: modelData
                    color: Theme.textDim
                    font.family: Type.mono
                    font.pixelSize: 9
                }
            }
        }
    }
}
