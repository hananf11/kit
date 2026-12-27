import Quickshell
import Quickshell.Wayland
import QtQuick
import "../theme"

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

            component Slot: Row {
                id: side
                property string name
                height: parent.height
                spacing: Theme.space

                Repeater {
                    model: root.widgets.filter(widget => (widget.slot ?? "center") === side.name)

                    Loader {
                        id: slot
                        required property QtObject modelData
                        anchors.verticalCenter: parent.verticalCenter
                        Component.onCompleted: setSource(modelData.url,
                            modelData.settings ? { settings: modelData.settings } : {})
                        onLoaded: if (modelData.settings)
                            item.settings = Qt.binding(() => slot.modelData.settings)
                        // warn, not log: Quickshell hides console.log, and `kit run` reads this.
                        onStatusChanged: if (status === Loader.Error)
                            console.warn("KIT-PART-FAILED " + slot.modelData.name)
                    }
                }
            }

            Slot {
                name: "left"
                anchors.left: parent.left
                anchors.leftMargin: Theme.space
            }
            Slot {
                name: "center"
                anchors.horizontalCenter: parent.horizontalCenter
            }
            Slot {
                name: "right"
                anchors.right: parent.right
                // With the status button's own padding, as far in as the clock is on the left.
                anchors.rightMargin: Theme.space * 1.5
                // The compositor draws the recording icons to the left of this group.
                function report() {
                    Quickshell.execDetached([Quickshell.env("KIT_BIN") || "kit", "status-width", String(Math.ceil(width))]);
                }
                onWidthChanged: report()
                Component.onCompleted: report()
            }
        }
    }
}
