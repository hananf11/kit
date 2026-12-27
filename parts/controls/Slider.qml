import QtQuick
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons

// An icon, a track and the value. Click or drag the track, or use the wheel.
Item {
    id: root
    property string icon
    property real value: 0
    signal moved(real value)
    signal iconClicked

    height: 36

    function pick(v) {
        root.moved(Math.max(0, Math.min(1, v)));
    }

    Image {
        id: mark
        x: Theme.space
        anchors.verticalCenter: parent.verticalCenter
        sourceSize: Qt.size(18, 18)
        source: Icons.url(root.icon, Theme.text)
        MouseArea {
            anchors.fill: parent
            anchors.margins: -Theme.space
            cursorShape: Qt.PointingHandCursor
            onClicked: root.iconClicked()
        }
    }
    Item {
        id: track
        anchors.left: mark.right
        anchors.right: number.left
        anchors.leftMargin: Theme.space * 1.5
        anchors.rightMargin: Theme.space
        height: parent.height

        Rectangle {
            width: parent.width
            height: 6
            radius: 3
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.surface
            Rectangle {
                width: parent.width * Math.min(root.value, 1)
                height: parent.height
                radius: parent.radius
                color: Theme.accent
                Behavior on width {
                    Glide {
                        duration: Motion.quick
                    }
                }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onPressed: mouse => root.pick(mouse.x / width)
            onPositionChanged: mouse => root.pick(mouse.x / width)
        }
        WheelHandler {
            onWheel: event => root.pick(root.value + (event.angleDelta.y > 0 ? 0.05 : -0.05))
        }
    }
    Text {
        id: number
        anchors.right: parent.right
        anchors.rightMargin: Theme.space
        anchors.verticalCenter: parent.verticalCenter
        width: 40
        horizontalAlignment: Text.AlignRight
        text: Math.round(root.value * 100) + "%"
        color: Theme.muted
        font.family: Theme.font
        font.pixelSize: Theme.smallFontSize
    }
}
