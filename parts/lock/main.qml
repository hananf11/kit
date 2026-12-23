import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import QtQuick.Effects
import "../theme/theme.js" as Theme

// Lock screen in GDM's style. Runs as its own Quickshell, not inside the shell, so a crashed shell
// never unlocks the session. Passwords go to the pam-auth helper on stdin; the fingerprint goes
// through fprintd-verify. Neither is ever shown or logged here.
Scope {
    id: root
    // Filled by Kit from the settings in part.toml.
    property var settings: ({})
    // The lock runs as its own Quickshell, so whoever starts it passes these in the environment.
    readonly property string wallpaper: Quickshell.env("KIT_LOCK_WALLPAPER") ?? ""
    readonly property string helper: Quickshell.env("KIT_LOCK_AUTH") ?? ""
    readonly property string service: Quickshell.env("KIT_LOCK_SERVICE") || "swaylock"
    readonly property string user: Quickshell.env("KIT_LOCK_USER") || Quickshell.env("USER") || ""
    // Sandbox only: a script that runs the helper under a fake /etc/shadow. Empty on a real desktop.
    readonly property string wrapper: Quickshell.env("KIT_LOCK_AUTH_WRAPPER") ?? ""
    readonly property bool software: Quickshell.env("QT_QUICK_BACKEND") === "software"

    Component.onCompleted: console.log("KIT-LOCK client up, helper=" + root.helper + " wrapper=" + root.wrapper)
    // Typed keys, buffered at the lock surface: a TextInput's own focus is not reliable here, and
    // the compositor hands every unlocked key to the lock surface anyway.
    property string typed: ""
    function typeKey(event) {
        if (root.passwordState === "checking")
            return;
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
            submit(root.typed);
            root.typed = "";
        } else if (event.key === Qt.Key_Backspace) {
            root.typed = root.typed.slice(0, -1);
        } else if (event.key === Qt.Key_Escape) {
            root.typed = "";
        } else if (event.text.length > 0) {
            root.typed += event.text;
            if (root.passwordState === "wrong" || root.passwordState === "error")
                root.passwordState = "idle";
        }
    }
    // idle | checking | wrong | error
    property string passwordState: "idle"
    // idle | scanning | nomatch | unavailable
    property string fingerprintState: "idle"
    property int shakes: 0

    function submit(password) {
        if (password.length === 0 || auth.running)
            return;
        if (root.helper === "") {
            root.passwordState = "error";
            return;
        }
        console.log("KIT-LOCK submitting password check");
        root.passwordState = "checking";
        pending = password;
        auth.running = true;
    }
    property string pending: ""

    function unlock() {
        console.log("KIT-LOCK unlocking");
        lock.locked = false;
        Qt.quit();
    }

    Process {
        id: auth
        command: root.wrapper !== "" ? [root.wrapper, root.helper, root.service, root.user] : [root.helper, root.service, root.user]
        stdinEnabled: true
        stdout: StdioCollector {
            id: authOut
        }
        stderr: StdioCollector {
            id: authErr
        }
        onStarted: {
            console.log("KIT-LOCK auth helper started");
            write(root.pending + "\n");
            root.pending = "";
        }
        onExited: code => {
            root.pending = "";
            console.log("KIT-LOCK auth helper exited " + code + " out=" + authOut.text.trim() + " err=" + authErr.text.trim());
            if (code === 0) {
                root.unlock();
            } else {
                console.log("KIT-LOCK password rejected, code " + code);
                root.passwordState = code === 1 ? "wrong" : "error";
                root.shakes++;
            }
        }
    }

    Process {
        id: finger
        command: ["fprintd-verify", root.user]
        stdout: StdioCollector {
            id: fingerOut
        }
        stderr: StdioCollector {
            id: fingerErr
        }
        onExited: code => {
            const out = fingerOut.text + fingerErr.text;
            console.log("KIT-LOCK fingerprint exit " + code);
            if (out.indexOf("verify-match") >= 0 && code === 0) {
                root.unlock();
            } else if (out.indexOf("verify-no-match") >= 0) {
                root.fingerprintState = "nomatch";
                root.shakes++;
            } else {
                root.fingerprintState = "unavailable";
            }
        }
        onRunningChanged: if (running)
            root.fingerprintState = "scanning"
    }

    function scan() {
        if (!finger.running)
            finger.running = true;
    }

    SystemClock {
        id: clock
        precision: SystemClock.Seconds
    }

    WlSessionLock {
        id: lock
        locked: true

        surface: Component {
            WlSessionLockSurface {
                id: surface
                color: Theme.background

                Item {
                    anchors.fill: parent
                    focus: true
                    Keys.onPressed: event => root.typeKey(event)

                    Image {
                        id: picture
                        anchors.fill: parent
                        source: root.wallpaper
                        fillMode: Image.PreserveAspectCrop
                        sourceSize.width: width
                        visible: !blur.visible
                    }
                    // Blur is a GPU effect; with the software renderer the picture is only dimmed.
                    MultiEffect {
                        id: blur
                        anchors.fill: parent
                        source: picture
                        visible: root.settings.blur === true && !root.software
                        blurEnabled: true
                        blur: 1.0
                        blurMax: 48
                    }
                    Rectangle {
                        anchors.fill: parent
                        color: "black"
                        opacity: (root.settings.dim ?? 60) / 100
                    }

                    Column {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: parent.height * 0.12
                        spacing: 6

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: Theme.text
                            font.family: "Cantarell"
                            font.pixelSize: Theme.fontSize * 8
                            font.weight: Font.Bold
                            text: Qt.formatTime(clock.date, root.settings.clock === "12-hour" ? "h:mm" : "HH:mm")
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: Theme.muted
                            font.family: "Cantarell"
                            font.pixelSize: Theme.fontSize * 2
                            text: Qt.formatDate(clock.date, "dddd, d MMMM")
                        }
                    }

                    Column {
                        id: login
                        anchors.horizontalCenter: parent.horizontalCenter
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: parent.height * 0.12
                        spacing: 16

                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 72
                            height: 72
                            radius: 36
                            color: Theme.accent
                            Text {
                                anchors.centerIn: parent
                                color: Theme.background
                                font.family: "Cantarell"
                                font.pixelSize: Theme.fontSize * 2.5
                                font.weight: Font.Bold
                                text: root.user.length > 0 ? root.user[0].toUpperCase() : "?"
                            }
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            color: Theme.text
                            font.family: "Cantarell"
                            font.pixelSize: Theme.fontSize * 2
                            font.weight: Font.DemiBold
                            text: root.user
                        }

                        Rectangle {
                            id: field
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 360
                            height: 56
                            radius: height / 2
                            // Solid, so the field stays obvious over any wallpaper.
                            color: Theme.surface
                            border.width: 2
                            border.color: root.passwordState === "wrong" || root.passwordState === "error" ? Theme.danger
                                : root.passwordState === "checking" ? Theme.accent : Theme.muted

                            SequentialAnimation {
                                id: shake
                                NumberAnimation { target: field; property: "anchors.horizontalCenterOffset"; to: -14; duration: 50 }
                                NumberAnimation { target: field; property: "anchors.horizontalCenterOffset"; to: 14; duration: 90 }
                                NumberAnimation { target: field; property: "anchors.horizontalCenterOffset"; to: -8; duration: 70 }
                                NumberAnimation { target: field; property: "anchors.horizontalCenterOffset"; to: 0; duration: 50 }
                            }
                            Connections {
                                target: root
                                function onShakesChanged() {
                                    input.text = "";
                                    shake.restart();
                                }
                            }

                            TextInput {
                                id: input
                                anchors.fill: parent
                                anchors.leftMargin: 24
                                anchors.rightMargin: 24
                                verticalAlignment: TextInput.AlignVCenter
                                horizontalAlignment: TextInput.AlignHCenter
                                echoMode: TextInput.Password
                                passwordCharacter: "\u2022"
                                font.family: "Cantarell"
                                font.pixelSize: Theme.fontSize * 2
                                color: Theme.text
                                readOnly: true
                                text: root.typed
                                enabled: root.passwordState !== "checking"
                            }
                            Text {
                                anchors.centerIn: parent
                                visible: input.text.length === 0
                                color: Theme.muted
                                font.family: "Cantarell"
                                font.pixelSize: Theme.fontSize * 1.5
                                text: root.passwordState === "checking" ? "Checking\u2026" : "Password"
                            }
                        }

                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            height: 24
                            font.family: "Cantarell"
                            font.pixelSize: Theme.fontSize * 1.3
                            color: root.passwordState === "wrong" || root.passwordState === "error" || root.fingerprintState === "nomatch" ? Theme.danger : Theme.muted
                            text: root.passwordState === "wrong" ? "Sorry, that didn\u2019t work. Please try again."
                                : root.passwordState === "error" ? "Could not check the password."
                                : root.fingerprintState === "scanning" ? "Touch the fingerprint reader\u2026"
                                : root.fingerprintState === "nomatch" ? "Fingerprint not recognised."
                                : root.fingerprintState === "unavailable" ? "Fingerprint unavailable."
                                : ""
                        }

                        Rectangle {
                            anchors.horizontalCenter: parent.horizontalCenter
                            visible: root.settings.fingerprint !== false
                            width: fpLabel.implicitWidth + 40
                            height: 40
                            radius: 20
                            color: fpMouse.containsMouse ? Theme.surface : Qt.alpha(Theme.surface, 0.6)
                            Text {
                                id: fpLabel
                                anchors.centerIn: parent
                                color: Theme.text
                                font.family: "Cantarell"
                                font.pixelSize: Theme.fontSize * 1.3
                                text: "Use fingerprint"
                            }
                            MouseArea {
                                id: fpMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: root.scan()
                            }
                        }
                    }
                }
            }
        }
    }
}
