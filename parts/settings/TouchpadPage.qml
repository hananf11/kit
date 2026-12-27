pragma ComponentBehavior: Bound
import QtQuick
import "../theme"
import "../controls"

// Tapping, scrolling and pointer speed. Only a session on a real screen has these devices.
Column {
    id: view
    required property var app
    spacing: 2 * Theme.space

    component Switch: Row {
        id: line
        required property string label
        required property string key
        spacing: Theme.space * 1.5
        Toggle {
            checked: view.app.input[line.key] === true
            onToggled: view.app.run(["input", line.key, checked ? "off" : "on"], line.label.toLowerCase())
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            text: line.label
        }
    }
    Switch {
        label: "Tap to click"
        key: "tap"
    }
    Switch {
        label: "Scroll the way your fingers move"
        key: "natural"
    }
    Options {
        app: view.app
        width: view.width
        label: "Pointer speed"
        key: "speed"
        choices: [{ text: "Slow", value: "-50" }, { text: "Normal", value: "0" }, { text: "Fast", value: "50" }]
    }
    Label {
        width: view.width
        wrapMode: Text.Wrap
        color: Theme.muted
        text: "These apply when Kit drives the screen itself, not in a window on another desktop."
    }
}
