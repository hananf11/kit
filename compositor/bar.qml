// Stand-in for Kit's bar: a 36px layer-shell panel in surface colour with an accent pill and text.
import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
  anchors { top: true; left: true; right: true }
  implicitHeight: 36
  color: "#35303f"
  Rectangle { x: 10; y: 8; width: 60; height: 20; radius: 10; color: "#f6b76b" }
  Text { anchors.centerIn: parent; text: "kit"; color: "#f2e9e1"; font.pixelSize: 16 }
}
