import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons

// The volume keys: change the level, then show it for a moment.
Scope {
    id: root
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"
    property bool shown: false
    property bool input: false
    property bool muted: false
    property real level: 0
    // Presses that arrive while pactl is still working.
    property var waiting: []

    function next() {
        if (apply.running || root.waiting.length === 0)
            return;
        const change = root.waiting[0];
        root.waiting = root.waiting.slice(1);
        root.input = change === "mic-mute";
        const kind = root.input ? "source" : "sink";
        const device = root.input ? "@DEFAULT_SOURCE@" : "@DEFAULT_SINK@";
        apply.command = ["sh", "-c", `
            case $0 in
                up) pactl set-sink-mute $2 0
                    pactl get-sink-volume $2 | grep -Eq '(100|1[0-9][0-9])%' || pactl set-sink-volume $2 +5% ;;
                down) pactl get-sink-mute $2 | grep -q yes || pactl set-sink-volume $2 -5% ;;
                *) pactl set-$1-mute $2 toggle ;;
            esac
            pactl get-$1-volume $2 && pactl get-$1-mute $2`, change, kind, device];
        apply.running = true;
    }

    Process {
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.event === "volume") {
                    root.waiting = root.waiting.concat([message.change]);
                    root.next();
                }
            }
        }
    }
    Process {
        id: apply
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: {
                const percent = text.match(/(\d+)%/);
                if (percent === null)
                    return;
                root.level = parseInt(percent[1]) / 100;
                root.muted = text.indexOf("Mute: yes") >= 0;
                root.shown = true;
                hide.restart();
            }
        }
        onExited: root.next()
    }
    Timer {
        id: hide
        interval: 1500
        onTriggered: root.shown = false
    }

    PanelWindow {
        visible: root.shown
        anchors.bottom: true
        margins.bottom: 96
        implicitWidth: 260
        implicitHeight: 48
        exclusiveZone: 0
        color: "transparent"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kit-osd"
        // Clicks go to whatever is underneath.
        mask: Region {}

        Appear {
            shown: root.shown
            anchors.fill: parent
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: Theme.background
                border.width: 1
                border.color: Theme.surface
                Image {
                    id: mark
                    x: Theme.space * 2
                    anchors.verticalCenter: parent.verticalCenter
                    sourceSize: Qt.size(20, 20)
                    source: Icons.url(root.input ? (root.muted ? "microphone-slash" : "microphone")
                        : root.muted || root.level === 0 ? "speaker-x" : root.level < 0.5 ? "speaker-low" : "speaker-high", Theme.text)
                }
                Rectangle {
                    anchors.left: mark.right
                    anchors.leftMargin: Theme.space * 1.5
                    anchors.right: amount.left
                    anchors.rightMargin: Theme.space * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    height: 6
                    radius: 3
                    color: Theme.surface
                    Rectangle {
                        width: parent.width * Math.min(root.muted ? 0 : root.level, 1)
                        height: parent.height
                        radius: 3
                        color: Theme.accent
                        Behavior on width {
                            Glide {}
                        }
                    }
                }
                Text {
                    id: amount
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.space * 2
                    anchors.verticalCenter: parent.verticalCenter
                    // Fixed, so the bar does not move as the number changes.
                    width: 44
                    horizontalAlignment: Text.AlignRight
                    text: root.muted ? (root.input ? "Off" : "0%") : Math.round(root.level * 100) + "%"
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
            }
        }
    }
}
