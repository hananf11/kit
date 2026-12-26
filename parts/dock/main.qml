import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import "../theme/theme.js" as Theme

Scope {
    id: root
    // Filled by Kit from the settings in part.toml.
    property var settings: ({})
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

    // Pinned apps first, then other open ones, each app once.
    readonly property var items: {
        const pinned = (root.settings.pinned ?? "").split(",").map(id => id.trim()).filter(id => id.length > 0);
        const ids = pinned.concat(root.state.windows.map(w => w.app).filter(app => app !== ""));
        return Array.from(new Set(ids)).map(id => ({
            id: id,
            windows: root.state.windows.filter(w => w.app === id)
        }));
    }

    function open(item) {
        const windows = item.windows;
        if (windows.length === 0) {
            const app = DesktopEntries.heuristicLookup(item.id);
            Quickshell.execDetached([root.kit, "spawn"].concat(app ? Array.from(app.command) : [item.id]));
            return;
        }
        // Clicking again moves on to the app's next window.
        const at = windows.findIndex(w => w.focused);
        const next = windows[(at + 1) % windows.length];
        Quickshell.execDetached([root.kit, "focus", String(next.id)]);
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: panel
            required property var modelData
            screen: modelData
            visible: root.items.length > 0
            anchors.bottom: true
            margins.bottom: Theme.space
            implicitWidth: row.width + 2 * Theme.space
            implicitHeight: 56
            WlrLayershell.namespace: "kit-dock"
            color: "transparent"

            Rectangle {
                anchors.fill: parent
                radius: Theme.radius
                color: Qt.alpha(Theme.background, 0.9)

                Row {
                    id: row
                    anchors.centerIn: parent
                    spacing: 4

                    Repeater {
                        model: root.items
                        Rectangle {
                            id: item
                            required property var modelData
                            readonly property var app: DesktopEntries.heuristicLookup(modelData.id)
                            readonly property string name: app ? app.name : modelData.id
                            readonly property bool focused: modelData.windows.some(w => w.focused)
                            width: 48
                            height: 48
                            radius: Theme.radius
                            color: pointer.containsMouse || focused ? Theme.surface : "transparent"

                            IconImage {
                                id: icon
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: -3
                                implicitSize: 32
                                source: Quickshell.iconPath(item.app ? item.app.icon : item.modelData.id, true)
                            }
                            // An app without an icon shows its initial.
                            Text {
                                anchors.centerIn: icon
                                visible: icon.source.toString() === ""
                                text: item.name.charAt(0).toUpperCase()
                                color: Theme.text
                                font.pixelSize: Theme.fontSize * 1.5
                                font.bold: true
                            }
                            // Open: a short line, longer for the app in use.
                            Rectangle {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 2
                                visible: item.modelData.windows.length > 0
                                width: item.focused ? 16 : 6
                                height: 4
                                radius: 2
                                color: item.focused ? Theme.accent : Theme.muted
                            }
                            MouseArea {
                                id: pointer
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.open(item.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
