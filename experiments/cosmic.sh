# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# COSMIC's compositor: floating by default, tiling on Alt+Y. Alt stands in for Super.
#
# cosmic-comp reads settings from a folder instead of taking a config file, so `config` writes that
# folder and prints the startup script.
#
# Never pass cosmic-comp a command to run: that is its kiosk mode, which turns every shortcut off.
# So the script below waits for the compositor's socket and then starts the shell itself.
cosmic=$trial/cosmic
start='before=$(ls "$XDG_RUNTIME_DIR")
cosmic-comp --no-xwayland &
for _ in $(seq 100); do
  socket=$(ls "$XDG_RUNTIME_DIR" | grep -x "wayland-[0-9]*" | grep -vxF "$before" | head -1)
  [ -n "$socket" ] && break
  sleep 0.1
done
[ -n "$socket" ] || { echo "cosmic-comp did not start"; exit 1; }
WAYLAND_DISPLAY=$socket sh "$1" &
wait %1'
# Its X11 window mode: on GNOME the Wayland one gets a bare fallback frame.
compositor=(env "XDG_CONFIG_HOME=$cosmic/config" "XDG_STATE_HOME=$cosmic/state"
  "DISPLAY=$outer_display" sh -c "$start" sh)

echo "Tap Alt: overview. Alt+arrows: move and snap. Alt+M maximise. Alt+Y tiling on/off."
echo "Alt+Enter terminal, Alt+B browser, Alt+D launcher, Alt+E editor, Alt+F files, Alt+Q close, Alt+Tab switch"

config() {
  local shortcuts=$cosmic/config/cosmic/com.system76.CosmicSettings.Shortcuts/v1
  # Apps get your own settings back, not the experiment's.
  local app="env -u XDG_CONFIG_HOME -u XDG_STATE_HOME"
  mkdir -p "$shortcuts" "$cosmic/state"
  cat >"$shortcuts/custom" <<EOF
{
    (modifiers: [Alt]): System(WorkspaceOverview),
    (modifiers: [Alt], key: "Left"): Move(Left),
    (modifiers: [Alt], key: "Right"): Move(Right),
    (modifiers: [Alt], key: "Up"): Move(Up),
    (modifiers: [Alt], key: "Down"): Move(Down),
    (modifiers: [Alt], key: "m"): Maximize,
    (modifiers: [Alt], key: "y"): ToggleTiling,
    (modifiers: [Alt], key: "q"): Close,
    (modifiers: [Alt], key: "d"): System(Launcher),
    (modifiers: [Alt], key: "Return"): Spawn("$app kitty -o background_opacity=0.85"),
    (modifiers: [Alt], key: "b"): Spawn("$app helium --user-data-dir=$trial/helium --ozone-platform=wayland --no-first-run"),
    (modifiers: [Alt], key: "e"): Spawn("$app gnome-text-editor --standalone"),
    (modifiers: [Alt], key: "f"): Spawn("$app nautilus --new-window"),
}
EOF
  cat <<EOF
# The overview and launcher stay running; their shortcuts wake them.
cosmic-workspaces &
cosmic-launcher &
exec "$start_shell"
EOF
}
