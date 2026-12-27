import QtQuick
import "../theme"

// The screens as they stand on the desk. Drag one to move it; click one to make it the main screen.
Item {
    id: map
    // The settings window.
    required property var app
    // How much of the area the arrangement fills, leaving room to drag around it.
    readonly property real fill: 0.7
    readonly property int tallest: 150
    // A press that moves less than this is a click.
    readonly property int slack: 6
    // How much of a shared edge a dropped screen keeps.
    readonly property real contact: 0.9
    readonly property var screens: app.screens
    // Where each box goes, in the screens' own pixels: a 4K screen is twice a 1080p one each way.
    readonly property var boxes: arrange(screens)
    readonly property real minX: Math.min(0, ...boxes.map(b => b.x))
    readonly property real minY: Math.min(0, ...boxes.map(b => b.y))
    readonly property real wide: Math.max(1, ...boxes.map(b => b.x + b.w)) - minX
    readonly property real high: Math.max(1, ...boxes.map(b => b.y + b.h)) - minY
    readonly property real ratio: Math.min(width * fill / wide, tallest * fill / high)
    height: tallest

    // Screens that touch for the pointer are drawn touching.
    function arrange(all) {
        const boxes = all.map(s => ({ w: s.width, h: s.height }));
        const placed = all.map(() => false);
        for (let turn = 0; turn < all.length; turn++) {
            let next = -1, beside = -1;
            all.forEach((s, i) => {
                if (placed[i] || next >= 0)
                    return;
                const j = all.findIndex((p, k) => placed[k] && touching(s, p));
                if (j >= 0 || turn === 0) {
                    next = i;
                    beside = j;
                }
            });
            if (next < 0)
                next = placed.indexOf(false);
            const box = boxes[next];
            if (beside < 0) {
                box.x = 0;
                box.y = 0;
            } else {
                const s = all[next], p = all[beside], b = boxes[beside];
                const across = s.x >= p.x + p.logicalWidth || s.x + s.logicalWidth <= p.x;
                box.x = !across ? b.x + (s.x - p.x) * b.w / p.logicalWidth
                    : s.x > p.x ? b.x + b.w : b.x - box.w;
                box.y = across ? b.y + (s.y - p.y) * b.h / p.logicalHeight
                    : s.y > p.y ? b.y + b.h : b.y - box.h;
            }
            placed[next] = true;
        }
        return boxes;
    }
    function touching(a, b) {
        const acrossX = a.x < b.x + b.logicalWidth && b.x < a.x + a.logicalWidth;
        const acrossY = a.y < b.y + b.logicalHeight && b.y < a.y + a.logicalHeight;
        return (acrossY && (a.x === b.x + b.logicalWidth || b.x === a.x + a.logicalWidth))
            || (acrossX && (a.y === b.y + b.logicalHeight || b.y === a.y + a.logicalHeight));
    }
    // The pointer's coordinates for a box dropped at x, y (screen pixels): the nearest side of
    // another screen, the same way along its edge.
    function dropped(index, x, y) {
        const s = screens[index], box = boxes[index];
        const clamp = (v, low, high) => Math.max(low, Math.min(high, v));
        let best = null;
        screens.forEach((p, i) => {
            if (i === index)
                return;
            const b = boxes[i];
            const down = clamp(y, b.y - box.h * contact, b.y + b.h * contact);
            const over = clamp(x, b.x - box.w * contact, b.x + b.w * contact);
            const alongY = p.y + (down - b.y) * p.logicalHeight / b.h;
            const alongX = p.x + (over - b.x) * p.logicalWidth / b.w;
            [
                { x: b.x - box.w, y: down, to: { x: p.x - s.logicalWidth, y: alongY } },
                { x: b.x + b.w, y: down, to: { x: p.x + p.logicalWidth, y: alongY } },
                { x: over, y: b.y - box.h, to: { x: alongX, y: p.y - s.logicalHeight } },
                { x: over, y: b.y + b.h, to: { x: alongX, y: p.y + p.logicalHeight } }
            ].forEach(side => {
                const away = (side.x - x) ** 2 + (side.y - y) ** 2;
                if (best === null || away < best.away)
                    best = { away: away, to: side.to };
            });
        });
        return best.to;
    }

    Repeater {
        model: map.screens
        Rectangle {
            id: box
            required property var modelData
            required property int index
            readonly property var place: map.boxes[index] ?? { x: 0, y: 0, w: 0, h: 0 }
            readonly property real restX: (map.width - map.wide * map.ratio) / 2 + (place.x - map.minX) * map.ratio
            readonly property real restY: (map.height - map.high * map.ratio) / 2 + (place.y - map.minY) * map.ratio
            x: restX
            y: restY
            z: held.drag.active ? 1 : 0
            width: place.w * map.ratio
            height: place.h * map.ratio
            radius: Theme.radius
            color: modelData.main && map.screens.length > 1 ? Theme.accent : Theme.surface
            border.width: 2
            border.color: Theme.background

            Column {
                anchors.centerIn: parent
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: box.index + 1
                    color: box.modelData.main && map.screens.length > 1 ? Theme.background : Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize * 2
                    font.weight: Font.Bold
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(implicitWidth, box.width - Theme.space)
                    elide: Text.ElideRight
                    text: box.modelData.name
                    color: box.modelData.main && map.screens.length > 1 ? Theme.background : Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
            }
            MouseArea {
                id: held
                property point from
                anchors.fill: parent
                enabled: map.screens.length > 1 && !map.app.busy
                cursorShape: drag.active ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                drag.target: box
                drag.threshold: map.slack
                // The page scrolls; it must not take the drag over.
                preventStealing: true
                onPressed: from = Qt.point(box.x, box.y)
                onReleased: {
                    if (Math.abs(box.x - from.x) + Math.abs(box.y - from.y) < map.slack) {
                        map.app.run(["main-screen", box.modelData.name], "main screen");
                    } else {
                        const to = map.dropped(box.index, box.place.x + (box.x - box.restX) / map.ratio,
                            box.place.y + (box.y - box.restY) / map.ratio);
                        map.app.run(["screen-place", box.modelData.name, String(Math.round(to.x)), String(Math.round(to.y))], "screen layout");
                    }
                    // Back to following the compositor, which has the last word on where it goes.
                    box.x = Qt.binding(() => box.restX);
                    box.y = Qt.binding(() => box.restY);
                }
            }
        }
    }
}
