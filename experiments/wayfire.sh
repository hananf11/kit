# shellcheck shell=bash disable=SC2034,SC2154
# Floating windows with GNOME-like snapping and overview. Alt stands in for Super, which the outer
# desktop keeps.
compositor=(wayfire -c)

echo "Tap Alt: overview. Alt+arrows: snap, maximise, restore. Dragging to an edge also snaps."
echo "Alt+Enter terminal, Alt+B browser, Alt+D any app, Alt+E editor, Alt+F files, Alt+Q close, Alt+W switch"
echo "Overview: type to filter windows by title. Alt+L lock (swaylock)"
echo "Alt+drag move, Alt+right-drag resize"

config() {
  cat <<EOF
[core]
plugins = animate autostart blur command decoration foreign-toplevel grid move place resize scale scale-title-filter session-lock switcher wayfire-shell window-rules wm-actions xdg-activation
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
binding_lock = <alt> KEY_L
command_lock = swaylock -f -c 221f2b --inside-color 35303f --ring-color f6b76b --key-hl-color f2e9e1 --text-color f2e9e1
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
spacing = 28
outer_margin = 40
inactive_alpha = 0.7
title_overlay = all
title_font_size = 14
title_position = bottom
bg_color = \\#221f2bff
text_color = \\#f2e9e1ff

[scale-title-filter]
bg_color = \\#35303fe6
text_color = \\#f2e9e1ff
font_size = 22

[animate]
open_animation = zoom
close_animation = zoom
duration = 220ms circle
zoom_duration = 220ms circle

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
title_height = 36
border_size = 1
font = sans-serif
font_color = \\#f2e9e1ff
button_order = minimize maximize close
active_color = \\#35303fff
inactive_color = \\#221f2bff
EOF
}
