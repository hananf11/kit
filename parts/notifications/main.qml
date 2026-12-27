import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland
import Quickshell.Widgets
import QtQuick
import "../theme"
import "../motion"
import "../icons/icons.js" as Icons

Scope {
    id: root

    NotificationServer {
        id: server
        actionsSupported: true
        bodySupported: true
        imageSupported: true
        keepOnReload: true
        onNotification: notification => notification.tracked = true
    }

    PanelWindow {
        visible: server.trackedNotifications.values.length > 0
        // Bottom right, clear of the bar and of window buttons.
        anchors {
            bottom: true
            right: true
        }
        margins {
            bottom: Theme.space
            right: Theme.space
        }
        implicitWidth: 360
        implicitHeight: Math.max(1, stack.height)
        exclusionMode: ExclusionMode.Normal
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "kit-notifications"
        color: "transparent"

        Column {
            id: stack
            width: parent.width
            spacing: Theme.space
            move: Transition {
                Glide {
                    properties: "y"
                }
            }

            Repeater {
                model: server.trackedNotifications
                Rectangle {
                    id: card
                    required property var modelData
                    required property int index
                    readonly property bool urgent: modelData.urgency === NotificationUrgency.Critical
                    // The newest few; older ones wait their turn.
                    visible: index >= server.trackedNotifications.values.length - 4
                    width: stack.width
                    height: text.height + 3 * Theme.space
                    radius: Theme.radius
                    color: Theme.background
                    border.width: urgent ? 2 : 1
                    border.color: urgent ? Theme.danger : Theme.surface

                    property bool arrived: false
                    Component.onCompleted: arrived = true
                    opacity: arrived ? 1 : 0
                    transform: Translate {
                        x: card.arrived ? 0 : 40
                        Behavior on x {
                            Glide {}
                        }
                    }
                    Behavior on opacity {
                        Glide {}
                    }

                    // Urgent ones stay until dismissed, as do any being read.
                    Timer {
                        running: !card.urgent && !pointer.containsMouse && card.visible
                        interval: card.modelData.expireTimeout > 0 ? card.modelData.expireTimeout * 1000 : 6000
                        onTriggered: card.modelData.expire()
                    }
                    MouseArea {
                        id: pointer
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const usual = card.modelData.actions.find(a => a.identifier === "default");
                            if (usual)
                                usual.invoke();
                            card.modelData.dismiss();
                        }
                    }

                    IconImage {
                        id: icon
                        x: Theme.space * 1.5
                        y: Theme.space * 1.5
                        implicitSize: 32
                        readonly property string own: card.modelData.image !== "" ? card.modelData.image
                            : Quickshell.iconPath(card.modelData.appIcon, true)
                        source: own !== "" ? own
                            : Icons.url("bell", card.urgent ? Theme.danger : Theme.muted)
                    }
                    Column {
                        id: text
                        x: icon.x + icon.width + Theme.space * 1.5
                        y: Theme.space * 1.5
                        width: parent.width - x - Theme.space * 1.5
                        spacing: 4

                        Text {
                            width: parent.width
                            text: card.modelData.summary
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Theme.text
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                            font.bold: true
                        }
                        Text {
                            width: parent.width
                            visible: text !== ""
                            text: card.modelData.body
                            // Text from any app, so nothing in it is treated as markup.
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            maximumLineCount: 4
                            elide: Text.ElideRight
                            color: Theme.muted
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }
                        Text {
                            width: parent.width
                            visible: card.modelData.appName !== ""
                            text: card.modelData.appName
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Theme.muted
                            opacity: 0.7
                            font.family: Theme.font
                            font.pixelSize: Theme.smallFontSize
                        }
                        Row {
                            spacing: Theme.space
                            Repeater {
                                // "default" is what clicking the card does, not a button of its own.
                                model: card.modelData.actions.filter(a => a.identifier !== "default" && a.text !== "")
                                Rectangle {
                                    id: button
                                    required property var modelData
                                    width: caption.implicitWidth + 3 * Theme.space
                                    height: caption.implicitHeight + Theme.space
                                    radius: Theme.radius
                                    color: Theme.surface
                                    Text {
                                        id: caption
                                        anchors.centerIn: parent
                                        text: button.modelData.text
                                        color: Theme.text
                                        font.family: Theme.font
                                        font.pixelSize: Theme.smallFontSize
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: button.modelData.invoke()
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
