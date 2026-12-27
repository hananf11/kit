import QtQuick
import "../theme"
import "../motion"

// A button, one of a set. Tab reaches it; Enter or Space picks it.
Rectangle {
    id: choice
    property alias text: caption.text
    property bool selected: false
    property bool busy: false
    signal picked

    function pick() {
        if (!choice.busy && !choice.selected)
            choice.picked();
    }

    width: caption.implicitWidth + 3 * Theme.space
    height: caption.implicitHeight + 2 * Theme.space
    radius: height / 2
    color: selected ? Theme.accent : hover.containsMouse ? Qt.lighter(Theme.surface, 1.2) : Theme.surface
    border.width: activeFocus ? 2 : 0
    border.color: Theme.text
    opacity: busy ? 0.6 : 1
    Behavior on color {
        Tint {}
    }
    activeFocusOnTab: true
    Keys.onReturnPressed: pick()
    Keys.onSpacePressed: pick()

    Text {
        id: caption
        anchors.centerIn: parent
        color: choice.selected ? Theme.background : Theme.text
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }
    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: choice.pick()
    }
}
