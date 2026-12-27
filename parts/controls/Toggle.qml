import QtQuick
import "../theme"
import "../motion"

// An on/off switch.
Rectangle {
    id: toggle
    property bool checked: false
    signal toggled

    width: 44
    height: 24
    radius: height / 2
    color: checked ? Theme.accent : Theme.surface
    border.width: activeFocus ? 2 : 0
    border.color: Theme.text
    Behavior on color {
        Tint {}
    }
    activeFocusOnTab: true
    Keys.onReturnPressed: toggled()
    Keys.onSpacePressed: toggled()

    Rectangle {
        width: 18
        height: 18
        radius: 9
        y: 3
        x: toggle.checked ? parent.width - width - 3 : 3
        color: toggle.checked ? Theme.background : Theme.muted
        Behavior on x {
            Glide {}
        }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: toggle.toggled()
    }
}
