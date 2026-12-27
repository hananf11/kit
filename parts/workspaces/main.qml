import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../motion"

Row {
    id: root
    spacing: 2
    property var state: ({ workspace: 1, windows: [] })
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"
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

    Repeater {
        model: root.numbers
        Item {
            id: cell
            required property int modelData
            readonly property bool current: root.state.workspace === modelData
            readonly property bool used: root.state.windows.some(w => w.workspace === modelData)
            width: mark.width + Theme.space
            height: 24

            Rectangle {
                id: mark
                anchors.centerIn: parent
                width: cell.current ? 34 : 22
                height: 22
                radius: height / 2
                color: cell.current ? Theme.accent : pointer.containsMouse ? Theme.surface : "transparent"
                Behavior on width {
                    Glide {}
                }
                Behavior on color {
                    Tint {}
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
