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

# Apps follow the theme: GTK apps get ADW_DEBUG_COLOR_SCHEME and Chromium gets --force-dark-mode only
# when the theme background is dark (perceived luminance under 50%), else prefer-light and no flag.
dark_flag=()
scheme=prefer-light
is_dark() {
  local c
  c=$(sed -n 's/^var background = "#\([0-9a-fA-F]*\)";/\1/p' "$theme")
  [ $(((0x${c:0:2} * 299 + 0x${c:2:2} * 587 + 0x${c:4:2} * 114) / 1000)) -lt 128 ]
}

# A shortcut that starts a program needs a desktop file to point at.
launcher() {
  local name=$1 key=$2
  shift 2
  printf '[Desktop Entry]\nType=Application\nName=%s\nNoDisplay=true\nExec=env -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_CACHE_HOME ADW_DEBUG_COLOR_SCHEME=%s %s\n' \
    "$name" "$scheme" "$*" >"$kwin/data/applications/kit-$name.desktop"
  printf '[services][kit-%s.desktop]\n_launch=%s\n\n' "$name" "$key" >>"$kwin/config/kglobalshortcutsrc"
}

# A colour from the generated theme, as "#rrggbb" or as KDE's "r,g,b".
hex() { sed -n "s/^var $1 = \"\(#[0-9a-fA-F]*\)\";/\1/p" "$theme"; }
rgb() {
  local c
  c=$(hex "$1")
  printf '%d,%d,%d' "0x${c:1:2}" "0x${c:3:2}" "0x${c:5:2}"
}

# Window title bars, and the colours of KWin's own overview and switcher.
look() {
  local decoration=$kwin/data/kwin/decorations/kit set
  theme=$trial/data/kit/current/parts/theme/theme.js
  mkdir -p "$decoration"
  cp -r experiments/kwin/decoration/. "$decoration"
  cp "$theme" "$decoration/contents/ui/theme.js"
  cat >"$kwin/config/kwinrc" <<EOF
[org.kde.kdecoration2]
library=org.kde.kwin.aurorae
theme=kit
BorderSize=None
BorderSizeAuto=false
EOF
  for set in Window View Button Header Tooltip; do
    printf '[Colors:%s]\nBackgroundNormal=%s\nBackgroundAlternate=%s\nForegroundNormal=%s\nForegroundInactive=%s\nDecorationFocus=%s\nDecorationHover=%s\n\n' \
      "$set" "$(rgb background)" "$(rgb surface)" "$(rgb text)" "$(rgb muted)" "$(rgb accent)" "$(rgb accent)"
  done >"$kwin/config/kdeglobals"
  printf '[Colors:Selection]\nBackgroundNormal=%s\nForegroundNormal=%s\n' \
    "$(rgb accent)" "$(rgb background)" >>"$kwin/config/kdeglobals"
}

config() {
  # KWin caches the launchers below, so an old cache would keep running old commands.
  rm -rf "$kwin/cache"
  mkdir -p "$kwin/config" "$kwin/data/applications" "$kwin/cache"
  look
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
  theme=$trial/data/kit/current/parts/theme/theme.js
  if is_dark; then scheme=prefer-dark dark_flag=(--force-dark-mode); fi
  launcher terminal Alt+Return kitty -o background_opacity=0.92 -o "background=$(hex background)" \
    -o "foreground=$(hex text)" -o window_padding_width=10
  # Its own profile: otherwise a running Helium opens the window on the outer desktop.
  launcher browser Alt+B helium "--user-data-dir=$trial/helium" --ozone-platform=wayland --no-first-run "${dark_flag[@]}"
  launcher editor Alt+E gnome-text-editor --standalone
  launcher files Alt+F nautilus --new-window
  # DPI from the output size is nonsense when the output reports 0mm (nested), which crashes fuzzel.
  launcher launcher Alt+D fuzzel --dpi-aware=no
  printf '#!/bin/sh\nexec "%s"\n' "$start_shell"
}
