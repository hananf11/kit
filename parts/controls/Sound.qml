import Quickshell
import Quickshell.Io
import QtQuick
import QtQuick.Templates as T
import "../theme"
import "../icons/icons.js" as Icons

// Volume or microphone level and the devices, through pactl (PulseAudio or PipeWire). Hidden
// where there is no such device.
Column {
    id: root
    // The microphone rather than the speakers.
    property bool input: false
    // Offers a choice of device under the slider.
    property bool devices: false
    // In the quick menu: a caret beside the slider opens the devices below it.
    property bool menu: false
    property bool open: false
    signal toggled
    readonly property var chosen: sinks.find(d => d.name === current) ?? null
    readonly property string kind: input ? "source" : "sink"
    readonly property string standard: input ? "@DEFAULT_SOURCE@" : "@DEFAULT_SINK@"
    property bool available: false
    property bool muted: false
    property real volume: 0
    property var sinks: []
    property string current: ""
    readonly property string icon: input ? (muted || volume === 0 ? "microphone-slash" : "microphone")
        : muted || volume === 0 ? "speaker-x" : volume < 0.5 ? "speaker-low" : "speaker-high"
    // Muted is silent, so it shows as nothing; the level comes back on unmuting.
    readonly property real shown: muted ? 0 : volume
    visible: available

    function unmute() {
        if (root.muted) {
            root.muted = false;
            root.pactl(["set-" + root.kind + "-mute", root.standard, "0"]);
        }
    }
    function step(up) {
        // Turning down something already silent must not make it loud.
        if (root.muted && !up)
            return;
        root.unmute();
        root.pactl(["set-" + root.kind + "-volume", root.standard, up ? "+5%" : "-5%"]);
    }

    function pactl(args) {
        Quickshell.execDetached(["pactl"].concat(args));
        read.restart();
    }

    Process {
        id: levels
        command: ["sh", "-c", "pactl get-default-$0 && pactl get-$0-volume $1 && pactl get-$0-mute $1", root.kind, root.standard]
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: {
                const percent = text.match(/(\d+)%/);
                root.available = percent !== null;
                if (percent === null)
                    return;
                root.current = text.split("\n")[0];
                root.volume = parseInt(percent[1]) / 100;
                root.muted = text.indexOf("Mute: yes") >= 0;
            }
        }
    }
    Process {
        id: list
        command: ["pactl", "-f", "json", "list", root.kind + "s"]
        stdout: StdioCollector {
            onStreamFinished: if (text.length > 0)
                // Every output also has a "monitor" input, which is not a microphone.
                root.sinks = JSON.parse(text).filter(d => !d.name.endsWith(".monitor"))
        }
    }
    function refresh() {
        levels.running = true;
        if (root.devices || root.menu)
            list.running = true;
    }
    Timer {
        id: read
        interval: 400
        onTriggered: root.refresh()
    }
    Timer {
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: root.refresh()
    }

    Item {
        width: parent.width
        height: slider.height
        // Nothing to choose with a single device.
        readonly property bool choice: root.menu && root.sinks.length > 1
        Rectangle {
            visible: parent.choice
            anchors.right: parent.right
            width: 32
            height: parent.height
            radius: Theme.radius
            color: over.containsMouse ? Theme.surface : "transparent"
            Image {
                anchors.centerIn: parent
                sourceSize: Qt.size(14, 14)
                source: Icons.url(root.open ? "caret-up" : "caret-down", Theme.muted)
            }
            MouseArea {
                id: over
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.toggled()
            }
        }
    Slider {
        id: slider
        width: parent.width - (parent.choice ? 32 : 0)
        icon: root.icon
        value: root.shown
        onMoved: v => {
            root.unmute();
            root.volume = v;
            root.pactl(["set-" + root.kind + "-volume", root.standard, Math.round(v * 100) + "%"]);
        }
        onIconClicked: {
            root.muted = !root.muted;
            root.pactl(["set-" + root.kind + "-mute", root.standard, "toggle"]);
        }
    }
    }
    // Every device, the one in use ticked.
    component Choices: Column {
        id: options
        signal chosen
        Repeater {
            model: root.sinks
            Device {
                required property var modelData
                width: options.width
                label: modelData.description
                arrow: modelData.name === root.current ? Icons.url("check", Theme.accent) : ""
                onPicked: {
                    root.current = modelData.name;
                    root.pactl(["set-default-" + root.kind, modelData.name]);
                    // Last: closing may destroy the row running this.
                    options.chosen();
                }
            }
        }
    }
    Flickable {
        visible: root.menu && root.open
        width: root.width
        height: visible ? Math.min(contentHeight, 216) : 0
        contentHeight: below.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        Choices {
            id: below
            width: parent.width
            onChosen: root.toggled()
        }
    }
    // A dropdown: the device in use, with the choices floating under it once clicked.
    component Device: Rectangle {
        property alias label: name.text
        property alias arrow: caret.source
        signal picked
        width: root.width
        height: 36
        radius: Theme.radius
        color: hover.containsMouse ? Theme.surface : "transparent"
        Text {
            id: name
            x: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 2 * x - 24
            elide: Text.ElideRight
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Image {
            id: caret
            anchors.right: parent.right
            anchors.rightMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            width: 14
            height: 14
            sourceSize: Qt.size(14, 14)
        }
        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: parent.picked()
        }
    }
    Device {
        id: picker
        visible: root.devices && root.chosen !== null
        border.width: 1
        border.color: Theme.surface
        label: root.chosen?.description ?? ""
        arrow: Icons.url(choices.visible ? "caret-up" : "caret-down", Theme.muted)
        onPicked: choices.visible ? choices.close() : choices.open()

        T.Popup {
            id: choices
            y: picker.height + 4
            width: picker.width
            implicitHeight: Math.min(options.height + 2 * padding, 216)
            padding: 4
            // A click elsewhere closes it; one on the dropdown itself is left to the dropdown.
            closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent
            background: Rectangle {
                radius: Theme.radius
                color: Theme.background
                border.width: 1
                border.color: Theme.muted
            }
            contentItem: Flickable {
                contentHeight: options.height
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Choices {
                    id: options
                    width: parent.width
                    onChosen: choices.close()
                }
            }
        }
    }
}
