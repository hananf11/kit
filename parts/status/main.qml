import Quickshell
import Quickshell.Io
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import Quickshell.Widgets
import QtQuick
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons
import "../controls"

Row {
    id: root
    spacing: Theme.space
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"

    property bool powerOpen: false
    property string confirming: ""
    function power(action, command) {
        if ((action === "Restart" || action === "Shut down") && root.confirming !== action) {
            root.confirming = action;
            return;
        }
        popup.visible = false;
        Quickshell.execDetached(command);
    }

    // Started from here so it gets the shell's environment; the compositor's lacks Kit's folders.
    function settings_(page) {
        popup.visible = false;
        Quickshell.execDetached(["env", "KIT_PAGE=" + page, root.kit, "open", "settings"]);
    }

    // Each reading is left out when the machine has nothing to report.
    readonly property var battery: UPower.displayDevice
    readonly property bool hasBattery: battery !== null && battery.isLaptopBattery

    readonly property string batteryText: !hasBattery ? ""
        : Math.round(battery.percentage * 100) + "%" + (battery.state === UPowerDeviceState.Charging ? " charging" : "")

    readonly property string batteryIcon: !hasBattery ? "battery-full"
        : battery.state === UPowerDeviceState.Charging ? "battery-charging"
        : battery.percentage > 0.85 ? "battery-full" : battery.percentage > 0.55 ? "battery-high"
        : battery.percentage > 0.25 ? "battery-medium" : "battery-low"

    component Icon: Image {
        property string name
        property color tint: Theme.text
        property int size: 18
        width: size
        height: size
        sourceSize: Qt.size(size, size)
        source: name === "" ? "" : Icons.url(name, tint)
    }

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
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: network.connected !== ""
                name: network.icon
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                visible: sound.available
                spacing: 4
                Icon {
                    name: sound.icon
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: Math.round(sound.shown * 100) + "%"
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.hasBattery
                spacing: 4
                Icon {
                    name: root.batteryIcon
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.hasBattery ? Math.round(root.battery.percentage * 100) + "%" : ""
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
            }
            Repeater {
                model: extra.count
                Icon {
                    required property int index
                    readonly property var control: extra.itemAt(index)?.item ?? null
                    anchors.verticalCenter: parent.verticalCenter
                    name: control?.indicator ?? ""
                    visible: name !== ""
                }
            }
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "power"
            }
        }
        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                root.powerOpen = false;
                root.confirming = "";
                popup.visible = !popup.visible;
            }
        }
        WheelHandler {
            onWheel: event => sound.step(event.angleDelta.y > 0)
        }
    }

    component Entry: Rectangle {
        id: entry
        property alias label: name.text
        property string value: ""
        property alias icon: mark.name
        signal picked
        width: parent.width
        height: 36
        radius: Theme.radius
        color: hover.containsMouse ? Theme.surface : "transparent"
        Icon {
            id: mark
            x: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            id: name
            x: mark.x + mark.width + Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.text
            font.family: Theme.font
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
            font.family: Theme.font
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

        Appear {
            shown: popup.visible
            anchors.fill: parent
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

                    Brightness {
                        width: parent.width
                    }
                    Sound {
                        id: sound
                        width: parent.width
                    }
                    Sound {
                        width: parent.width
                        input: true
                    }
                    Network {
                        id: network
                        width: parent.width
                    }
                    Entry {
                        visible: network.available
                        icon: network.icon
                        label: network.connected !== "" ? network.connected : "Not connected"
                        value: "Networks"
                        onPicked: root.settings_("Network")
                    }
                    Repeater {
                        id: extra
                        model: Controls.list
                        Loader {
                            required property url modelData
                            width: list.width
                            source: modelData
                        }
                    }
                    Entry {
                        visible: root.hasBattery
                        label: "Battery"
                        icon: root.batteryIcon
                        value: root.batteryText
                    }
                    Entry {
                        label: "Settings"
                        icon: "gear"
                        onPicked: root.settings_("")
                    }
                    Entry {
                        label: "Lock screen"
                        icon: "lock"
                        onPicked: {
                            popup.visible = false;
                            Quickshell.execDetached([root.kit, "lock"]);
                        }
                    }
                    Entry {
                        icon: "power"
                        label: "Power"
                        value: root.powerOpen ? "Hide" : "Sleep, restart, shut down"
                        onPicked: {
                            root.powerOpen = !root.powerOpen;
                            root.confirming = "";
                        }
                    }
                    Repeater {
                        model: root.powerOpen ? [
                            { name: "Sleep", run: ["systemctl", "suspend"] },
                            { name: "Restart", run: ["systemctl", "reboot"] },
                            { name: "Shut down", run: ["systemctl", "poweroff"] },
                            { name: "Log out", run: [root.kit, "logout"] }
                        ] : []
                        Entry {
                            required property var modelData
                            icon: ""
                            label: root.confirming === modelData.name ? "Click again to " + modelData.name.toLowerCase() : modelData.name
                            onPicked: root.power(modelData.name, modelData.run)
                        }
                    }
                }
            }
        }
    }
}
