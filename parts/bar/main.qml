import Quickshell
import QtQuick

Scope {
    id: root
    // [{ name, url }] for every part that provides "bar-widget"
    property var widgets: []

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
            implicitHeight: 30
            color: "#1e1e2e"

            Row {
                anchors.centerIn: parent
                spacing: 12

                Repeater {
                    model: root.widgets

                    Loader {
                        id: slot
                        required property var modelData
                        source: modelData.url
                        // warn, not log: Quickshell hides console.log, and `kit run` reads this.
                        onStatusChanged: if (status === Loader.Error)
                            console.warn("KIT-PART-FAILED " + slot.modelData.name)
                    }
                }
            }
        }
    }
}
