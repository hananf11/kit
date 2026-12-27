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
        text: view.app.screens.length > 1 ? "Screens \u00b7 the highlighted one is the main screen. Click another to change it." : "Screen"
    }
    Flow {
        width: parent.width
        spacing: Theme.space
        Repeater {
            model: view.app.screens
            Choice {
                busy: view.app.busy
                required property var modelData
                required property int index
                // Short enough for a narrow window.
                text: (index + 1) + "  " + modelData.name + "  " + modelData.height + "p"
                selected: modelData.main && view.app.screens.length > 1
                onPicked: if (view.app.screens.length > 1)
                    view.app.run(["main-screen", modelData.name], "main screen")
            }
        }
        Choice {
            text: "Identify"
            onPicked: Quickshell.execDetached([view.app.kit, "identify"])
        }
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
