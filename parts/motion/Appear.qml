import QtQuick

// Fades and slides its contents in when `shown`. Put a menu or card inside and let it fill this.
Item {
    id: root
    property bool shown: true
    // Where it slides in from, in pixels.
    property real fromY: -8
    property real fromX: 0
    property bool ready: false
    readonly property bool there: shown && ready
    Component.onCompleted: ready = true

    opacity: there ? 1 : 0
    transform: Translate {
        x: root.there ? 0 : root.fromX
        y: root.there ? 0 : root.fromY
        Behavior on x {
            enabled: root.shown
            Glide {}
        }
        Behavior on y {
            enabled: root.shown
            Glide {}
        }
    }
    Behavior on opacity {
        // Hiding is immediate: its window has already gone.
        enabled: root.shown
        Glide {}
    }
}
