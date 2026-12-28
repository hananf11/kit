import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import QtQuick
import "../theme"
import "../motion"

// Every workspace and the windows on it, above the menu while it is open. The compositor says when,
// so this and the menu never disagree about whether they are showing.
Scope {
    id: root
    property bool shown: false
    property var windows: []
    property int workspace: 1
    property string mainName: ""
    property real aspect: defaultAspect
    readonly property string kit: Quickshell.env("KIT_BIN") || "kit"

    readonly property real defaultAspect: 0.625
    // The widest a box is allowed to be, and the gap between boxes.
    readonly property int boxMaxWidth: 192
    readonly property int boxGap: Theme.space
    readonly property int boxBorder: 2
    // Where the strip sits: above the menu's card, which starts at 18% of the screen's height.
    readonly property real menuTop: 0.18
    readonly property int stripGap: Theme.space * 2
    // The width of the menu's card, so the strip lines up with it.
    readonly property int menuWidth: 560

    Process {
        command: [root.kit, "watch"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const message = JSON.parse(line);
                if (message.windows)
                    root.windows = message.windows;
                if (message.workspace)
                    root.workspace = message.workspace;
                const main = message.screens?.find(screen => screen.main);
                if (main && main.logicalWidth > 0) {
                    root.aspect = main.logicalHeight / main.logicalWidth;
                    root.mainName = main.name;
                }
                if (message.event === "menu")
                    root.shown = message.open === true;
            }
        }
    }

    // The first four, and any other that is in use.
    readonly property var numbers: {
        const used = root.windows.map(w => w.workspace).concat([1, 2, 3, 4, root.workspace]);
        return Array.from(new Set(used)).sort((a, b) => a - b);
    }
    readonly property real boxWidth: Math.min(root.boxMaxWidth,
        (root.menuWidth - (root.numbers.length - 1) * root.boxGap) / root.numbers.length)

    function go(number) {
        root.shown = false;
        Quickshell.execDetached([root.kit, "workspace", String(number)]);
        Quickshell.execDetached([root.kit, "menu", "--close"]);
    }

    // Made once at start and only shown or hidden after, so opening never waits for it to load.
    Variants {
        model: [Quickshell.screens.find(s => s.name === root.mainName) ?? Quickshell.screens[0]]

        PanelWindow {
            required property var modelData
            screen: modelData
            visible: root.shown
            // Only as big as the strip, so the menu's own window keeps the rest of the screen.
            anchors {
                top: true
                left: true
                right: true
            }
            margins.top: Math.max(0, screen.height * root.menuTop - implicitHeight - root.stripGap)
            implicitHeight: strip.height
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            WlrLayershell.namespace: "kit-overview"
            color: "transparent"

            Appear {
                shown: root.shown
                anchors.horizontalCenter: parent.horizontalCenter
                width: strip.width
                height: strip.height
                fromY: -12

                Row {
                    id: strip
                    spacing: root.boxGap
                    Repeater {
                        model: root.numbers
                        Rectangle {
                            id: box
                            required property int modelData
                            readonly property bool current: modelData === root.workspace
                            width: root.boxWidth
                            height: root.boxWidth * root.aspect
                            radius: Theme.radius
                            // The same see-through panel as the other floating parts.
                            color: Qt.alpha(Theme.background, Theme.popupOpacity)
                            border.width: current || hover.containsMouse ? root.boxBorder : 1
                            border.color: current ? Theme.accent : hover.containsMouse ? Theme.muted : Theme.surface
                            clip: true

                            Repeater {
                                model: root.windows.filter(w => w.workspace === box.modelData)
                                Rectangle {
                                    required property var modelData
                                    x: modelData.x * box.width
                                    y: modelData.y * box.height
                                    width: Math.max(1, modelData.w * box.width)
                                    height: Math.max(1, modelData.h * box.height)
                                    radius: Theme.radius / 2
                                    color: Qt.alpha(Theme.surface, Theme.popupOpacity + 0.3)
                                    border.width: 1
                                    border.color: modelData.focused ? Theme.accent : Theme.muted
                                }
                            }
                            Text {
                                anchors.left: parent.left
                                anchors.bottom: parent.bottom
                                anchors.margins: Theme.space / 2
                                text: box.modelData
                                color: box.current ? Theme.accent : Theme.text
                                font.family: Theme.font
                                font.pixelSize: Theme.smallFontSize
                                font.bold: box.current
                                style: Text.Outline
                                styleColor: Theme.background
                            }
                            MouseArea {
                                id: hover
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.go(box.modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
