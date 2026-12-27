pragma Singleton
import Quickshell
import QtQuick
import "../theme"

// Quick and quiet: nothing bounces, and nothing moves that you did not cause.
Singleton {
    readonly property bool on: (Live.settings.motion ?? {}).animations ?? true
    readonly property int quick: on ? 100 : 0
    readonly property int normal: on ? 160 : 0
}
