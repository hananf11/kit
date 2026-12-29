pragma ComponentBehavior: Bound
import Quickshell
import Quickshell.Io
import QtQuick
import "../theme"

// When to lock, and the power mode where the machine has them.
Column {
    id: view
    required property var app
    spacing: 2 * Theme.space
    // "auto-cpufreq", "profiles" (GNOME's power-profiles-daemon or a stand-in for it) or "".
    property string manager: ""
    property string mode: ""
    property bool failed: false
    readonly property var modes: view.manager === "auto-cpufreq"
        ? [{ text: "Power saver", value: "powersave" }, { text: "Automatic", value: "default" }, { text: "Performance", value: "performance" }]
        : [{ text: "Power saver", value: "power-saver" }, { text: "Balanced", value: "balanced" }, { text: "Performance", value: "performance" }]

    // auto-cpufreq turns power profiles off, so it is asked first.
    function set(value) {
        view.failed = false;
        choose.command = view.manager === "auto-cpufreq"
            ? ["pkexec", "auto-cpufreq", "--force=" + (value === "default" ? "reset" : value)]
            : ["powerprofilesctl", "set", value];
        choose.running = true;
    }

    Options {
        app: view.app
        width: view.width
        label: "Lock the screen after"
        key: "lock-after"
        choices: [{ text: "1 minute", value: "60" }, { text: "5 minutes", value: "300" }, { text: "15 minutes", value: "900" }, { text: "Never", value: "0" }]
    }

    Process {
        id: read
        command: ["sh", "-c", "if command -v auto-cpufreq >/dev/null && systemctl is-active --quiet auto-cpufreq; then echo auto-cpufreq; auto-cpufreq --get-state; elif mode=$(powerprofilesctl get); then echo profiles; echo \"$mode\"; fi"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.trim().split("\n");
                view.manager = lines.length > 1 ? lines[0] : "";
                view.mode = lines.length > 1 ? lines[lines.length - 1] : "";
            }
        }
    }
    Process {
        id: choose
        // Shows what the system now has, whether or not it took the change.
        onExited: code => {
            view.failed = code !== 0;
            read.running = true;
        }
    }
    Column {
        width: parent.width
        spacing: Theme.space
        Label {
            text: "Power mode"
        }
        Flow {
            width: parent.width
            spacing: Theme.space
            visible: view.mode !== ""
            Repeater {
                model: view.modes
                Choice {
                    required property var modelData
                    busy: choose.running
                    text: modelData.text
                    selected: view.mode === modelData.value
                    onPicked: view.set(modelData.value)
                }
            }
        }
        // A click answers at once; while the command runs, say that it is working.
        Label {
            visible: choose.running
            text: "Changing the power mode\u2026"
            color: Theme.muted
        }
        Label {
            visible: view.manager === "auto-cpufreq"
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.muted
            text: "Managed by auto-cpufreq. Changing it needs an administrator password."
        }
        Label {
            visible: view.failed
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.danger
            // Names what happened and a next step, without claiming the one cause it cannot know.
            text: "The power mode was not changed. It may need an administrator password, which Kit cannot ask for yet; try making the change from a terminal."
        }
        Label {
            visible: view.mode === ""
            text: "This system has no power modes to choose from."
            color: Theme.muted
        }
        // What the README says is not handled, so the page does not leave it unsaid.
        Label {
            width: parent.width
            wrapMode: Text.Wrap
            color: Theme.muted
            text: "Turning the screen off and what closing the lid does are not handled yet."
        }
    }
}
