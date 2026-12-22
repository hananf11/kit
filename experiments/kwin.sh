# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# KDE's window manager, KWin: floating windows, snapping and overview built in. Alt stands in for
# Super. It reads settings from a folder, so `config` writes that folder and prints the script that
# KWin runs once it is ready.
kwin=$trial/kwin
# Its X11 window mode if there is one, and its own socket name so the outer desktop's is left alone.
start='chmod +x "$3"
if [ -n "$2" ]; then set -- "$1" --x11-display "$2" "$3"; else set -- "$1" "$3"; fi
config=$1
shift
exec env "XDG_CONFIG_HOME=$config/config" "XDG_DATA_HOME=$config/data" "XDG_CACHE_HOME=$config/cache" \
  kwin_wayland --no-lockscreen --socket "kit-kwin-$$" --width 1600 --height 1000 "$@"'
compositor=(sh -c "$start" sh "$kwin" "$outer_display")

echo "Alt+W: overview. Alt+arrows: snap. Alt+M maximise. Alt+Q close. Alt+Tab switch."
echo "Alt+Enter terminal, Alt+B browser, Alt+E editor, Alt+F files"

# A shortcut that starts a program needs a desktop file to point at.
launcher() {
  local name=$1 key=$2
  shift 2
  printf '[Desktop Entry]\nType=Application\nName=%s\nNoDisplay=true\nExec=env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME %s\n' \
    "$name" "$*" >"$kwin/data/applications/kit-$name.desktop"
  printf '[services][kit-%s.desktop]\n_launch=%s\n\n' "$name" "$key" >>"$kwin/config/kglobalshortcutsrc"
}

config() {
  mkdir -p "$kwin/config" "$kwin/data/applications" "$kwin/cache"
  cat >"$kwin/config/kglobalshortcutsrc" <<EOF
[kwin]
Overview=Alt+W,none,Toggle Overview
Window Close=Alt+Q,none,Close Window
Window Maximize=Alt+M,none,Maximize Window
Window Quick Tile Bottom=Alt+Down,none,Quick Tile Window to the Bottom
Window Quick Tile Left=Alt+Left,none,Quick Tile Window to the Left
Window Quick Tile Right=Alt+Right,none,Quick Tile Window to the Right
Window Quick Tile Top=Alt+Up,none,Quick Tile Window to the Top

EOF
  launcher terminal Alt+Return kitty -o background_opacity=0.85
  # Its own profile: otherwise a running Helium opens the window on the outer desktop.
  launcher browser Alt+B helium "--user-data-dir=$trial/helium" --ozone-platform=wayland --no-first-run
  launcher editor Alt+E gnome-text-editor --standalone
  launcher files Alt+F nautilus --new-window
  printf '#!/bin/sh\nexec "%s"\n' "$start_shell"
}
