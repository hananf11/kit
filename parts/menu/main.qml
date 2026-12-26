import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import "../theme/theme.js" as Theme

Scope {
    id: root
    property bool shown: false
    property string query: ""
    property int chosen: 0
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"

    Process {
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                if (JSON.parse(line).event === "menu") {
                    root.query = "";
                    root.chosen = 0;
                    root.shown = !root.shown;
                }
            }
        }
    }

    readonly property var actions: [
        { name: "Terminal", hint: "Alt+Enter", words: "shell console kitty", run: ["spawn", "kitty"] },
        { name: "Kit settings", hint: "Alt+S", words: "theme wallpaper preferences", run: ["spawn", root.kit, "open", "settings"] },
        { name: "Lock screen", hint: "Alt+L", words: "away", run: ["lock"] }
    ]
    // Actions first, then apps; a name that starts with what was typed wins.
    readonly property var results: {
        const wanted = root.query.toLowerCase();
        const apps = DesktopEntries.applications.values.filter(app => !app.noDisplay).map(app => ({
            name: app.name, hint: app.genericName, words: app.keywords.join(" "), icon: app.icon,
            run: ["spawn"].concat(app.runInTerminal ? ["kitty"] : [], Array.from(app.command))
        })).sort((a, b) => a.name.localeCompare(b.name));
        const all = root.actions.concat(apps);
        if (wanted === "")
            return all;
        const starts = all.filter(e => e.name.toLowerCase().startsWith(wanted));
        const holds = all.filter(e => !starts.includes(e)
            && (e.name + " " + e.hint + " " + e.words).toLowerCase().includes(wanted));
        return starts.concat(holds);
    }

    function run(entry) {
        if (!entry)
            return;
        root.shown = false;
        // The compositor starts it, so apps do not inherit the shell's environment.
        Quickshell.execDetached([root.kit].concat(entry.run));
    }

    LazyLoader {
        active: root.shown

        PanelWindow {
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
            WlrLayershell.namespace: "kit-menu"
            color: "transparent"

            MouseArea {
                anchors.fill: parent
                onClicked: root.shown = false
            }

            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: parent.height * 0.18
                width: 560
                height: column.height + 2 * Theme.space
                radius: Theme.radius
                color: Theme.background
                border.width: 1
                border.color: Theme.surface

                MouseArea {
                    anchors.fill: parent
                }

                Column {
                    id: column
                    x: Theme.space
                    y: Theme.space
                    width: parent.width - 2 * Theme.space
                    spacing: Theme.space

                    Item {
                        width: parent.width
                        height: 40

                        TextInput {
                            id: entry
                            anchors.fill: parent
                            anchors.leftMargin: Theme.space * 1.5
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.text
                            font.pixelSize: Theme.fontSize * 1.3
                            focus: true
                            Component.onCompleted: forceActiveFocus()
                            onTextChanged: {
                                root.query = text;
                                root.chosen = 0;
                            }
                            Keys.onEscapePressed: root.shown = false
                            Keys.onUpPressed: root.chosen = Math.max(0, root.chosen - 1)
                            Keys.onDownPressed: root.chosen = Math.min(root.results.length - 1, root.chosen + 1)
                            Keys.onReturnPressed: root.run(root.results[root.chosen])
                        }
                        Text {
                            anchors.fill: entry
                            verticalAlignment: Text.AlignVCenter
                            visible: entry.text === ""
                            text: "Search apps and actions"
                            color: Theme.muted
                            font.pixelSize: Theme.fontSize * 1.3
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.surface
                    }

                    ListView {
                        id: list
                        width: parent.width
                        height: Math.min(contentHeight, 8 * 40)
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: root.results
                        currentIndex: root.chosen
                        delegate: Rectangle {
                            id: row
                            required property var modelData
                            required property int index
                            width: list.width
                            height: 40
                            radius: Theme.radius
                            color: index === root.chosen ? Theme.surface : "transparent"

                            IconImage {
                                id: icon
                                x: Theme.space
                                anchors.verticalCenter: parent.verticalCenter
                                implicitSize: 24
                                source: row.modelData.icon ? Quickshell.iconPath(row.modelData.icon, true) : ""
                            }
                            Text {
                                anchors.left: icon.right
                                anchors.leftMargin: Theme.space * 1.5
                                anchors.verticalCenter: parent.verticalCenter
                                text: row.modelData.name
                                color: Theme.text
                                font.pixelSize: Theme.fontSize
                            }
                            Text {
                                anchors.right: parent.right
                                anchors.rightMargin: Theme.space * 1.5
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.min(implicitWidth, row.width * 0.4)
                                elide: Text.ElideRight
                                text: row.modelData.hint
                                color: Theme.muted
                                font.pixelSize: Theme.smallFontSize
                            }
                            MouseArea {
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onPositionChanged: root.chosen = row.index
                                onClicked: root.run(row.modelData)
                            }
                        }
                    }

                    Text {
                        visible: root.results.length === 0
                        width: parent.width
                        height: 40
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: "Nothing matches. Try fewer letters."
                        color: Theme.muted
                        font.pixelSize: Theme.fontSize
                    }
                }
            }
        }
    }
}
