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
import "."

Row {
    id: root
    // The bar's icons, and the height its clickable things share.
    readonly property int iconSize: 18
    readonly property int barHeight: 24
    // As tall as the menu's other rows.
    readonly property int switchRow: 36
    spacing: Theme.space / 2
    // Filled by Kit from the settings in part.toml.
    property var settings: ({})
    // Kept as one line of text, so it can be read and edited in Settings.
    readonly property var pinned: (settings.pinned ?? "").split(",").map(name => name.trim()).filter(name => name !== "")
    // What an app is remembered by. Apps built on Chromium all share a numbered id, so those go by title.
    function key(item) {
        return (item.id.startsWith("chrome_status_icon") ? item.title || item.id : item.id).replace(/,/g, " ").trim();
    }
    readonly property int apps: SystemTray.items.values.length
    readonly property bool hasPinned: SystemTray.items.values.some(item => pinned.includes(key(item)))
    function togglePin(name) {
        const next = pinned.includes(name) ? pinned.filter(other => other !== name) : pinned.concat(name);
        Quickshell.execDetached([root.kit, "set", "status", "pinned", next.join(", ")]);
    }
    // So the group starts the same distance before its first icon with or without a tray.
    leftPadding: hasPinned ? Theme.space : 0
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"

    // The one section of the menu that is open: "power", a control's address or none.
    property string section: ""
    // A page the menu has turned to, in place of its rows: "" for the rows, or "network".
    property string view: ""
    function toggle(name) {
        root.section = root.section === name ? "" : name;
        root.confirming = "";
    }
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

    // The pinned apps' tray icons, as far apart as the readings are.
    Row {
        visible: root.hasPinned
        spacing: Theme.space * 1.5
        Repeater {
            model: SystemTray.items
            Item {
                id: trayItem
                required property var modelData
                visible: root.pinned.includes(root.key(modelData))
                width: root.iconSize
                height: root.barHeight
                IconImage {
                    anchors.centerIn: parent
                    implicitSize: root.iconSize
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
    }

    Rectangle {
        id: button
        width: readings.width + 2 * Theme.space
        height: 24
        radius: Theme.radius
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
            // Something to click where there is nothing to report.
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: network.connected === "" && !sound.available && !root.hasBattery
                name: "caret-down"
            }
        }
        MouseArea {
            id: pointer
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                root.section = "";
                root.view = "";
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
        // What a click does, which decides how the row looks: "act" at once, "open" a window,
        // "page" turns the menu to a page, "expand" below, or "info" for nothing at all.
        property string kind: "act"
        property bool expanded: false
        readonly property bool clickable: kind !== "info"
        readonly property string arrow: kind === "open" || kind === "page" ? "caret-right"
            : kind !== "expand" ? "" : expanded ? "caret-up" : "caret-down"
        signal picked
        width: parent.width
        height: 36
        radius: Theme.radius
        color: clickable && hover.containsMouse ? Theme.surface : "transparent"
        Icon {
            id: mark
            x: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            id: name
            x: mark.x + mark.width + Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            color: entry.clickable ? Theme.text : Theme.muted
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Icon {
            id: caret
            anchors.right: parent.right
            anchors.rightMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            visible: name !== ""
            name: entry.arrow
            tint: Theme.muted
            size: 14
        }
        Text {
            anchors.right: caret.visible ? caret.left : parent.right
            anchors.rightMargin: caret.visible ? Theme.space : Theme.space * 1.5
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
            enabled: entry.clickable
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: entry.picked()
        }
    }

    PopupWindow {
        id: popup
        // Flush with the bar and the screen's right edge, so it reads as part of the bar.
        anchor.window: button.QsWindow.window
        // The window is not known until the button is placed, so start from zero.
        anchor.rect.x: (button.QsWindow.window?.width ?? 0) - width
        anchor.rect.y: Theme.barHeight
        implicitWidth: 280
        implicitHeight: list.height + 2 * Theme.space
        color: "transparent"

        Appear {
            shown: popup.visible
            anchors.fill: parent
            // Cuts off the corners that touch the bar and the screen edge.
            clip: true
            Rectangle {
                anchors.fill: parent
                anchors.topMargin: -Theme.radius
                anchors.rightMargin: -Theme.radius
                radius: Theme.radius
                color: Theme.background
                border.width: 1
                border.color: Theme.surface

                Column {
                    id: list
                    x: Theme.space
                    y: Theme.space + Theme.radius
                    width: parent.width - 2 * Theme.space - Theme.radius

                    // The way back from a page: the arrow points where it goes.
                    Entry {
                        visible: root.view !== ""
                        icon: "caret-left"
                        label: "Networks"
                        onPicked: root.view = ""
                    }
                    Brightness {
                        visible: root.view === ""
                        width: parent.width
                    }
                    Sound {
                        id: sound
                        visible: root.view === "" && available
                        width: parent.width
                        menu: true
                        open: root.section === "output"
                        onToggled: root.toggle("output")
                    }
                    Sound {
                        visible: root.view === "" && available
                        width: parent.width
                        input: true
                        menu: true
                        open: root.section === "microphone"
                        onToggled: root.toggle("microphone")
                    }
                    // The page of networks scrolls past about eight rows, so it cannot take over the screen.
                    Flickable {
                        width: parent.width
                        height: Math.min(contentHeight, 360)
                        contentHeight: network.height
                        boundsBehavior: Flickable.StopAtBounds
                        clip: true
                        Network {
                            id: network
                            width: list.width
                            list: root.view === "network"
                            // A popup has no keyboard, so a password is typed in Settings.
                            typing: false
                            onNeedsWindow: root.settings_("Network")
                        }
                    }
                    Entry {
                        visible: root.view === "" && network.available
                        icon: network.icon
                        label: network.connected !== "" ? network.connected : "Not connected"
                        value: "Networks"
                        kind: "page"
                        onPicked: root.view = "network"
                    }
                    // Bluetooth's power, as a switch in the same row style as Wi-Fi's entry.
                    Item {
                        visible: root.view === "" && network.hasBluetooth
                        width: parent.width
                        height: root.switchRow
                        Image {
                            x: Theme.space * 1.5
                            anchors.verticalCenter: parent.verticalCenter
                            sourceSize: Qt.size(root.iconSize, root.iconSize)
                            source: Icons.url(network.bluetoothOn ? "bluetooth" : "bluetooth-slash", Theme.text)
                        }
                        Text {
                            // Where every other row's name starts.
                            x: Theme.space * 3 + root.iconSize
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Bluetooth"
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }
                        Toggle {
                            anchors.right: parent.right
                            anchors.rightMargin: Theme.space * 1.5
                            anchors.verticalCenter: parent.verticalCenter
                            checked: network.bluetoothOn
                            onToggled: network.bluetoothPower(!network.bluetoothOn)
                        }
                    }
                    // Paired devices, each a row that connects it. Adding one is in Settings, where a PIN can be typed.
                    Repeater {
                        model: network.bluetoothOn ? network.pairedDevices : []
                        Entry {
                            required property var modelData
                            visible: root.view === ""
                            icon: "bluetooth"
                            label: modelData.name
                            value: network.isConnected(modelData.address) ? "Disconnect" : "Connect"
                            kind: "act"
                            onPicked: network.toggleDevice(modelData.address)
                        }
                    }
                    // What a Bluetooth click could not do. The rows keep their old state until a
                    // poll confirms it, so the failure is named here instead of passing in silence.
                    Text {
                        visible: root.view === "" && network.problem !== ""
                        width: parent.width
                        leftPadding: Theme.space
                        wrapMode: Text.Wrap
                        text: network.problem
                        color: Theme.danger
                        font.family: Theme.font
                        font.pixelSize: Theme.smallFontSize
                    }
                    Repeater {
                        id: extra
                        model: Controls.list
                        // One row each, whatever the control holds; it cannot take over the menu.
                        Column {
                            id: quick
                            required property url modelData
                            readonly property var item: held.item
                            readonly property bool open: root.section === String(modelData)
                            width: list.width
                            visible: root.view === "" && (item?.available ?? false)

                            Entry {
                                icon: quick.item?.icon ?? ""
                                label: quick.item?.title ?? ""
                                value: quick.item?.summary ?? ""
                                kind: "expand"
                                expanded: quick.open
                                onPicked: root.toggle(String(quick.modelData))
                            }
                            Flickable {
                                width: parent.width
                                // About four items; the part of the next one shows there is more.
                                height: quick.open ? Math.min(contentHeight, 216) : 0
                                visible: quick.open
                                contentHeight: held.height
                                boundsBehavior: Flickable.StopAtBounds
                                clip: true
                                Loader {
                                    id: held
                                    width: parent.width
                                    source: quick.modelData
                                }
                            }
                        }
                    }
                    // Running apps, apart from the machine's own controls.
                    Rectangle {
                        visible: root.view === "" && root.apps > 0
                        width: parent.width
                        height: 1
                        color: Theme.surface
                    }
                    Entry {
                        visible: root.view === "" && root.apps > 0
                        icon: "squares-four"
                        label: "Apps"
                        value: String(root.apps)
                        kind: "expand"
                        expanded: root.section === "apps"
                        onPicked: root.toggle("apps")
                    }
                    Apps {
                        visible: root.view === "" && root.section === "apps" && root.apps > 0
                        width: parent.width
                        pinned: root.pinned
                        keyOf: root.key
                        onPinToggled: name => root.togglePin(name)
                    }
                    Entry {
                        visible: root.view === "" && root.hasBattery
                        label: "Battery"
                        kind: "info"
                        icon: root.batteryIcon
                        value: root.batteryText
                    }
                    Entry {
                        visible: root.view === ""
                        label: "Settings"
                        kind: "open"
                        icon: "gear"
                        onPicked: root.settings_("")
                    }
                    Entry {
                        visible: root.view === ""
                        label: "Lock screen"
                        icon: "lock"
                        onPicked: {
                            popup.visible = false;
                            Quickshell.execDetached([root.kit, "lock"]);
                        }
                    }
                    Entry {
                        visible: root.view === ""
                        icon: "power"
                        label: "Power"
                        value: root.section === "power" ? "" : "Sleep, restart, shut down"
                        kind: "expand"
                        expanded: root.section === "power"
                        onPicked: root.toggle("power")
                    }
                    Repeater {
                        model: root.view === "" && root.section === "power" ? [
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
