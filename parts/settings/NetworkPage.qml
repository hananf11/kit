import QtQuick
import "../theme"
import "../controls"

// Ethernet and Wi-Fi.
Column {
    id: view
    // The settings window.
    required property var app
    Network {
        width: parent.width
        list: true
    }
}
