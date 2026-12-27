import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../motion"

Item {
    id: root
    property var state: ({ workspace: 1, windows: [] })
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"
    // Every cell is the same width, so moving the indicator never moves the numbers.
    readonly property int pillWidth: 28
    readonly property int pillHeight: 20
    readonly property int cellWidth: 28
    readonly property int gap: 6
    implicitWidth: row.width
    implicitHeight: pillHeight + 4

    Process {
        id: watch
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.windows)
                    root.state = message;
            }
        }
    }

    // The first four, and any other that is in use.
    readonly property var numbers: {
        const used = new Set(root.state.windows.map(w => w.workspace).concat([1, 2, 3, 4, root.state.workspace]));
        return Array.from(used).sort();
    }
    function go(number) {
        if (number >= 1 && number <= 9)
            Quickshell.execDetached([root.kit, "workspace", String(number)]);
    }

    WheelHandler {
        onWheel: event => root.go(root.state.workspace + (event.angleDelta.y > 0 ? -1 : 1))
    }

    // One pill for the current workspace, under the numbers. It glides from cell to cell and
    // keeps its size, so it is never drawn twice.
    Rectangle {
        id: indicator
        readonly property int index: Math.max(0, root.numbers.indexOf(root.state.workspace))
        x: index * (root.cellWidth + root.gap) + (root.cellWidth - width) / 2
        y: (root.height - height) / 2
        width: root.pillWidth
        height: root.pillHeight
        radius: Theme.radius
        color: Theme.accent
        Behavior on x {
            Glide {}
        }
    }

    Row {
        id: row
        spacing: root.gap
        Repeater {
            model: root.numbers
            Item {
                id: cell
                required property int modelData
                readonly property bool current: root.state.workspace === modelData
                readonly property bool used: root.state.windows.some(w => w.workspace === modelData)
                width: root.cellWidth
                height: root.height

                Rectangle {
                    id: mark
                    anchors.centerIn: parent
                    width: cell.current ? root.pillWidth : root.pillHeight
                    height: root.pillHeight
                    radius: Theme.radius
                    color: cell.current ? "transparent" : pointer.containsMouse ? Theme.surface : "transparent"
                    Behavior on color {
                        Tint {}
                    }
                }
                Text {
                    anchors.centerIn: parent
                    text: cell.modelData
                    color: cell.current ? Theme.background : cell.used ? Theme.text : Theme.muted
                    opacity: cell.current || cell.used ? 1 : 0.6
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                    font.bold: cell.current || cell.used
                }
                MouseArea {
                    id: pointer
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.go(cell.modelData)
                }
            }
        }
    }
}
