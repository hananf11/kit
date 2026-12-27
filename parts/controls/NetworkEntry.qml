import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// One of the other networks: join it, type its password, see that it failed.
Column {
    id: entry
    required property var modelData
    // The Network list this row belongs to.
    required property var net
    readonly property int rowHeight: 40
    readonly property string name: modelData.name
    spacing: Theme.space

    Rectangle {
        width: parent.width
        height: entry.rowHeight
        radius: Theme.radius
        color: hover.containsMouse ? Theme.surface : "transparent"
        Image {
            id: mark
            x: Theme.space
            anchors.verticalCenter: parent.verticalCenter
            sourceSize: Qt.size(18, 18)
            source: Icons.url("wifi-high", Theme.text)
            opacity: 0.4 + 0.6 * Math.min(entry.modelData.signal / 70, 1)
        }
        Text {
            anchors.left: mark.right
            anchors.leftMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width * 0.6
            elide: Text.ElideRight
            text: entry.name
            textFormat: Text.PlainText
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Text {
            anchors.right: parent.right
            anchors.rightMargin: Theme.space * 1.5
            anchors.verticalCenter: parent.verticalCenter
            text: entry.net.joining === entry.name ? "Connecting\u2026"
                : entry.modelData.secured ? "Password" : "Open"
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: Theme.smallFontSize
        }
        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: entry.net.pick(entry.modelData)
        }
    }
    Rectangle {
        visible: entry.net.asking === entry.name
        width: parent.width
        height: entry.rowHeight
        radius: Theme.radius
        color: Theme.surface
        TextInput {
            id: password
            anchors.fill: parent
            anchors.margins: Theme.space * 1.5
            verticalAlignment: TextInput.AlignVCenter
            echoMode: TextInput.Password
            color: Theme.text
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
            onVisibleChanged: if (visible)
                forceActiveFocus()
            onAccepted: if (text !== "") {
                entry.net.join(entry.modelData, text);
                text = "";
            }
        }
        Text {
            anchors.fill: password
            verticalAlignment: Text.AlignVCenter
            visible: password.text === ""
            text: "Type the password, then press Enter"
            color: Theme.muted
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
    }
    Text {
        visible: entry.net.failed === entry.name
        text: "Could not connect. Check the password and try again."
        color: Theme.danger
        font.family: Theme.font
        font.pixelSize: Theme.smallFontSize
    }
}
