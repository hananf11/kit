import Quickshell
import Quickshell.Wayland
import QtQuick
import "../theme/theme.js" as Theme

Scope {
    id: root
    // [{ name, url, settings }] for every part that provides "bar-widget"
    property var widgets: []
    // Filled by Kit from the settings in part.toml.
    property var settings: ({})

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: panel
            required property var modelData
            screen: modelData
            anchors {
                top: true
                left: true
                right: true
            }
            implicitHeight: Theme.barHeight
            color: Qt.alpha(Theme.background, (root.settings.opacity ?? 100) / 100)
            // The compositor's blur rule matches this name.
            WlrLayershell.namespace: "kit-bar"

            Row {
                anchors.centerIn: parent
                spacing: Theme.space

                Repeater {
                    model: root.widgets

                    Loader {
                        id: slot
                        required property var modelData
                        Component.onCompleted: setSource(modelData.url,
                            modelData.settings ? { settings: modelData.settings } : {})
                        // warn, not log: Quickshell hides console.log, and `kit run` reads this.
                        onStatusChanged: if (status === Loader.Error)
                            console.warn("KIT-PART-FAILED " + slot.modelData.name)
                    }
                }
            }
        }
    }
}
