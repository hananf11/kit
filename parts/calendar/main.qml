import Quickshell
import QtQuick
import QtQuick.Controls

Text {
    id: clock
    color: "#cdd6f4"
    font.pixelSize: 14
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
        anchor.rect.y: clock.height + 8
        implicitWidth: 260
        implicitHeight: 240
        color: "#1e1e2e"

        Column {
            anchors.fill: parent
            anchors.margins: 10

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                color: "#cdd6f4"
                text: Qt.formatDate(time.date, "MMMM yyyy")
            }

            DayOfWeekRow {
                width: parent.width
            }

            MonthGrid {
                width: parent.width
                month: time.date.getMonth()
                year: time.date.getFullYear()
            }
        }
    }
}
