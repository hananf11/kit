pragma ComponentBehavior: Bound
import QtQuick
import "../theme"

// Layout and key repeat.
Column {
    id: view
    required property var app
    spacing: 2 * Theme.space

    Options {
        app: view.app
        width: view.width
        label: "Layout"
        key: "layout"
        choices: [["English (US)", "us"], ["English (UK)", "gb"], ["German", "de"], ["French", "fr"], ["Spanish", "es"], ["Italian", "it"]].map(c => ({ text: c[0], value: c[1] }))
    }
    Options {
        app: view.app
        width: view.width
        label: "Wait before a held key repeats"
        key: "repeat-delay"
        choices: [{ text: "Short", value: "200" }, { text: "Medium", value: "400" }, { text: "Long", value: "700" }]
    }
    Options {
        app: view.app
        width: view.width
        label: "Repeat speed"
        key: "repeat-rate"
        choices: [{ text: "Slow", value: "15" }, { text: "Medium", value: "25" }, { text: "Fast", value: "40" }]
    }
}
