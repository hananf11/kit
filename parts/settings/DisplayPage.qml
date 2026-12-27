import QtQuick
import "../theme"
import "../controls"

// Scale and brightness.
Column {
    id: view
    // The settings window.
    required property var app
    spacing: Theme.space
    Label {
        text: "Scale"
    }
    Flow {
        width: parent.width
        spacing: Theme.space
        Repeater {
            model: [1, 1.25, 1.5, 1.67, 1.75, 2, 2.5, 3]
            Choice {
                busy: view.app.busy
                required property real modelData
                text: Math.round(modelData * 100) + "%"
                selected: Math.abs(view.app.scale - modelData) < 0.01
                onPicked: view.app.run(["scale", String(modelData)], "scale")
            }
        }
    }
    Brightness {
        id: brightness
        width: parent.width
    }
    Label {
        visible: !brightness.available
        text: "This screen\u2019s brightness cannot be changed from here."
        color: Theme.muted
    }
}
