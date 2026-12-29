import Quickshell
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons

Rectangle {
    id: clock
    implicitWidth: label.implicitWidth + 3 * Theme.space
    implicitHeight: label.implicitHeight + Theme.space
    radius: Theme.radius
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
        font.family: Theme.font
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

    // A button in the month's header. Its place never changes, so it can be clicked repeatedly.
    component Step: Rectangle {
        id: button
        property alias text: caption.text
        property string icon: ""
        property bool available: true
        signal picked
        width: Math.max(height, caption.implicitWidth + 2 * Theme.space)
        height: 32
        radius: Theme.radius
        color: available && hover.containsMouse ? Theme.surface : "transparent"
        Behavior on color {
            Tint {}
        }

        Image {
            anchors.centerIn: parent
            visible: button.icon !== ""
            sourceSize: Qt.size(16, 16)
            source: button.icon !== "" ? Icons.url(button.icon, Theme.text) : ""
        }
        Text {
            id: caption
            anchors.centerIn: parent
            color: Theme.text
            opacity: button.available ? 1 : 0.4
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        MouseArea {
            id: hover
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: button.available ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: if (button.available)
                button.picked()
        }
    }

    PopupWindow {
        id: popup
        // Flush with the bar and the screen's left edge, so it reads as part of the bar.
        anchor.window: clock.QsWindow.window
        anchor.rect.x: 0
        anchor.rect.y: Theme.barHeight
        implicitWidth: page.width + 4 * Theme.space
        implicitHeight: page.height + 4 * Theme.space
        color: "transparent"

        Appear {
            shown: popup.visible
            anchors.fill: parent
            // Cuts off the corners that touch the bar and the screen edge.
            clip: true
            Rectangle {
                anchors.fill: parent
                anchors.topMargin: -Theme.radius
                anchors.leftMargin: -Theme.radius
                radius: Theme.radius
                color: Theme.background
                border.width: 1
                border.color: Theme.surface

                WheelHandler {
                    onWheel: event => clock.offset += event.angleDelta.y > 0 ? -1 : 1
                }

                Column {
                    id: page
                    anchors.centerIn: parent
                    // Undoes the card's overhang, so the content stays centred in the visible part.
                    anchors.horizontalCenterOffset: Theme.radius / 2
                    anchors.verticalCenterOffset: Theme.radius / 2
                    width: 7 * 36 + (clock.weekNumbers ? 28 : 0)
                    spacing: Theme.space

                    // Today, whichever month is showing.
                    Column {
                        leftPadding: Theme.space
                        bottomPadding: Theme.space
                        Text {
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                            text: Qt.formatDate(time.date, "dddd")
                        }
                        Text {
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize * 2
                            font.weight: Font.Bold
                            text: Qt.formatDate(time.date, "d MMMM")
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: Theme.surface
                    }

                    Item {
                        width: parent.width
                        height: 32

                        Text {
                            anchors.left: parent.left
                            anchors.leftMargin: Theme.space
                            anchors.verticalCenter: parent.verticalCenter
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                            font.bold: true
                            text: Qt.formatDate(clock.shown, "MMMM yyyy")
                        }
                        Row {
                            anchors.right: parent.right
                            Step {
                                icon: "caret-left"
                                onPicked: clock.offset--
                            }
                            Step {
                                text: "Today"
                                available: clock.offset !== 0
                                onPicked: clock.offset = 0
                            }
                            Step {
                                icon: "caret-right"
                                onPicked: clock.offset++
                            }
                        }
                    }

                    GridLayout {
                        width: parent.width
                        columns: clock.weekNumbers ? 2 : 1
                        rowSpacing: 4
                        columnSpacing: 0

                        Item {
                            visible: clock.weekNumbers
                            implicitWidth: 28
                            implicitHeight: 1
                        }

                        DayOfWeekRow {
                            Layout.fillWidth: true
                            spacing: 0
                            padding: 0
                            delegate: Text {
                                required property string shortName
                                text: shortName
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: Theme.smallFontSize
                                horizontalAlignment: Text.AlignHCenter
                            }
                        }

                        WeekNumberColumn {
                            visible: clock.weekNumbers
                            Layout.fillHeight: true
                            implicitWidth: 28
                            spacing: 0
                            padding: 0
                            month: clock.shown.getMonth()
                            year: clock.shown.getFullYear()
                            delegate: Text {
                                required property int weekNumber
                                text: weekNumber
                                // Muted on its own meets the contrast rule; an opacity under it
                                // would drop it below.
                                color: Theme.muted
                                font.family: Theme.font
                                font.pixelSize: Theme.smallFontSize
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }
                        }

                        MonthGrid {
                            Layout.fillWidth: true
                            spacing: 0
                            padding: 0
                            month: clock.shown.getMonth()
                            year: clock.shown.getFullYear()
                            delegate: Item {
                                id: day
                                required property var model
                                readonly property bool inMonth: model.month === clock.shown.getMonth()
                                implicitWidth: 36
                                implicitHeight: 32

                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 30
                                    height: 30
                                    radius: height / 2
                                    visible: day.model.today && day.inMonth
                                    color: Theme.accent
                                }
                                Text {
                                    anchors.centerIn: parent
                                    text: day.model.day
                                    // The month's days are content, weekends included: muting them
                                    // read as "you cannot pick this". Other months' days are muted,
                                    // which still meets the contrast rule, instead of a faint opacity.
                                    color: day.model.today && day.inMonth ? Theme.background
                                        : day.inMonth ? Theme.text : Theme.muted
                                    font.family: Theme.font
                                    font.pixelSize: Theme.fontSize
                                    font.bold: day.model.today && day.inMonth
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
