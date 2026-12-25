import Quickshell
import Quickshell.Io
import QtQuick
import "../theme/theme.js" as Theme

// Kit's settings window. It knows nothing about particular parts: it draws whatever
// `kit settings --json` describes, and changes it through the same commands you can type, so every
// change is tested in a hidden shell before it applies.
FloatingWindow {
    id: root
    title: "Kit Settings"
    implicitWidth: 680
    implicitHeight: 620
    color: Theme.background
    onVisibleChanged: if (!visible)
        Qt.quit()

    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"
    property var settings: []
    property var themes: []
    property var options: ({})
    property string status: ""
    property bool failed: false
    readonly property bool busy: change.running

    function refresh() {
        readSettings.running = true;
        readThemes.running = true;
    }
    function run(args, what) {
        if (busy)
            return;
        failed = false;
        status = "Checking " + what + "\u2026";
        change.what = what;
        change.restart = args[0] === "theme";
        change.command = [kit].concat(args);
        change.running = true;
    }
    Component.onCompleted: refresh()

    Process {
        id: readSettings
        command: [root.kit, "settings", "--json"]
        stdout: StdioCollector {
            onStreamFinished: if (text.length > 0)
                root.settings = JSON.parse(text)
        }
    }
    Process {
        id: readThemes
        command: [root.kit, "theme", "list", "--json"]
        stdout: StdioCollector {
            onStreamFinished: if (text.length > 0)
                root.themes = JSON.parse(text)
        }
    }
    Process {
        id: change
        property string what: ""
        property bool restart: false
        stderr: StdioCollector {
            id: errors
        }
        onExited: code => {
            root.failed = code !== 0;
            if (code !== 0) {
                root.status = errors.text.trim().split("\n")[0];
            } else if (restart) {
                // The theme is read at start-up, so open a fresh window in the new one.
                Quickshell.execDetached([root.kit, "open", "settings"]);
                Qt.quit();
            } else {
                root.status = "Saved " + what + ".";
            }
            root.refresh();
        }
    }

    component Label: Text {
        color: Theme.text
        font.family: "Cantarell"
        font.pixelSize: Theme.fontSize
    }

    component Choice: Rectangle {
        id: choice
        property alias text: caption.text
        property bool selected: false
        signal picked
        width: caption.implicitWidth + 3 * Theme.space
        height: caption.implicitHeight + 2 * Theme.space
        radius: height / 2
        color: selected ? Theme.accent : hover.containsMouse ? Qt.lighter(Theme.surface, 1.2) : Theme.surface
        opacity: root.busy ? 0.6 : 1
        Label {
            id: caption
            anchors.centerIn: parent
            color: choice.selected ? Theme.background : Theme.text
        }
        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: if (!root.busy && !choice.selected)
                choice.picked()
        }
    }

    Flickable {
        anchors.fill: parent
        anchors.margins: 3 * Theme.space
        anchors.bottomMargin: footer.height + 2 * Theme.space
        contentHeight: page.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: page
            width: parent.width
            spacing: 3 * Theme.space

            Column {
                width: parent.width
                spacing: Theme.space
                Label {
                    text: "Theme"
                    font.pixelSize: Theme.fontSize * 1.4
                    font.weight: Font.Bold
                }
                Flow {
                    width: parent.width
                    spacing: Theme.space
                    Repeater {
                        model: root.themes
                        Choice {
                            required property var modelData
                            text: modelData.name
                            selected: modelData.active
                            onPicked: root.run(["theme", "set", modelData.name], "theme " + modelData.name)
                        }
                    }
                }
            }

            Repeater {
                model: root.settings
                Column {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property string name: modelData.part + " " + modelData.key
                    function set(value) {
                        root.run(["set", modelData.part, modelData.key, String(value)], modelData.label.toLowerCase());
                    }
                    width: page.width
                    spacing: Theme.space

                    Label {
                        visible: row.index === 0 || root.settings[row.index - 1].part !== row.modelData.part
                        text: row.modelData.part[0].toUpperCase() + row.modelData.part.slice(1)
                        font.pixelSize: Theme.fontSize * 1.4
                        font.weight: Font.Bold
                    }
                    Label {
                        text: row.modelData.label
                    }
                    Label {
                        width: parent.width
                        visible: text.length > 0
                        text: row.modelData.help ?? ""
                        color: Theme.muted
                        wrapMode: Text.Wrap
                    }

                    Process {
                        running: row.modelData.type === "file"
                        command: [root.kit, "options", row.modelData.part, row.modelData.key]
                        stdout: StdioCollector {
                            onStreamFinished: {
                                const all = Object.assign({}, root.options);
                                all[row.name] = text.split("\n").filter(line => line.length > 0);
                                root.options = all;
                            }
                        }
                    }

                    Flow {
                        width: parent.width
                        spacing: Theme.space

                        Repeater {
                            model: row.modelData.type === "bool" ? [true, false]
                                : row.modelData.type === "choice" ? row.modelData.options : []
                            Choice {
                                required property var modelData
                                text: modelData === true ? "On" : modelData === false ? "Off" : modelData
                                selected: row.modelData.value === modelData
                                onPicked: row.set(modelData)
                            }
                        }

                        Choice {
                            visible: row.modelData.type === "int"
                            text: "\u2212"
                            onPicked: if (row.modelData.value > row.modelData.min)
                                row.set(Math.max(row.modelData.min, row.modelData.value - 5))
                        }
                        Label {
                            visible: row.modelData.type === "int"
                            height: 2 * Theme.space + implicitHeight
                            verticalAlignment: Text.AlignVCenter
                            text: row.modelData.value
                        }
                        Choice {
                            visible: row.modelData.type === "int"
                            text: "+"
                            onPicked: if (row.modelData.value < row.modelData.max)
                                row.set(Math.min(row.modelData.max, row.modelData.value + 5))
                        }

                        Repeater {
                            model: row.modelData.type === "file" ? (root.options[row.name] ?? []) : []
                            Choice {
                                required property string modelData
                                text: modelData
                                selected: row.modelData.value.indexOf("/" + modelData + ".") >= 0
                                onPicked: row.set(modelData)
                            }
                        }

                        Rectangle {
                            visible: row.modelData.type === "text"
                            width: page.width
                            height: entry.implicitHeight + 2 * Theme.space
                            radius: Theme.radius
                            color: Theme.surface
                            TextInput {
                                id: entry
                                anchors.fill: parent
                                anchors.margins: Theme.space
                                color: Theme.text
                                font.pixelSize: Theme.fontSize
                                text: row.modelData.type === "text" ? row.modelData.value : ""
                                onAccepted: row.set(text)
                            }
                        }

                        Choice {
                            text: "Default"
                            onPicked: root.run(["reset", row.modelData.part, row.modelData.key], row.modelData.label.toLowerCase())
                        }
                    }
                }
            }
        }
    }

    Label {
        id: footer
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 2 * Theme.space
        height: Math.max(implicitHeight, Theme.fontSize * 2)
        wrapMode: Text.Wrap
        color: root.failed ? Theme.danger : Theme.muted
        text: root.status
    }
}
