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
    readonly property var screens: app.screens
    readonly property real wide: Math.max(1, ...screens.map(s => s.x + s.logicalWidth))
    readonly property real high: Math.max(1, ...screens.map(s => s.y + s.logicalHeight))
    readonly property real ratio: Math.min(width * fill / wide, tallest * fill / high)
    height: tallest

    Repeater {
        model: map.screens
        Rectangle {
            id: box
            required property var modelData
            required property int index
            readonly property real restX: (map.width - map.wide * map.ratio) / 2 + modelData.x * map.ratio
            readonly property real restY: (map.height - map.high * map.ratio) / 2 + modelData.y * map.ratio
            x: restX
            y: restY
            z: held.drag.active ? 1 : 0
            width: modelData.logicalWidth * map.ratio
            height: modelData.logicalHeight * map.ratio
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
                        const x = Math.round(box.modelData.x + (box.x - box.restX) / map.ratio);
                        const y = Math.round(box.modelData.y + (box.y - box.restY) / map.ratio);
                        map.app.run(["screen-place", box.modelData.name, String(x), String(y)], "screen layout");
                    }
                    // Back to following the compositor, which has the last word on where it goes.
                    box.x = Qt.binding(() => box.restX);
                    box.y = Qt.binding(() => box.restY);
                }
            }
        }
    }
}
