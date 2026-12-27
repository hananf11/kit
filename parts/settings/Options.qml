pragma ComponentBehavior: Bound
import QtQuick
import "../theme"

// One compositor input setting as a row of choices.
Column {
    id: options
    required property var app
    required property string label
    required property string key
    // [{ text, value }]
    required property var choices
    spacing: Theme.space

    Label {
        text: options.label
    }
    Flow {
        width: options.width
        spacing: Theme.space
        Repeater {
            model: options.choices
            Choice {
                required property var modelData
                busy: options.app.busy
                text: modelData.text
                selected: String(options.app.input[options.key]) === modelData.value
                onPicked: options.app.run(["input", options.key, modelData.value], options.label.toLowerCase())
            }
        }
    }
}
