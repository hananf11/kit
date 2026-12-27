import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// Drives that can be taken out, through lsblk and udisks. A drive is never forced.
Column {
    id: root
    // What a quick control tells the menu, which draws the row and opens the rest below it.
    readonly property bool available: drives.length > 0
    readonly property string title: "Drives"
    readonly property string icon: "eject"
    readonly property string summary: drives.length + " connected"
    // Shown in the bar while there is something to eject.
    readonly property string indicator: drives.some(d => root.done.indexOf(d.path) < 0) ? "usb" : ""
    property var drives: []
    // Ejected but still plugged in: a card left in its reader.
    property var done: []
    property string working: ""
    property string failed: ""
    property string problem: ""

    function all(device) {
        return [device].concat(...(device.children ?? []).map(root.all));
    }
    // The system's own disk is never offered.
    function inUseBySystem(device) {
        return root.all(device).some(d => (d.mountpoints ?? []).some(m =>
            m !== null && (["/", "/home", "/usr", "/var", "[SWAP]"].indexOf(m) >= 0 || m.startsWith("/boot"))));
    }
    function removable(d) {
        const outside = d.hotplug || d.rm || d.tran === "usb" || d.tran === "mmc";
        // An empty card reader or disc tray has no size.
        return (d.type === "disk" || d.type === "rom") && outside && d.size !== "0B" && !root.inUseBySystem(d);
    }
    function label(d) {
        const labels = root.all(d).map(c => c.label).filter(l => l);
        return labels.length > 0 ? labels.join(", ") : d.model ? d.model.trim()
            : d.tran === "mmc" ? "SD card" : d.type === "rom" ? "Disc" : "Drive";
    }
    // Innermost first: unmount what is mounted, then lock what was unlocked.
    function steps(device) {
        const children = device.children ?? [];
        const own = [];
        if ((device.mountpoints ?? []).some(m => m !== null))
            own.push("unmount " + device.path);
        if (device.fstype === "crypto_LUKS" && children.length > 0)
            own.push("lock " + device.path);
        return [].concat(...children.map(root.steps), own);
    }
    function eject(drive) {
        if (root.working !== "")
            return;
        root.working = drive.path;
        root.failed = "";
        // Power off where the hardware can; a drive that cannot is still safe once unmounted.
        const last = drive.type === "rom" ? 'eject "$0"'
            : 'udisksctl power-off --no-user-interaction -b "$0" || true';
        action.command = ["sh", "-c", 'for step; do udisksctl ${step% *} --no-user-interaction -b "${step#* }" || exit 1; done; ' + last,
            drive.path].concat(root.steps(drive));
        action.running = true;
    }

    Process {
        id: action
        stderr: StdioCollector {
            id: errors
        }
        onExited: code => {
            if (code === 0) {
                root.done = root.done.concat([root.working]);
            } else {
                root.failed = root.working;
                root.problem = errors.text.indexOf("busy") >= 0 ? "Still in use: close its files and try again"
                    : "Could not eject it";
                console.warn("drives: " + errors.text);
            }
            root.working = "";
            list.running = true;
        }
    }
    Process {
        id: list
        command: ["lsblk", "--json", "--output", "NAME,PATH,TYPE,TRAN,HOTPLUG,RM,SIZE,LABEL,MODEL,FSTYPE,MOUNTPOINTS"]
        stdout: StdioCollector {
            onStreamFinished: if (text.length > 0) {
                const found = JSON.parse(text).blockdevices.filter(root.removable);
                // Forgotten once gone or mounted again, so it can be ejected again.
                root.done = root.done.filter(path => found.some(d => d.path === path && root.steps(d).length === 0));
                root.drives = found;
            }
        }
    }
    Timer {
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: list.running = true
    }

    Repeater {
        model: root.drives
        Item {
            id: row
            required property var modelData
            readonly property string path: modelData.path
            readonly property bool ejected: root.done.indexOf(path) >= 0
            width: root.width
            height: 48

            Image {
                id: mark
                x: Theme.space * 1.5
                anchors.verticalCenter: parent.verticalCenter
                width: 18
                height: 18
                sourceSize: Qt.size(18, 18)
                source: Icons.url(row.modelData.tran === "mmc" ? "sim-card" : "usb", Theme.text)
            }
            Column {
                anchors.left: mark.right
                anchors.leftMargin: Theme.space * 1.5
                anchors.right: button.left
                anchors.rightMargin: Theme.space
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    text: root.label(row.modelData)
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: row.ejected ? "Safe to remove" : root.working === row.path ? "Ejecting…"
                        : root.failed === row.path ? root.problem : row.modelData.size
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
            }
            Rectangle {
                id: button
                visible: !row.ejected
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 36
                height: 32
                radius: Theme.radius
                color: hover.containsMouse ? Theme.surface : "transparent"
                Image {
                    anchors.centerIn: parent
                    width: 18
                    height: 18
                    sourceSize: Qt.size(18, 18)
                    source: Icons.url("eject", Theme.text)
                }
                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.eject(row.modelData)
                }
            }
        }
    }
}
