import Quickshell
import QtQuick
import QtQuick.Controls
import "../theme/theme.js" as Theme

Text {
    id: clock
    color: Theme.text
    font.pixelSize: Theme.fontSize
    text: Qt.formatDateTime(time.date, "ddd d MMM  HH:mm")

    SystemClock {
        id: time
        precision: SystemClock.Minutes
    }

    MouseArea {
        anchors.fill: parent
        onClicked: popup.visible = !popup.visible
    }

    PopupWindow {
        id: popup
        anchor.item: clock
        anchor.rect.y: clock.height + Theme.space
        implicitWidth: 260
        implicitHeight: month.implicitHeight + 2 * Theme.space
        color: Theme.background

        Column {
            id: month
            anchors {
                left: parent.left
                right: parent.right
                top: parent.top
                margins: Theme.space
            }

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                color: Theme.text
                text: Qt.formatDate(time.date, "MMMM yyyy")
            }

            DayOfWeekRow {
                width: parent.width
                delegate: Text {
                    required property string shortName
                    text: shortName
                    color: Theme.muted
                    horizontalAlignment: Text.AlignHCenter
                }
            }

            MonthGrid {
                width: parent.width
                month: time.date.getMonth()
                year: time.date.getFullYear()
                delegate: Text {
                    required property var model
                    text: model.day
                    color: model.today ? Theme.accent : Theme.text
                    font.bold: model.today
                    opacity: model.month === time.date.getMonth() ? 1 : 0.35
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
