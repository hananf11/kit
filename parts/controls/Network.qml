import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// Wi-Fi and Ethernet, through NetworkManager's nmcli. Passwords go to it on stdin, never in its arguments.
Column {
    id: root
    property bool available: false
    property bool enabled_: true
    property string connected: ""
    property bool wired: false
    property string wifiName: ""
    // The joined network's SSID from the scan. A connection profile's name can differ from it ("Home 1").
    property string activeSsid: ""
    readonly property string current: wifiName === "" ? "" : activeSsid !== "" ? activeSsid : wifiName
    // "", "connected", "unavailable" (no cable) or "disconnected".
    property string cable: ""
    property bool checked: false
    // Saved results come first; "searched" once a fresh search has answered.
    property bool cached: false
    property bool searched: false
    // Shows the list of networks, not just the current one.
    property bool list: false
    property var networks: []
    property var known: []
    // The network being asked about, and the one being joined.
    property string asking: ""
    property string joining: ""
    property string failed: ""
    property string secret: ""
    readonly property string icon: wired ? "plugs-connected" : "wifi-high"
    spacing: 2

    // nmcli -t separates with ":" and escapes the ones inside a name.
    function fields(line) {
        return line.replace(/\\:/g, "\u0001").split(":").map(f => f.replace(/\u0001/g, ":").replace(/\\\\/g, "\\"));
    }
    function join(network, password) {
        if (join_.running)
            return;
        root.joining = network.name;
        root.failed = "";
        root.secret = password;
        join_.command = (password !== "" ? ["nmcli", "--ask"] : ["nmcli"]).concat(["device", "wifi", "connect", network.name]);
        join_.running = true;
    }
    function pick(network) {
        if (network.name === root.current)
            return;
        if (network.secured && !root.known.includes(network.name))
            root.asking = root.asking === network.name ? "" : network.name;
        else
            root.join(network, "");
    }
    function power(on) {
        root.enabled_ = on;
        Quickshell.execDetached(["nmcli", "radio", "wifi", on ? "on" : "off"]);
        again.restart();
    }

    Process {
        id: join_
        stdinEnabled: true
        stderr: StdioCollector {}
        stdout: StdioCollector {}
        onStarted: if (root.secret !== "") {
            write(root.secret + "\n");
            root.secret = "";
        }
        onExited: code => {
            root.failed = code === 0 ? "" : root.joining;
            if (code === 0)
                root.asking = "";
            root.joining = "";
            root.refresh();
        }
    }
    Process {
        id: state
        command: ["sh", "-c", "nmcli -t -f TYPE,STATE,CONNECTION device && echo radio:$(nmcli radio wifi)"]
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: {
                const rows = text.split("\n").map(root.fields);
                const up = type => rows.find(f => f[0] === type && f[1].startsWith("connected"));
                const cables = rows.filter(f => f[0] === "ethernet" && f[1] !== "unmanaged");
                root.available = rows.some(f => f[0] === "wifi" || f[0] === "ethernet");
                // A cable carries the traffic when there are both.
                root.wired = !!up("ethernet");
                root.wifiName = up("wifi") ? up("wifi")[2] : "";
                root.cable = root.wired ? "connected" : cables.length === 0 ? ""
                    : cables.every(f => f[1] === "unavailable") ? "unavailable" : "disconnected";
                root.connected = root.wired ? "Wired" : root.wifiName;
                root.checked = true;
                root.enabled_ = !rows.some(f => f[0] === "radio" && f[1] === "disabled");
            }
        }
    }
    Process {
        id: scan
        command: ["nmcli", "-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", root.cached ? "auto" : "no"]
        onExited: if (!root.cached) {
            root.cached = true;
            again.interval = 100;
            again.restart();
        } else {
            root.searched = true;
        }
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: {
                const found = new Map();
                let active = "";
                for (const line of text.split("\n")) {
                    const f = root.fields(line);
                    if (f.length < 4 || f[3] === "")
                        continue;
                    if (f[0].trim() === "*")
                        active = f[3];
                    if (!found.has(f[3]))
                        found.set(f[3], { name: f[3], signal: parseInt(f[1]), secured: f[2] !== "" && f[2] !== "--" });
                }
                root.activeSsid = active;
                // Rows must not move while someone is typing a password under them.
                if (root.asking === "")
                    root.networks = Array.from(found.values()).sort((a, b) =>
                        (b.name === root.current) - (a.name === root.current) || b.signal - a.signal).slice(0, 8);
            }
        }
    }
    Process {
        id: saved
        command: ["nmcli", "-t", "-f", "NAME", "connection", "show"]
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: root.known = text.split("\n").map(line => root.fields(line)[0])
        }
    }
    function refresh() {
        state.running = true;
        if (root.list) {
            scan.running = true;
            saved.running = true;
        }
    }
    Timer {
        id: again
        interval: 1000
        onTriggered: root.refresh()
    }
    Timer {
        interval: 8000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: root.refresh()
    }

    // Information only: muted label, no hover.
    component Now: Item {
        property alias icon: mark.source
        property alias label: name.text
        property alias value: detail.text
        width: root.width
        height: 36
        Image {
            id: mark
            x: Theme.space
            anchors.verticalCenter: parent.verticalCenter
            sourceSize: Qt.size(18, 18)
        }
        Text {
            id: name
            anchors.left: mark.right
            anchors.leftMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width * 0.6
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Text {
            id: detail
            anchors.right: parent.right
            anchors.rightMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: Theme.smallFontSize
        }
    }
    component Heading: Text {
        topPadding: 2 * Theme.space
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        font.weight: Font.Bold
    }

    Now {
        visible: root.list && root.cable !== ""
        icon: Icons.url("plugs-connected", Theme.text)
        label: "Ethernet"
        value: root.cable === "connected" ? "Connected" : root.cable === "unavailable" ? "Cable unplugged" : "Not connected"
    }
    Now {
        visible: root.list
        icon: Icons.url("wifi-high", Theme.text)
        label: root.current !== "" ? root.current : "Wi-Fi"
        value: !root.checked ? "Checking\u2026" : !root.available ? "NetworkManager is not answering"
            : !root.enabled_ ? "Off" : root.wifiName !== "" ? "Connected" : "Not connected"
    }
    Heading {
        visible: root.list && root.enabled_
        text: "Other networks"
    }
    Row {
        visible: root.list && root.enabled_ && !root.searched
        height: 36
        leftPadding: Theme.space
        spacing: Theme.space * 1.5
        Image {
            anchors.verticalCenter: parent.verticalCenter
            sourceSize: Qt.size(18, 18)
            source: Icons.url("circle-notch", Theme.muted)
            RotationAnimator on rotation {
                from: 0
                to: 360
                duration: 900
                loops: Animation.Infinite
                running: root.list && !root.searched
            }
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: "Looking for networks\u2026"
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
    }
    Text {
        visible: root.list && root.enabled_ && root.searched && root.networks.every(x => x.name === root.current)
        text: "No other networks found."
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }
    Repeater {
        model: root.list && root.enabled_ ? root.networks.filter(x => x.name !== root.current) : []
        Column {
            id: entry
            required property var modelData
            readonly property string name: modelData.name
            width: root.width
            spacing: Theme.space

            Rectangle {
                width: parent.width
                height: 40
                radius: Theme.radius
                color: hover.containsMouse ? Theme.surface : "transparent"
                Image {
                    id: mark
                    x: Theme.space
                    anchors.verticalCenter: parent.verticalCenter
                    sourceSize: Qt.size(18, 18)
                    source: Icons.url("wifi-high", Theme.text)
                    opacity: 0.4 + 0.6 * Math.min(entry.modelData.signal / 70, 1)
                }
                Text {
                    anchors.left: mark.right
                    anchors.leftMargin: Theme.space * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width * 0.6
                    elide: Text.ElideRight
                    text: entry.name
                    textFormat: Text.PlainText
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                Text {
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.space * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.joining === entry.name ? "Connecting\u2026"
                        : entry.modelData.secured ? "Password" : "Open"
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Theme.smallFontSize
                }
                MouseArea {
                    id: hover
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.pick(entry.modelData)
                }
            }
            Rectangle {
                visible: root.asking === entry.name
                width: parent.width
                height: 40
                radius: Theme.radius
                color: Theme.surface
                TextInput {
                    id: password
                    anchors.fill: parent
                    anchors.margins: Theme.space * 1.5
                    verticalAlignment: TextInput.AlignVCenter
                    echoMode: TextInput.Password
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                    onVisibleChanged: if (visible)
                        forceActiveFocus()
                    onAccepted: if (text !== "") {
                        root.join(entry.modelData, text);
                        text = "";
                    }
                }
                Text {
                    anchors.fill: password
                    verticalAlignment: Text.AlignVCenter
                    visible: password.text === ""
                    text: "Type the password, then press Enter"
                    color: Theme.muted
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
            }
            Text {
                visible: root.failed === entry.name
                text: "Could not connect. Check the password and try again."
                color: Theme.danger
                font.family: Theme.font
                font.pixelSize: Theme.smallFontSize
            }
        }
    }
}
