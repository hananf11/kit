import Quickshell
import Quickshell.Io
import QtQuick
import "../theme/theme.js" as Theme
import "../controls"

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
    property string page: Quickshell.env("KIT_PAGE") || "Appearance"
    // A part's settings are on its own page, except the two that are about looks.
    function pageOf(part) {
        return part === "wallpaper" || part === "bar" ? "Appearance" : part[0].toUpperCase() + part.slice(1);
    }
    readonly property var pages: Array.from(new Set(["Appearance", "Display", "Sound", "Network"]
        .concat(root.settings.map(s => root.pageOf(s.part)))))
    // The file setting whose pictures are being chosen, if any.
    property var picking: null
    property bool failed: false
    readonly property bool busy: change.running

    // A file setting's value is a full path once chosen, and the part's own file name before.
    function current(setting) {
        return setting.value.startsWith("/") ? setting.value : setting["default-path"];
    }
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

    Column {
        id: sidebar
        x: Theme.space
        y: 3 * Theme.space
        width: 140
        spacing: 2
        Repeater {
            model: root.pages
            Rectangle {
                id: tab
                required property string modelData
                width: sidebar.width
                height: 36
                radius: Theme.radius
                color: root.page === modelData || over.containsMouse ? Theme.surface : "transparent"
                Label {
                    x: Theme.space * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    text: tab.modelData
                    font.weight: root.page === tab.modelData ? Font.Bold : Font.Normal
                }
                MouseArea {
                    id: over
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.page = tab.modelData;
                        root.picking = null;
                        flick.contentY = 0;
                    }
                }
            }
        }
    }

    Flickable {
        id: flick
        visible: !root.picking
        anchors.fill: parent
        anchors.margins: 3 * Theme.space
        anchors.leftMargin: sidebar.width + 4 * Theme.space
        anchors.bottomMargin: footer.height + 2 * Theme.space
        contentHeight: page.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: page
            width: parent.width
            spacing: 3 * Theme.space

            Label {
                text: root.page
                font.pixelSize: Theme.fontSize * 1.6
                font.weight: Font.Bold
            }

            Loader {
                width: parent.width
                active: root.page === "Display"
                visible: active
                sourceComponent: Column {
                    spacing: Theme.space
                    Brightness {
                        id: brightness
                        width: parent.width
                    }
                    Label {
                        visible: !brightness.available
                        text: "This screen\u2019s brightness cannot be changed from here."
                        color: Theme.muted
                    }
                }
            }
            Loader {
                width: parent.width
                active: root.page === "Sound"
                visible: active
                sourceComponent: Column {
                    Sound {
                        id: speakers
                        width: parent.width
                        outputs: true
                    }
                    Label {
                        visible: !speakers.available
                        text: "No sound system is answering."
                        color: Theme.muted
                    }
                }
            }
            Loader {
                width: parent.width
                active: root.page === "Network"
                visible: active
                sourceComponent: Column {
                    spacing: Theme.space
                    Choice {
                        visible: wifi.available
                        text: wifi.enabled_ ? "Turn Wi-Fi off" : "Turn Wi-Fi on"
                        onPicked: wifi.power(!wifi.enabled_)
                    }
                    Network {
                        id: wifi
                        width: parent.width
                        list: true
                    }
                }
            }

            Column {
                visible: root.page === "Appearance"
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
                    visible: root.pageOf(modelData.part) === root.page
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
                        command: [root.kit, "options", row.modelData.part, row.modelData.key, "--json"]
                        stdout: StdioCollector {
                            onStreamFinished: {
                                const all = Object.assign({}, root.options);
                                all[row.name] = text.length > 0 ? JSON.parse(text) : [];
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

                        Column {
                            visible: row.modelData.type === "file"
                            spacing: Theme.space
                            Thumbnail {
                                width: 240
                                height: 150
                                path: row.modelData.type === "file" ? root.current(row.modelData) : ""
                                onPicked: root.picking = row.modelData
                            }
                            Choice {
                                text: "Choose picture\u2026"
                                onPicked: root.picking = row.modelData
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
                            visible: row.modelData.type !== "file"
                            text: "Default"
                            onPicked: root.run(["reset", row.modelData.part, row.modelData.key], row.modelData.label.toLowerCase())
                        }
                    }
                }
            }
        }
    }

    Item {
        visible: root.picking !== null
        anchors.fill: parent
        anchors.margins: 3 * Theme.space
        anchors.leftMargin: sidebar.width + 4 * Theme.space
        anchors.bottomMargin: footer.height + 2 * Theme.space
        focus: visible
        Keys.onEscapePressed: root.picking = null

        Row {
            id: heading
            spacing: 2 * Theme.space
            Choice {
                text: "\u2190 Back"
                onPicked: root.picking = null
            }
            Label {
                height: 2 * Theme.space + implicitHeight
                verticalAlignment: Text.AlignVCenter
                text: root.picking ? root.picking.label : ""
                font.pixelSize: Theme.fontSize * 1.4
                font.weight: Font.Bold
            }
        }

        Label {
            anchors.right: parent.right
            anchors.verticalCenter: heading.verticalCenter
            visible: root.picking !== null && root.options[root.picking.part + " " + root.picking.key] === undefined
            text: "Preparing pictures\u2026 this is only slow the first time."
            color: Theme.muted
        }

        // A grid view only loads the pictures on screen.
        GridView {
            id: grid
            anchors.top: heading.bottom
            anchors.topMargin: 2 * Theme.space
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            readonly property int columns: Math.max(1, Math.floor(width / 190))
            cellWidth: width / columns
            cellHeight: cellWidth * 0.62 + Theme.fontSize * 2.2
            model: {
                const setting = root.picking;
                if (!setting)
                    return [];
                const own = {
                    name: "Default",
                    path: setting["default-path"]
                };
                return [own].concat(root.options[setting.part + " " + setting.key] ?? []);
            }
            delegate: Item {
                id: cell
                required property var modelData
                required property int index
                width: grid.cellWidth
                height: grid.cellHeight
                Thumbnail {
                    id: picture
                    width: parent.width - Theme.space
                    height: grid.cellWidth * 0.62
                    path: cell.modelData.thumbnail ?? cell.modelData.path
                    selected: root.picking !== null && root.current(root.picking) === cell.modelData.path
                    onPicked: {
                        const setting = root.picking;
                        const what = setting.label.toLowerCase();
                        root.run(cell.index === 0 ? ["reset", setting.part, setting.key] : ["set", setting.part, setting.key, cell.modelData.path], what);
                        root.picking = null;
                    }
                }
                Label {
                    anchors.top: picture.bottom
                    anchors.topMargin: 2
                    width: picture.width
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    color: Theme.muted
                    // The file name without its folder, as words.
                    text: cell.modelData.name.split("/").pop().replace(/[_-]+/g, " ")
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
