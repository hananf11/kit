import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../motion"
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
    // The display's scale, as the compositor reports it.
    property real scale: 1
    Process {
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.scale)
                    root.scale = message.scale;
            }
        }
    }
    property var options: ({})
    property string status: ""
    property string page: Quickshell.env("KIT_PAGE") || "Appearance"
    // Opening Settings again while it is open turns to the page asked for.
    FileView {
        path: Quickshell.env("KIT_REQUEST") || ""
        watchChanges: true
        onFileChanged: reload()
        onLoaded: if (text() !== "")
            root.page = text()
    }
    // A part's settings are on its own page, except the two that are about looks.
    function pageOf(part) {
        return part === "wallpaper" || part === "bar" || part === "motion" ? "Appearance" : part[0].toUpperCase() + part.slice(1);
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
        status = "Saving " + what + "\u2026";
        change.what = what;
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
        stderr: StdioCollector {
            id: errors
        }
        onExited: code => {
            root.failed = code !== 0;
            if (code !== 0) {
                root.status = errors.text.trim().split("\n")[0];
            } else {
                root.status = "Saved " + what + ".";
            }
            root.refresh();
        }
    }

    component Label: Text {
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }

    component Pick: Choice {
        busy: root.busy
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
                border.width: activeFocus ? 2 : 0
                border.color: Theme.accent
                activeFocusOnTab: true
                function show() {
                    root.page = tab.modelData;
                    root.picking = null;
                    flick.contentY = 0;
                }
                Keys.onReturnPressed: show()
                Keys.onSpacePressed: show()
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
                    onClicked: tab.show()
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

            NumberAnimation {
                id: arrive
                target: page
                property: "opacity"
                from: 0
                to: 1
                duration: Motion.normal
            }
            Connections {
                target: root
                function onPageChanged() {
                    arrive.restart();
                }
            }

            Label {
                text: root.page
                font.family: Theme.font
                font.pixelSize: Theme.fontSize * 1.6
                font.weight: Font.Bold
            }

            Loader {
                width: parent.width
                active: root.page === "Display"
                visible: active
                sourceComponent: Column {
                    spacing: Theme.space
                    Label {
                        text: "Scale"
                    }
                    Flow {
                        width: parent.width
                        spacing: Theme.space
                        Repeater {
                            model: [1, 1.25, 1.5, 1.67, 1.75, 2, 2.5, 3]
                            Pick {
                                required property real modelData
                                text: Math.round(modelData * 100) + "%"
                                selected: Math.abs(root.scale - modelData) < 0.01
                                onPicked: root.run(["scale", String(modelData)], "scale")
                            }
                        }
                    }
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
                    spacing: Theme.space
                    Label {
                        visible: speakers.available
                        text: "Output"
                        font.weight: Font.Bold
                    }
                    Sound {
                        id: speakers
                        width: parent.width
                        devices: true
                    }
                    Label {
                        visible: microphone.available
                        topPadding: 2 * Theme.space
                        text: "Microphone"
                        font.weight: Font.Bold
                    }
                    Sound {
                        id: microphone
                        width: parent.width
                        input: true
                        devices: true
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
                    Pick {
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
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize * 1.4
                    font.weight: Font.Bold
                }
                Flow {
                    width: parent.width
                    spacing: Theme.space
                    Repeater {
                        model: root.themes.filter(t => t.name !== "wallpaper")
                        Pick {
                            required property var modelData
                            text: modelData.name
                            selected: modelData.active
                            onPicked: root.run(["theme", "set", modelData.name], "theme " + modelData.name)
                        }
                    }
                }
                Row {
                    id: fromWallpaper
                    readonly property bool on: root.themes.some(t => t.name === "wallpaper" && t.active)
                    spacing: Theme.space * 1.5
                    Toggle {
                        checked: fromWallpaper.on
                        onToggled: root.run(["theme", "set", fromWallpaper.on ? "dusk" : "wallpaper"], "colours")
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Take colours from the wallpaper"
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
                        font.family: Theme.font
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

                        Toggle {
                            visible: row.modelData.type === "bool"
                            checked: row.modelData.value === true
                            onToggled: row.set(!checked)
                        }

                        Repeater {
                            model: row.modelData.type === "choice" ? row.modelData.options : []
                            Pick {
                                required property var modelData
                                text: modelData
                                selected: row.modelData.value === modelData
                                onPicked: row.set(modelData)
                            }
                        }

                        Pick {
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
                        Pick {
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
                            Pick {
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
                                font.family: Theme.font
                                font.pixelSize: Theme.fontSize
                                text: row.modelData.type === "text" ? row.modelData.value : ""
                                onAccepted: row.set(text)
                            }
                        }

                        Pick {
                            visible: row.modelData.type !== "file" && row.modelData.value !== row.modelData.default
                            text: "Reset"
                            onPicked: root.run(["reset", row.modelData.part, row.modelData.key], row.modelData.label.toLowerCase())
                        }
                    }
                }
            }
        }
    }

    Pictures {
        app: root
        visible: root.picking !== null
        anchors.fill: parent
        anchors.margins: 3 * Theme.space
        anchors.leftMargin: sidebar.width + 4 * Theme.space
        anchors.bottomMargin: footer.height + 2 * Theme.space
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
