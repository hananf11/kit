pragma Singleton
import Quickshell
import QtQuick
import "../theme"

// Quick and quiet: nothing bounces, and nothing moves that you did not cause.
Singleton {
    readonly property bool on: (Live.settings.motion ?? {}).animations ?? true
    // A debug hook for slowing every animation down so a test can sample the middle of one.
    // Unset in normal use, so it is 1.
    readonly property real slow: Math.max(1, Number(Quickshell.env("KIT_MOTION_SLOW")) || 1)
    readonly property int quick: on ? Math.round(100 * slow) : 0
    readonly property int normal: on ? Math.round(160 * slow) : 0
}
