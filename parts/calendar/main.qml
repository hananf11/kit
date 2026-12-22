import Quickshell
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme/theme.js" as Theme

Rectangle {
    id: clock
    implicitWidth: label.implicitWidth + 3 * Theme.space
    implicitHeight: label.implicitHeight + Theme.space
    radius: height / 2
    color: mouse.containsMouse || popup.visible ? Theme.surface : "transparent"

    // Filled by Kit from the settings in part.toml.
    property var settings: ({})
    readonly property bool weekNumbers: settings["week-numbers"] === true

    // Months away from the current one that the popup is showing.
    property int offset: 0
    readonly property date shown: new Date(time.date.getFullYear(), time.date.getMonth() + offset, 1)

    SystemClock {
        id: time
        precision: SystemClock.Minutes
    }

    Text {
        id: label
        anchors.centerIn: parent
        color: Theme.text
        font.pixelSize: Theme.fontSize
        text: Qt.formatDateTime(time.date, clock.settings["clock"] === "12-hour"
            ? "ddd d MMM  ·  h:mm AP" : "ddd d MMM  ·  HH:mm")
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            clock.offset = 0;
            popup.visible = !popup.visible;
        }
    }

    component Arrow: Text {
        id: arrow
        property int step
        width: 24
        color: hover.containsMouse ? Theme.accent : Theme.muted
        font.pixelSize: Theme.fontSize
        horizontalAlignment: Text.AlignHCenter

        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: clock.offset += arrow.step
        }
    }

    PopupWindow {
        id: popup
        anchor.item: clock
        anchor.rect.x: (clock.width - width) / 2
        anchor.rect.y: clock.height + Theme.space
        implicitWidth: clock.weekNumbers ? 304 : 272
        implicitHeight: month.implicitHeight + 3 * Theme.space
        color: "transparent"

        Rectangle {
            anchors.fill: parent
            radius: Theme.radius
            color: Theme.background

            Column {
                id: month
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                    margins: Theme.space * 1.5
                }
                spacing: Theme.space

                Row {
                    width: parent.width

                    Arrow {
                        text: "‹"
                        step: -1
                    }

                    Text {
                        width: parent.width - 48
                        horizontalAlignment: Text.AlignHCenter
                        color: Theme.text
                        font.pixelSize: Theme.fontSize
                        font.bold: true
                        text: Qt.formatDate(clock.shown, "MMMM yyyy")
                    }

                    Arrow {
                        text: "›"
                        step: 1
                    }
                }

                // Only takes up space once you have moved away from the current month.
                Text {
                    visible: clock.offset !== 0
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: "Back to today"
                    color: Theme.accent
                    font.pixelSize: Theme.smallFontSize
                    font.underline: today.containsMouse

                    MouseArea {
                        id: today
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: clock.offset = 0
                    }
                }

                GridLayout {
                    width: parent.width
                    columns: clock.weekNumbers ? 2 : 1
                    rowSpacing: Theme.space

                    Item {
                        visible: clock.weekNumbers
                        implicitWidth: 24
                        implicitHeight: 1
                    }

                DayOfWeekRow {
                    Layout.fillWidth: true
                    delegate: Text {
                        required property string shortName
                        text: shortName
                        color: Theme.muted
                        font.pixelSize: Theme.smallFontSize
                        horizontalAlignment: Text.AlignHCenter
                    }
                }

                    WeekNumberColumn {
                        visible: clock.weekNumbers
                        Layout.fillHeight: true
                        implicitWidth: 24
                        month: clock.shown.getMonth()
                        year: clock.shown.getFullYear()
                        delegate: Text {
                            required property int weekNumber
                            text: weekNumber
                            color: Theme.muted
                            font.pixelSize: Theme.smallFontSize
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                MonthGrid {
                    Layout.fillWidth: true
                    month: clock.shown.getMonth()
                    year: clock.shown.getFullYear()
                    delegate: Item {
                        id: day
                        required property var model
                        implicitWidth: 28
                        implicitHeight: 24

                        Rectangle {
                            anchors.centerIn: parent
                            width: 24
                            height: 24
                            radius: 12
                            visible: day.model.today
                            color: Theme.accent
                        }

                        Text {
                            anchors.centerIn: parent
                            text: day.model.day
                            color: day.model.today ? Theme.background : Theme.text
                            font.pixelSize: Theme.smallFontSize
                            font.bold: day.model.today
                            opacity: day.model.month === clock.shown.getMonth() ? 1 : 0.35
                        }
                    }
                }
                }
            }
        }
    }
}
