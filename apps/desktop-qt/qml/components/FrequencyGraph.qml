import QtQuick
import io.sonora.qt

// Frequency-response plot. `curve` is the real response in dB reported by the
// engine every second (`EngineController.curveJson`), log-spaced from 20 Hz to
// 20 kHz. When `interactive` is true the handles of the equalizer bands can be
// dragged vertically; the page receives `bandMoved(index, gainDb)` and writes
// the value back through the bridge.
Item {
    id: root

    property var curve: []
    property var bands: []
    property bool interactive: false

    property real minDb: -15
    property real maxDb: 15

    signal bandMoved(int index, real gainDb)
    signal bandSelected(int index)

    readonly property int hzMin: 20
    readonly property int hzMax: 20000

    function xFor(freq) {
        const t = Math.log(freq / hzMin) / Math.log(hzMax / hzMin);
        return t * width;
    }

    function freqFor(x) {
        const t = Math.max(0, Math.min(1, x / Math.max(1, width)));
        return hzMin * Math.pow(hzMax / hzMin, t);
    }

    function yFor(db) {
        const t = (db - minDb) / (maxDb - minDb);
        return height - t * height;
    }

    function dbFor(y) {
        return minDb + (1 - y / Math.max(1, height)) * (maxDb - minDb);
    }

    onCurveChanged: canvas.requestPaint()
    onBandsChanged: canvas.requestPaint()
    onWidthChanged: canvas.requestPaint()
    onHeightChanged: canvas.requestPaint()

    Canvas {
        id: canvas

        anchors.fill: parent
        renderTarget: Canvas.FramebufferObject
        antialiasing: true

        onPaint: {
            const ctx = getContext("2d");
            const w = width;
            const h = height;
            ctx.reset();
            ctx.clearRect(0, 0, w, h);

            // Grid: dB lines and decade markers.
            ctx.lineWidth = 1;
            ctx.strokeStyle = Qt.rgba(Theme.textDim.r, Theme.textDim.g, Theme.textDim.b, 0.16);
            ctx.fillStyle = Qt.rgba(Theme.textDim.r, Theme.textDim.g, Theme.textDim.b, 0.9);
            ctx.font = "10px " + Type.mono;
            for (let db = -12; db <= 12; db += 6) {
                const y = root.yFor(Math.max(root.minDb, Math.min(root.maxDb, db)));
                ctx.beginPath();
                ctx.moveTo(0, y);
                ctx.lineTo(w, y);
                ctx.stroke();
                ctx.fillText((db > 0 ? "+" : "") + db + " dB", 4, y - 4);
            }
            const ticks = [20, 100, 1000, 10000, 20000];
            const labels = ["20 Hz", "100 Hz", "1 kHz", "10 kHz", "20 kHz"];
            for (let i = 0; i < ticks.length; i++) {
                const x = root.xFor(ticks[i]);
                ctx.beginPath();
                ctx.moveTo(x, 0);
                ctx.lineTo(x, h);
                ctx.stroke();
                const align = i === 0 ? "left" : i === ticks.length - 1 ? "right" : "center";
                ctx.textAlign = align;
                ctx.fillText(labels[i], x, h - 6);
            }
            ctx.textAlign = "left";

            // Real engine response as a filled gradient area.
            const points = root.curve;
            if (points && points.length > 1) {
                const gradient = ctx.createLinearGradient(0, 0, 0, h);
                gradient.addColorStop(0, Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.30));
                gradient.addColorStop(1, Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.02));
                ctx.beginPath();
                ctx.moveTo(0, root.yFor(points[0]));
                for (let i = 1; i < points.length; i++) {
                    const x = (i / (points.length - 1)) * w;
                    ctx.lineTo(x, root.yFor(points[i]));
                }
                ctx.lineTo(w, h);
                ctx.lineTo(0, h);
                ctx.closePath();
                ctx.fillStyle = gradient;
                ctx.fill();

                ctx.beginPath();
                ctx.moveTo(0, root.yFor(points[0]));
                for (let i = 1; i < points.length; i++) {
                    const x = (i / (points.length - 1)) * w;
                    ctx.lineTo(x, root.yFor(points[i]));
                }
                ctx.strokeStyle = Theme.accent;
                ctx.lineWidth = 2;
                ctx.lineJoin = "round";
                ctx.stroke();
            }

            // Band handles.
            if (root.interactive && root.bands) {
                for (let i = 0; i < root.bands.length; i++) {
                    const band = root.bands[i];
                    const x = root.xFor(band.freq);
                    const y = root.yFor(Math.max(root.minDb, Math.min(root.maxDb, band.gainDb)));
                    ctx.beginPath();
                    ctx.arc(x, y, 5, 0, Math.PI * 2);
                    ctx.fillStyle = band.enabled ? Theme.accent : Theme.textDim;
                    ctx.fill();
                    ctx.lineWidth = 2;
                    ctx.strokeStyle = Theme.bg;
                    ctx.stroke();
                }
            }
        }
    }

    MouseArea {
        id: drag

        anchors.fill: parent
        enabled: root.interactive
        cursorShape: enabled ? Qt.SizeVerCursor : Qt.ArrowCursor

        property int activeBand: -1

        function nearestBand(mx) {
            let best = -1;
            let bestDistance = 18;
            for (let i = 0; i < root.bands.length; i++) {
                const distance = Math.abs(root.xFor(root.bands[i].freq) - mx);
                if (distance < bestDistance) {
                    bestDistance = distance;
                    best = i;
                }
            }
            return best;
        }

        onPressed: (mouse) => {
            activeBand = nearestBand(mouse.x);
            if (activeBand >= 0) {
                root.bandSelected(activeBand);
                root.bandMoved(activeBand, root.dbFor(mouse.y));
            }
        }
        onPositionChanged: (mouse) => {
            if (pressed && activeBand >= 0)
                root.bandMoved(activeBand, root.dbFor(mouse.y));
        }
        onReleased: activeBand = -1
    }
}
