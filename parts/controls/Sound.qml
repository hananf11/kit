import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// Volume or microphone level and the devices, through pactl (PulseAudio or PipeWire). Hidden
// where there is no such device.
Column {
    id: root
    // The microphone rather than the speakers.
    property bool input: false
    // Lists the devices under the slider.
    property bool devices: false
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
        if (root.devices)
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

    Slider {
        width: parent.width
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
    Repeater {
        model: root.devices ? root.sinks : []
        Rectangle {
            id: row
            required property var modelData
            readonly property bool chosen: modelData.name === root.current
            width: root.width
            height: 36
            radius: Theme.radius
            color: chosen || hover.containsMouse ? Theme.surface : "transparent"
            Text {
                x: Theme.space * 1.5
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 2 * x
                elide: Text.ElideRight
                text: row.modelData.description + (row.chosen ? "  (in use)" : "")
                color: Theme.text
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
            MouseArea {
                id: hover
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.pactl(["set-default-" + root.kind, row.modelData.name])
            }
        }
    }
}
