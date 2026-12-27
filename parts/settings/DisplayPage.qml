import Quickshell
import QtQuick
import "../theme"
import "../controls"

// The screens, then scale and brightness.
Column {
    id: view
    // The settings window.
    required property var app
    spacing: Theme.space
    readonly property bool barOnMain: app.settings.find(s => s.part === "bar" && s.key === "main-only")?.value === true

    Label {
        width: parent.width
        wrapMode: Text.Wrap
        text: view.app.screens.length > 1 ? "Drag the screens to match your desk. Click one to make it the main screen." : "Screen"
    }
    ScreenLayout {
        width: parent.width
        app: view.app
    }
    Choice {
        text: "Identify"
        onPicked: Quickshell.execDetached([view.app.kit, "identify"])
    }
    Row {
        visible: view.app.screens.length > 1 || view.barOnMain
        spacing: Theme.space * 1.5
        Toggle {
            checked: view.barOnMain
            onToggled: view.app.run(["set", "bar", "main-only", String(!view.barOnMain)], "bar")
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: view.width - x
            wrapMode: Text.Wrap
            text: "Show the bar on the main screen only"
        }
    }

    // One row for each screen; with one screen it is simply "Scale".
    Repeater {
        model: view.app.screens
        Column {
            id: scaled
            required property var modelData
            required property int index
            readonly property bool alone: view.app.screens.length < 2
            width: view.width
            spacing: Theme.space
            Label {
                text: scaled.alone ? "Scale" : "Scale of screen " + (scaled.index + 1) + " (" + scaled.modelData.name + ")"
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
                        selected: Math.abs(scaled.modelData.scale - modelData) < 0.01
                        onPicked: view.app.run(scaled.alone ? ["scale", String(modelData)]
                            : ["scale", String(modelData), scaled.modelData.name], "scale")
                    }
                }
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
