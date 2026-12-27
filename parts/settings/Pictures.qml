import QtQuick
import "../theme"

// Every picture for a file setting, as a grid to choose from.
Item {
    id: page
    // The settings window this belongs to.
    required property var app
    focus: visible
    Keys.onEscapePressed: page.app.picking = null

    Row {
        id: heading
        spacing: 2 * Theme.space
        Choice {
            text: "\u2190 Back"
            onPicked: page.app.picking = null
        }
        Text {
        color: Theme.text
            height: 2 * Theme.space + implicitHeight
            verticalAlignment: Text.AlignVCenter
            text: page.app.picking ? page.app.picking.label : ""
            font.family: Theme.font
            font.pixelSize: Theme.fontSize * 1.4
            font.weight: Font.Bold
        }
    }

    Text {
        font.family: Theme.font
        anchors.right: parent.right
        anchors.verticalCenter: heading.verticalCenter
        visible: page.app.picking !== null && page.app.options[page.app.picking.part + " " + page.app.picking.key] === undefined
        text: "Preparing pictures\u2026 this is only slow the first time."
        color: Theme.muted
    }

    // A grid view only loads the pictures on screen.
    GridView {
        id: grid
        anchors.top: heading.bottom
        anchors.topMargin: 2 * Theme.space
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        readonly property int columns: Math.max(1, Math.floor(width / 190))
        cellWidth: width / columns
        cellHeight: cellWidth * 0.62 + Theme.fontSize * 2.2
        model: {
            const setting = page.app.picking;
            if (!setting)
                return [];
            const own = {
                name: "Default",
                path: setting["default-path"]
            };
            return [own].concat(page.app.options[setting.part + " " + setting.key] ?? []);
        }
        delegate: Item {
            id: cell
            required property var modelData
            required property int index
            width: grid.cellWidth
            height: grid.cellHeight
            Thumbnail {
                id: picture
                width: parent.width - Theme.space
                height: grid.cellWidth * 0.62
                path: cell.modelData.thumbnail ?? cell.modelData.path
                selected: page.app.picking !== null && page.app.current(page.app.picking) === cell.modelData.path
                onPicked: {
                    const setting = page.app.picking;
                    const what = setting.label.toLowerCase();
                    page.app.run(cell.index === 0 ? ["reset", setting.part, setting.key] : ["set", setting.part, setting.key, cell.modelData.path], what);
                    page.app.picking = null;
                }
            }
            Text {
        font.family: Theme.font
                anchors.top: picture.bottom
                anchors.topMargin: 2
                width: picture.width
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
                color: Theme.muted
                // The file name without its folder, as words.
                text: cell.modelData.name.split("/").pop().replace(/[_-]+/g, " ")
            }
        }
    }
}
