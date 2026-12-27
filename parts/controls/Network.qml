import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// Wi-Fi, through NetworkManager's nmcli. Passwords go to it on stdin, never in its arguments.
Column {
    id: root
    property bool available: false
    property bool enabled_: true
    property string connected: ""
    property bool wired: false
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
        if (network.name === root.connected)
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
                const up = type => rows.find(f => f[0] === type && f[1] === "connected");
                root.available = rows.some(f => f[0] === "wifi" || f[0] === "ethernet");
                root.wired = !up("wifi") && !!up("ethernet");
                root.connected = up("wifi") ? up("wifi")[2] : root.wired ? "Wired" : "";
                root.enabled_ = !rows.some(f => f[0] === "radio" && f[1] === "disabled");
            }
        }
    }
    Process {
        id: scan
        command: ["nmcli", "-t", "-f", "SIGNAL,SECURITY,SSID", "device", "wifi", "list"]
        environment: ({ LC_ALL: "C" })
        stdout: StdioCollector {
            onStreamFinished: {
                const found = new Map();
                for (const line of text.split("\n")) {
                    const f = root.fields(line);
                    if (f.length >= 3 && f[2] !== "" && !found.has(f[2]))
                        found.set(f[2], { name: f[2], signal: parseInt(f[0]), secured: f[1] !== "" && f[1] !== "--" });
                }
                // Rows must not move while someone is typing a password under them.
                if (root.asking === "")
                    root.networks = Array.from(found.values()).sort((a, b) =>
                        (b.name === root.connected) - (a.name === root.connected) || b.signal - a.signal).slice(0, 8);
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

    Text {
        visible: root.list && root.networks.length === 0
        width: parent.width
        wrapMode: Text.Wrap
        text: !root.available ? "NetworkManager is not answering." : !root.enabled_ ? "Wi-Fi is off." : "No networks found yet."
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }
    Repeater {
        model: root.list && root.enabled_ ? root.networks : []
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
                color: entry.name === root.connected || hover.containsMouse ? Theme.surface : "transparent"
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
                    text: root.joining === entry.name ? "Connecting\u2026" : entry.name === root.connected ? "Connected"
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
