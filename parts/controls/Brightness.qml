import Quickshell
import Quickshell.Io
import QtQuick
import "../theme/theme.js" as Theme
import "../icons/icons.js" as Icons

// The built-in screen's brightness, through brightnessctl. Hidden where there is none.
Slider {
    id: root
    property bool available: false
    visible: available
    icon: "sun"

    onMoved: v => {
        // Never fully off: there would be nothing left to turn it back up with.
        const percent = Math.max(5, Math.round(v * 100));
        value = percent / 100;
        Quickshell.execDetached(["brightnessctl", "-q", "-c", "backlight", "set", percent + "%"]);
    }

    Process {
        id: read
        command: ["brightnessctl", "-m", "-c", "backlight", "info"]
        stdout: StdioCollector {
            onStreamFinished: {
                const percent = text.split(",")[3];
                root.available = percent !== undefined;
                if (percent !== undefined)
                    root.value = parseInt(percent) / 100;
            }
        }
    }
    Timer {
        interval: 3000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: read.running = true
    }
}
