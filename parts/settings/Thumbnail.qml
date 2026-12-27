import QtQuick
import "../theme"

// A picture to click on, decoded small.
Rectangle {
    id: thumbnail
    property string path: ""
    property bool selected: false
    signal picked
    radius: Theme.radius
    color: Theme.surface
    Text {
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        anchors.centerIn: parent
        visible: image.status === Image.Error
        text: "Cannot show this one"
        color: Theme.muted
    }
    Image {
        id: image
        anchors.fill: parent
        anchors.margins: 3
        // Decoded small and off the drawing thread: wallpapers are often 4K or larger.
        source: thumbnail.path ? "file://" + encodeURI(thumbnail.path).replace(/#/g, "%23") : ""
        sourceSize.width: 320
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        clip: true
    }
    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: "transparent"
        border.width: thumbnail.selected || pointer.containsMouse ? 3 : 0
        border.color: thumbnail.selected ? Theme.accent : Theme.muted
    }
    MouseArea {
        id: pointer
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: thumbnail.picked()
    }
}
