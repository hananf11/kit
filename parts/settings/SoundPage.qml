import QtQuick
import "../theme"
import "../controls"

// Speakers and microphones.
Column {
    id: view
    // The settings window.
    required property var app
    spacing: Theme.space
    Label {
        visible: speakers.available
        text: "Output"
        font.weight: Font.Bold
    }
    Sound {
        id: speakers
        width: parent.width
        devices: true
    }
    Label {
        visible: microphone.available
        topPadding: 2 * Theme.space
        text: "Microphone"
        font.weight: Font.Bold
    }
    Sound {
        id: microphone
        width: parent.width
        input: true
        devices: true
    }
    Label {
        visible: !speakers.available
        text: "No sound system is answering."
        color: Theme.muted
    }
}
