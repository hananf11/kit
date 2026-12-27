import Quickshell
import Quickshell.Io
import QtQuick
import "../theme/theme.js" as Theme
import "../icons/icons.js" as Icons

// Volume and outputs, through pactl (PulseAudio or PipeWire). Hidden where there is no sound.
Column {
    id: root
    // Lists the outputs under the slider.
    property bool outputs: false
    property bool available: false
    property bool muted: false
    property real volume: 0
    property var sinks: []
    property string current: ""
    readonly property string icon: muted || volume === 0 ? "speaker-x" : volume < 0.5 ? "speaker-low" : "speaker-high"
    visible: available

    function pactl(args) {
        Quickshell.execDetached(["pactl"].concat(args));
        read.restart();
    }

    Process {
        id: levels
        command: ["sh", "-c", "pactl get-default-sink && pactl get-sink-volume @DEFAULT_SINK@ && pactl get-sink-mute @DEFAULT_SINK@"]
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
        command: ["pactl", "-f", "json", "list", "sinks"]
        stdout: StdioCollector {
            onStreamFinished: if (text.length > 0)
                root.sinks = JSON.parse(text)
        }
    }
    function refresh() {
        levels.running = true;
        if (root.outputs)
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
        value: root.volume
        onMoved: v => {
            root.volume = v;
            root.pactl(["set-sink-volume", "@DEFAULT_SINK@", Math.round(v * 100) + "%"]);
        }
        onIconClicked: {
            root.muted = !root.muted;
            root.pactl(["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
        }
    }
    Repeater {
        model: root.outputs ? root.sinks : []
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
                font.pixelSize: Theme.fontSize
            }
            MouseArea {
                id: hover
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.pactl(["set-default-sink", row.modelData.name])
            }
        }
    }
}
