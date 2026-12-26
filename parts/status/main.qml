import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import Quickshell.Widgets
import QtQuick
import "../theme/theme.js" as Theme

Row {
    id: root
    spacing: Theme.space
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"

    // Each reading is left out when the machine has nothing to report.
    readonly property var sink: Pipewire.defaultAudioSink
    readonly property bool hasSound: sink !== null && sink.audio !== null
    readonly property var battery: UPower.displayDevice
    readonly property bool hasBattery: battery !== null && battery.isLaptopBattery
    property string network: ""

    PwObjectTracker {
        objects: root.sink ? [root.sink] : []
    }
    Process {
        id: networks
        command: ["nmcli", "-t", "-f", "TYPE,STATE,CONNECTION", "device"]
        stdout: StdioCollector {
            onStreamFinished: {
                const up = text.split("\n").map(line => line.split(":"))
                    .find(f => (f[0] === "wifi" || f[0] === "ethernet") && f[1] === "connected");
                root.network = up ? (up[0] === "wifi" ? up.slice(2).join(":") : "Wired") : "";
            }
        }
    }
    Timer {
        interval: 10000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: networks.running = true
    }

    function volume(step) {
        if (root.hasSound)
            root.sink.audio.volume = Math.max(0, Math.min(1, root.sink.audio.volume + step));
    }
    readonly property string volumeText: !hasSound ? "" : sink.audio.muted ? "Muted"
        : Math.round(sink.audio.volume * 100) + "%"
    readonly property string batteryText: !hasBattery ? ""
        : Math.round(battery.percentage * 100) + "%" + (battery.state === UPowerDeviceState.Charging ? " charging" : "")

    // Icons that running apps put in the tray.
    Repeater {
        model: SystemTray.items
        Item {
            id: trayItem
            required property var modelData
            width: 20
            height: 24
            IconImage {
                anchors.centerIn: parent
                implicitSize: 18
                source: trayItem.modelData.icon
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onClicked: mouse => {
                    const item = trayItem.modelData;
                    if (item.hasMenu && (item.onlyMenu || mouse.button === Qt.RightButton)) {
                        const at = trayItem.mapToItem(null, 0, trayItem.height);
                        item.display(trayItem.QsWindow.window, at.x, at.y);
                    } else {
                        item.activate();
                    }
                }
            }
        }
    }

    Rectangle {
        id: button
        width: readings.width + 3 * Theme.space
        height: 24
        radius: height / 2
        color: pointer.containsMouse || popup.visible ? Theme.surface : "transparent"

        Row {
            id: readings
            anchors.centerIn: parent
            spacing: Theme.space * 1.5
            Repeater {
                model: [root.network, root.volumeText === "" ? "" : "Vol " + root.volumeText,
                    root.batteryText === "" ? "" : "Bat " + root.batteryText].filter(t => t !== "")
                Text {
                    required property string modelData
                    text: modelData
                    color: Theme.text
                    font.pixelSize: Theme.smallFontSize
                }
            }
            Text {
                text: "\u23fb"
                color: Theme.text
                font.pixelSize: Theme.fontSize
            }
        }
        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: popup.visible = !popup.visible
        }
        WheelHandler {
            onWheel: event => root.volume(event.angleDelta.y > 0 ? 0.05 : -0.05)
        }
    }

    component Entry: Rectangle {
        id: entry
        property alias label: name.text
        property string value: ""
        signal picked
        width: parent.width
        height: 36
        radius: Theme.radius
        color: hover.containsMouse ? Theme.surface : "transparent"
        Text {
            id: name
            x: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.text
            font.pixelSize: Theme.fontSize
        }
        Text {
            anchors.right: parent.right
            anchors.rightMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width * 0.55)
            elide: Text.ElideRight
            text: entry.value
            color: Theme.muted
            font.pixelSize: Theme.smallFontSize
        }
        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: entry.picked()
        }
    }

    PopupWindow {
        id: popup
        anchor.item: button
        anchor.rect.x: button.width - width
        anchor.rect.y: button.height + Theme.space
        implicitWidth: 280
        implicitHeight: list.height + 2 * Theme.space
        color: "transparent"

        Rectangle {
            anchors.fill: parent
            radius: Theme.radius
            color: Theme.background
            border.width: 1
            border.color: Theme.surface

            Column {
                id: list
                x: Theme.space
                y: Theme.space
                width: parent.width - 2 * Theme.space

                Entry {
                    visible: root.hasSound
                    label: "Sound"
                    value: root.volumeText + " \u00b7 click to " + (root.hasSound && root.sink.audio.muted ? "unmute" : "mute")
                    onPicked: root.sink.audio.muted = !root.sink.audio.muted
                }
                // Drag or click along the bar to set the volume.
                Item {
                    visible: root.hasSound
                    width: parent.width
                    height: 24
                    Rectangle {
                        id: track
                        x: Theme.space * 1.5
                        width: parent.width - 3 * Theme.space
                        height: 6
                        radius: 3
                        anchors.verticalCenter: parent.verticalCenter
                        color: Theme.surface
                        Rectangle {
                            width: root.hasSound ? parent.width * Math.min(root.sink.audio.volume, 1) : 0
                            height: parent.height
                            radius: parent.radius
                            color: Theme.accent
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        function set(x) {
                            root.sink.audio.volume = Math.max(0, Math.min(1, (x - track.x) / track.width));
                        }
                        onPressed: mouse => set(mouse.x)
                        onPositionChanged: mouse => set(mouse.x)
                    }
                }
                Entry {
                    visible: root.network !== ""
                    label: "Network"
                    value: root.network
                }
                Entry {
                    visible: root.hasBattery
                    label: "Battery"
                    value: root.batteryText
                }
                Entry {
                    label: "Settings"
                    onPicked: {
                        popup.visible = false;
                        Quickshell.execDetached([root.kit, "spawn", root.kit, "open", "settings"]);
                    }
                }
                Entry {
                    label: "Lock screen"
                    onPicked: {
                        popup.visible = false;
                        Quickshell.execDetached([root.kit, "lock"]);
                    }
                }
            }
        }
    }
}
