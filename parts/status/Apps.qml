import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Widgets
import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// Every running app's tray icon, one row each, with a pin that keeps it on the bar.
Flickable {
    id: root
    // The pinned apps, by the name `keyOf` gives each.
    property var pinned: []
    property var keyOf
    signal pinToggled(string name)

    readonly property int rowHeight: 36
    readonly property int iconSize: 18
    readonly property int pinSize: 28
    // About four and a half rows: the half shows there is more.
    readonly property int tallest: 162

    height: Math.min(contentHeight, tallest)
    contentHeight: rows.height
    boundsBehavior: Flickable.StopAtBounds
    clip: true

    Column {
        id: rows
        width: root.width

        Repeater {
            model: SystemTray.items
            Rectangle {
                id: row
                required property var modelData
                readonly property bool isPinned: root.pinned.includes(root.keyOf(modelData))
                width: rows.width
                height: root.rowHeight
                radius: Theme.radius
                color: use.containsMouse ? Theme.surface : "transparent"

                IconImage {
                    id: mark
                    x: Theme.space * 1.5
                    anchors.verticalCenter: parent.verticalCenter
                    implicitSize: root.iconSize
                    source: row.modelData.icon
                }
                Text {
                    anchors.left: mark.right
                    anchors.leftMargin: Theme.space * 1.5
                    anchors.right: pin.left
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                    text: row.modelData.title || row.modelData.id
                    color: Theme.text
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                MouseArea {
                    id: use
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: mouse => {
                        const item = row.modelData;
                        if (item.hasMenu && (item.onlyMenu || mouse.button === Qt.RightButton)) {
                            const at = row.mapToItem(null, 0, row.height);
                            item.display(row.QsWindow.window, at.x, at.y);
                        } else {
                            item.activate();
                        }
                    }
                }
                // Above the row's own click area, so pinning does not also open the app.
                Rectangle {
                    id: pin
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.space
                    anchors.verticalCenter: parent.verticalCenter
                    width: root.pinSize
                    height: root.pinSize
                    radius: Theme.radius
                    color: press.containsMouse ? Theme.background : "transparent"
                    Image {
                        anchors.centerIn: parent
                        sourceSize: Qt.size(root.iconSize, root.iconSize)
                        source: Icons.url(row.isPinned ? "push-pin-fill" : "push-pin", row.isPinned ? Theme.accent : Theme.muted)
                    }
                    MouseArea {
                        id: press
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.pinToggled(root.keyOf(row.modelData))
                    }
                }
            }
        }
    }
}
