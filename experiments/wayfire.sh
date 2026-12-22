# shellcheck shell=bash disable=SC2034,SC2154
# Floating windows with GNOME-like snapping and overview. Alt stands in for Super, which the outer
# desktop keeps.
compositor=(wayfire -c)

echo "Tap Alt: overview. Alt+arrows: snap, maximise, restore. Dragging to an edge also snaps."
echo "Alt+Enter terminal, Alt+B browser, Alt+D any app, Alt+E editor, Alt+F files, Alt+Q close, Alt+W switch"
echo "Alt+drag move, Alt+right-drag resize"

config() {
  cat <<EOF
[core]
plugins = animate autostart blur command decoration foreign-toplevel grid move place resize scale switcher wayfire-shell window-rules wm-actions xdg-activation
xwayland = false
preferred_decoration_mode = server
close_top_view = <alt> KEY_Q

[autostart]
autostart_wf_shell = false
kit = $start_shell

[command]
binding_terminal = <alt> KEY_ENTER
command_terminal = kitty -o background_opacity=0.85
# Its own profile: otherwise a running Helium opens the window on the outer desktop.
binding_browser = <alt> KEY_B
command_browser = helium --user-data-dir="$trial/helium" --ozone-platform=wayland --no-first-run
binding_apps = <alt> KEY_D
command_apps = fuzzel
binding_editor = <alt> KEY_E
command_editor = gnome-text-editor --standalone
binding_files = <alt> KEY_F
command_files = nautilus --new-window

[move]
activate = <alt> BTN_LEFT
enable_snap = true

[resize]
activate = <alt> BTN_RIGHT

[scale]
toggle = <alt> | <alt> KEY_S
include_minimized = true

[grid]
slot_l = <alt> KEY_LEFT
slot_r = <alt> KEY_RIGHT
slot_c = <alt> KEY_UP
restore = <alt> KEY_DOWN

[switcher]
next_view = <alt> KEY_W
prev_view = <alt> <shift> KEY_W

[place]
mode = cascade

[blur]
method = kawase
kawase_degrade = 3
kawase_iterations = 3
kawase_offset = 3.0
blur_by_default = app_id is "kit-bar" | app_id is "kitty"

[decoration]
title_height = 30
border_size = 2
active_color = \\#35303fff
inactive_color = \\#221f2bff
EOF
}
