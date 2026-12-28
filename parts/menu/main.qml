import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons

Scope {
    id: root
    property bool shown: false
    property string query: ""
    property int chosen: 0
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"
    readonly property int cardWidth: 560
    readonly property int rowHeight: 40
    readonly property int visibleRows: 8

    Process {
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.windows)
                    root.windows = message.windows;
                if (message.workspace)
                    root.workspace = message.workspace;
                const main = message.screens?.find(screen => screen.main);
                if (main)
                    root.mainName = main.name;
                if (message.event === "menu") {
                    root.query = "";
                    root.chosen = 0;
                    root.shown = message.open === true;
                }
            }
        }
    }

    property var windows: []
    property string mainName: ""
    property int workspace: 1
    readonly property var actions: [
        { name: "Terminal", symbol: "terminal-window", hint: "Super+Enter", words: "shell console kitty", run: ["spawn", "kitty"] },
        { name: "Kit settings", symbol: "gear", hint: "Super+S", words: "theme wallpaper preferences", shell: [root.kit, "open", "settings"] },
        { name: "Lock screen", symbol: "lock", hint: "Super+L", words: "away", run: ["lock"] }
    ]
    // The app list is the slow part of loading, so it waits until the shell is up. It is ready long
    // before anyone can press a key, and an early press builds it at once.
    readonly property int warmUpAfter: 1500
    property bool warm: false
    Timer {
        running: true
        interval: root.warmUpAfter
        onTriggered: root.warm = true
    }
    onShownChanged: if (shown)
        warm = true
    // Built when the installed apps change, not on every key.
    readonly property var apps: !warm ? [] : DesktopEntries.applications.values.filter(app => !app.noDisplay).map(app => ({
        name: app.name, hint: app.genericName, words: app.keywords.join(" "), icon: app.icon,
        run: ["spawn"].concat(app.runInTerminal ? ["kitty"] : [], Array.from(app.command))
    })).sort((a, b) => a.name.localeCompare(b.name))
    // What is open here comes first, then what is open elsewhere, then actions, then apps.
    // A name that starts with what was typed wins.
    readonly property var results: {
        const wanted = root.query.toLowerCase();
        const open = root.windows.map(w => ({
            name: w.title || w.app, symbol: "app-window", words: w.app,
            hint: w.workspace === root.workspace ? "This workspace" : "Workspace " + w.workspace,
            here: w.workspace === root.workspace,
            run: ["focus", String(w.id)]
        }));
        const all = open.filter(e => e.here).concat(open.filter(e => !e.here), root.actions, root.apps);
        if (wanted === "")
            return all;
        const starts = all.filter(e => e.name.toLowerCase().startsWith(wanted));
        const holds = all.filter(e => !starts.includes(e)
            && (e.name + " " + e.hint + " " + e.words).toLowerCase().includes(wanted));
        return starts.concat(holds);
    }

    // Closes through the compositor, which keeps the state the overview follows too.
    function close() {
        root.shown = false;
        Quickshell.execDetached([root.kit, "menu", "--close"]);
    }

    function run(entry) {
        if (!entry)
            return;
        root.close();
        // The compositor starts it, so apps do not inherit the shell's environment.
        Quickshell.execDetached(entry.shell ?? [root.kit].concat(entry.run));
    }

    // Made once at start and only shown or hidden after, so opening never waits for it to load.
    Variants {
        model: [Quickshell.screens.find(s => s.name === root.mainName) ?? Quickshell.screens[0]]
        PanelWindow {
            id: panel
            required property var modelData
            screen: modelData
            visible: root.shown
            onVisibleChanged: if (visible) {
                entry.text = "";
                entry.forceActiveFocus();
            }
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
                onClicked: root.close()
            }

            Appear {
                // Shown with the window, so it fades in each time, not once at start.
                shown: root.shown
                anchors.horizontalCenter: parent.horizontalCenter
                y: parent.height * 0.18
                width: root.cardWidth
                height: card.height
                fromY: -12

                Rectangle {
                    id: card
                    width: parent.width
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
                            height: root.rowHeight

                            TextInput {
                                id: entry
                                anchors.fill: parent
                                anchors.leftMargin: Theme.space * 1.5
                                verticalAlignment: TextInput.AlignVCenter
                                color: Theme.text
                                font.family: Theme.font
                                font.pixelSize: Theme.fontSize * 1.3
                                focus: true
                                Component.onCompleted: forceActiveFocus()
                                onTextChanged: {
                                    root.query = text;
                                    root.chosen = 0;
                                }
                                Keys.onEscapePressed: root.close()
                                Keys.onUpPressed: root.chosen = Math.max(0, root.chosen - 1)
                                Keys.onDownPressed: root.chosen = Math.min(root.results.length - 1, root.chosen + 1)
                                Keys.onReturnPressed: root.run(root.results[root.chosen])
                            }
                            Text {
                                anchors.fill: entry
                                verticalAlignment: Text.AlignVCenter
                                visible: entry.text === ""
                                text: "Search apps, windows and actions"
                                color: Theme.muted
                                font.family: Theme.font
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
                            height: Math.min(contentHeight, root.visibleRows * root.rowHeight)
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            model: root.results
                            currentIndex: root.chosen
                            delegate: Rectangle {
                                id: row
                                required property var modelData
                                required property int index
                                width: list.width
                                height: root.rowHeight
                                radius: Theme.radius
                                color: index === root.chosen ? Theme.surface : "transparent"

                                IconImage {
                                    id: icon
                                    x: Theme.space
                                    anchors.verticalCenter: parent.verticalCenter
                                    implicitSize: 24
                                    // Kit's actions use its own icons, as does any app without one.
                                    readonly property string own: row.modelData.icon ? Quickshell.iconPath(row.modelData.icon, true) : ""
                                    source: own !== "" ? own : Icons.url(row.modelData.symbol ?? "app-window", Theme.text)
                                }
                                Text {
                                    anchors.left: icon.right
                                    anchors.leftMargin: Theme.space * 1.5
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: row.modelData.name
                                    color: Theme.text
                                    font.family: Theme.font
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
                                    font.family: Theme.font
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
                            height: root.rowHeight
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            text: "Nothing matches. Try fewer letters."
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }
                    }
                }
            }
        }
    }
}
