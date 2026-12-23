// Stand-in for Kit's bar: a 36px layer-shell panel in surface colour.
import Quickshell
import Quickshell.Wayland

PanelWindow {
  anchors { top: true; left: true; right: true }
  implicitHeight: 36
  color: "#35303f"
}
