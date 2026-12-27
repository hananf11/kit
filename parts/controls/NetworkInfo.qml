import QtQuick
import "../theme"

// A network row that is information only: muted label, no hover.
Item {
    id: info
    property alias icon: mark.source
    property alias label: name.text
    property alias value: detail.text
    readonly property int rowHeight: 36
    readonly property int iconSize: 18
    width: parent.width
    height: rowHeight
    Image {
        id: mark
        x: Theme.space
        // Kept when there is no symbol, so the label stays in line with the rows around it.
        width: info.iconSize
        anchors.verticalCenter: parent.verticalCenter
        sourceSize: Qt.size(info.iconSize, info.iconSize)
    }
    Text {
        id: name
        anchors.left: mark.right
        anchors.leftMargin: Theme.space * 1.5
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width * 0.6
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }
    Text {
        id: detail
        anchors.right: parent.right
        anchors.rightMargin: Theme.space * 1.5
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: Theme.smallFontSize
    }
}
