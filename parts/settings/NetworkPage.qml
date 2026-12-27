import QtQuick
import "../theme"
import "../controls"

// Ethernet and Wi-Fi.
Column {
    id: view
    // The settings window.
    required property var app
    spacing: Theme.space
    Choice {
        busy: view.app.busy
        visible: wifi.available
        text: wifi.enabled_ ? "Turn Wi-Fi off" : "Turn Wi-Fi on"
        onPicked: wifi.power(!wifi.enabled_)
    }
    Network {
        id: wifi
        width: parent.width
        list: true
    }
}
