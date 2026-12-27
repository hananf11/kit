import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import "../theme"

Scope {
    id: root
    // [{ name, url, settings }] for every part that provides "bar-widget"
    property var widgets: []
    // Filled by Kit from the settings in part.toml.
    property var settings: ({})

    // The main screen's name, from the compositor.
    property string mainScreen: ""
    Process {
        command: [Quickshell.env("KIT_BIN") || "kit", "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.screens)
                    root.mainScreen = message.screens.find(screen => screen.main)?.name ?? "";
            }
        }
    }
    // Every screen, unless only the main one is wanted and it is known.
    readonly property var shownOn: {
        const main = Quickshell.screens.filter(screen => screen.name === root.mainScreen);
        return (root.settings["main-only"] ?? false) && main.length > 0 ? main : Quickshell.screens;
    }

    Variants {
        model: root.shownOn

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

            // The popups that open from the bar have this same edge, so bar and popup read as one.
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: Theme.surface
            }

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
                id: leftSide
                name: "left"
                anchors.left: parent.left
                anchors.leftMargin: Theme.space
            }
            Slot {
                name: "center"
                // In the middle, or as near to it as the groups at the sides allow. Without room
                // between them it gives way, so nothing is ever drawn over anything else.
                readonly property real from: leftSide.x + leftSide.width + Theme.space
                readonly property real to: rightSide.x - Theme.space - width
                x: Math.max(from, Math.min((parent.width - width) / 2, to))
                visible: from <= to
            }
            Slot {
                id: rightSide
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
