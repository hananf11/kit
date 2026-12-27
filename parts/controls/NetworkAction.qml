import QtQuick
import "../theme"
import "../icons/icons.js" as Icons

// A network row that can be clicked: an icon, a name, a note and an optional caret.
Rectangle {
    id: line
    property alias icon: lmark.source
    property alias label: lname.text
    property string value: ""
    property string caret: ""
    property bool danger: false
    signal picked
    readonly property int rowHeight: 36
    readonly property int iconSize: 18
    width: parent.width
    height: rowHeight
    radius: Theme.radius
    color: lhover.containsMouse ? Theme.surface : "transparent"
    border.width: activeFocus ? 2 : 0
    border.color: Theme.text
    activeFocusOnTab: true
    Keys.onReturnPressed: picked()
    Keys.onSpacePressed: picked()
    Image {
        id: lmark
        x: Theme.space
        width: line.iconSize
        anchors.verticalCenter: parent.verticalCenter
        sourceSize: Qt.size(18, 18)
    }
    Text {
        id: lname
        anchors.left: lmark.right
        anchors.leftMargin: Theme.space * 1.5
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width * 0.6
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: line.danger ? Theme.danger : Theme.text
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }
    Image {
        id: lcaret
        anchors.right: parent.right
        anchors.rightMargin: Theme.space * 1.5
        anchors.verticalCenter: parent.verticalCenter
        visible: line.caret !== ""
        sourceSize: Qt.size(14, 14)
        source: line.caret === "" ? "" : Icons.url(line.caret, Theme.muted)
    }
    Text {
        anchors.right: lcaret.visible ? lcaret.left : parent.right
        anchors.rightMargin: lcaret.visible ? Theme.space : Theme.space * 1.5
        anchors.verticalCenter: parent.verticalCenter
        text: line.value
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: Theme.smallFontSize
    }
    MouseArea {
        id: lhover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: line.picked()
    }
}
