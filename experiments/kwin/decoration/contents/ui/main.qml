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
                spacing: Theme.space

                Control {
                    buttonType: DecorationOptions.DecorationButtonMinimize
                    glyph: "–"
                }
                Control {
                    buttonType: DecorationOptions.DecorationButtonMaximizeRestore
                    glyph: "□"
                }
                Control {
                    buttonType: DecorationOptions.DecorationButtonClose
                    glyph: "×"
                }
            }
        }
    }

    component Control: DecorationButton {
        id: control
        property string glyph

        width: 24
        height: 24

        Rectangle {
            anchors.fill: parent
            radius: width / 2
            color: control.hovered ? Theme.accent : Qt.alpha(Theme.text, 0.1)

            Text {
                anchors.centerIn: parent
                text: control.glyph
                color: control.hovered ? Theme.background : Theme.text
                font.pixelSize: 16
            }
        }
    }
}
