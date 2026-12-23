// Kit's title bar for KWin. Colours and sizes come from the theme, like every part.
import QtQuick
import QtQuick.Effects
import org.kde.kwin.decoration
import "theme.js" as Theme

Decoration {
    id: root

    readonly property bool active: decoration.client.active
    readonly property bool maximized: decoration.client.maximized
    readonly property real corner: maximized ? 0 : Theme.radius

    alpha: true

    Component.onCompleted: {
        borders.setBorders(0);
        borders.setTitle(Theme.barHeight);
        maximizedBorders.setBorders(0);
        maximizedBorders.setTitle(Theme.barHeight);
        padding.setAllBorders(32);
    }

    RectangularShadow {
        visible: !root.maximized
        anchors.fill: frame
        radius: Theme.radius
        blur: 30
        offset.y: 8
        color: root.active ? "#70000000" : "#38000000"
    }

    // The client covers everything below the title bar.
    Item {
        id: frame
        anchors.fill: parent
        anchors.margins: root.maximized ? 0 : 32

        Rectangle {
            id: titleBar
            width: parent.width
            height: Theme.barHeight
            topLeftRadius: root.corner
            topRightRadius: root.corner
            color: root.active ? Theme.surface : Theme.background

            Component.onCompleted: decoration.installTitleItem(titleBar)

            Text {
                anchors.centerIn: parent
                width: parent.width - 240
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: decoration.client.caption
                color: root.active ? Theme.text : Theme.muted
                font.pixelSize: Theme.fontSize
                font.weight: Font.DemiBold
            }

            Row {
                anchors.right: parent.right
                anchors.rightMargin: Theme.space
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                Control {
                    buttonType: DecorationOptions.DecorationButtonMinimize
                    icon: "minimize"
                }
                Control {
                    buttonType: DecorationOptions.DecorationButtonMaximizeRestore
                    icon: "maximize"
                }
                Control {
                    buttonType: DecorationOptions.DecorationButtonClose
                    icon: "close"
                }
            }
        }
    }

    // GNOME-like: no fill at rest, a soft circle on hover, thin line icons drawn from the theme text colour.
    component Control: DecorationButton {
        id: control
        property string icon: "close"
        readonly property color ink: root.active || hovered ? Theme.text : Theme.muted

        width: 28
        height: 28

        Rectangle {
            anchors.centerIn: parent
            width: 24
            height: 24
            radius: 12
            color: control.pressed ? Qt.alpha(Theme.text, 0.22)
                : control.hovered ? (control.icon === "close" ? Theme.accent : Qt.alpha(Theme.text, 0.14))
                : "transparent"
            Behavior on color { ColorAnimation { duration: 100 } }
        }

        Item {
            anchors.centerIn: parent
            width: 10
            height: 10
            readonly property color line: control.hovered && control.icon === "close" ? Theme.background : control.ink

            // minimise
            Rectangle {
                visible: control.icon === "minimize"
                anchors.centerIn: parent
                width: 10; height: 1.5; radius: 1
                color: parent.line
            }
            // maximise / restore
            Rectangle {
                visible: control.icon === "maximize"
                anchors.fill: parent
                radius: 2
                color: "transparent"
                border.width: 1.5
                border.color: parent.line
                Rectangle {
                    visible: root.maximized
                    x: 2; y: -3; width: 8; height: 8; radius: 2
                    color: "transparent"
                    border.width: 1.5
                    border.color: parent.parent.line
                    z: -1
                }
            }
            // close
            Repeater {
                model: control.icon === "close" ? [45, -45] : []
                Rectangle {
                    required property int modelData
                    anchors.centerIn: parent
                    width: 13; height: 1.5; radius: 1
                    rotation: modelData
                    color: parent.line
                }
            }
        }
    }
}
