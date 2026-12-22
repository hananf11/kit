import Quickshell
import Quickshell.Wayland
import QtQuick
import "../theme/theme.js" as Theme

Variants {
    model: Quickshell.screens

    PanelWindow {
        required property var modelData
        screen: modelData
        anchors {
            top: true
            bottom: true
            left: true
            right: true
        }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Background
        color: Theme.background

        Image {
            anchors.fill: parent
            source: Qt.resolvedUrl("wallpaper.jpg")
            fillMode: Image.PreserveAspectCrop
            sourceSize.width: width
            onStatusChanged: if (status === Image.Error)
                console.warn("KIT-PART-FAILED wallpaper")
        }
    }
}
