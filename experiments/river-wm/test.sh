#!/usr/bin/env bash
# river + river-wm inside an invisible Wayfire, with real key codes.
set -euo pipefail
dir=/tmp/kitdeps/demo-river
repo=/home/hekf/Documents/Programming/kit
rm -rf "$dir"
mkdir -p -m 700 "$dir/run" "$dir/home"
cat >"$dir/outer.ini" <<EOT
[core]
plugins = ipc stipc autostart place
xwayland = false
[autostart]
autostart_wf_shell = false
[output:HEADLESS-1]
mode = 1920x1200
EOT
clean=(env -i "HOME=$dir/home" "XDG_RUNTIME_DIR=$dir/run" "LANG=en_NZ.UTF-8" "_WAYFIRE_SOCKET=$dir/run/test.sock"
  "PATH=$HOME/.local/bin:$HOME/.cargo/bin:/usr/bin:/bin" "CARGO_HOME=$HOME/.cargo" "RUSTUP_HOME=$HOME/.rustup")
"${clean[@]}" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 timeout 90 \
  dbus-run-session wayfire -c "$dir/outer.ini" >"$dir/outer.log" 2>&1 &
outer=$!
trap 'kill "$outer" || true; wait || true' EXIT
for _ in $(seq 50); do [ -S "$dir/run/wayland-1" ] || [ -S "$dir/run/wayland-0" ] && break; sleep 0.2; done
sleep 1
socket=$(cd "$dir/run" && ls -d wayland-? | head -1)
"${clean[@]}" "WAYLAND_DISPLAY=$socket" QT_QUICK_BACKEND=software timeout 70 \
  "$repo/scripts/try" river >"$dir/launcher.log" 2>&1 &
sleep 16
press() { python3 /tmp/kitdeps/wf/keys.py "$dir/run/test.sock" "$@" && sleep 3; }
shot() { "${clean[@]}" "WAYLAND_DISPLAY=$socket" grim "$dir/$1.png"; }
# Inner river's own display: its socket is in the same runtime dir.
inner=$(cd "$dir/run" && ls -d wayland-? | grep -v "^$socket\$" | head -1 || true)
echo "outer=$socket inner=${inner:-none}" >"$dir/sockets"
ishot() { "${clean[@]}" "WAYLAND_DISPLAY=$inner" grim "$dir/in-$1.png" >>"$dir/grim.log" 2>&1 || echo "inner grim failed: $1" >>"$dir/grim.log"; }
list() { "${clean[@]}" "WAYLAND_DISPLAY=$inner" "$repo/experiments/river-wm/target/debug/toplevels" 1 >"$dir/toplevels-$1.log" 2>&1 || true; }
shot 1-start; ishot 1-start; list start
press KEY_LEFTALT KEY_ENTER
sleep 3
shot 2-kitty; ishot 2-kitty; list kitty
press KEY_LEFTALT KEY_LEFT
shot 3-left; ishot 3-left
press KEY_LEFTALT KEY_RIGHT
shot 4-right; ishot 4-right
press KEY_LEFTALT KEY_Q
sleep 2
shot 5-closed; ishot 5-closed; list closed
cp "$repo/target/try/river/compositor.log" "$dir/inner.log"
cp "$repo/target/try/river/wm.log" "$dir/wm.log" || true
# --- verification (logs + pixel counts, no image reading) ---
fail=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }
count() { magick "$dir/in-$1.png" -format %c histogram:info:- | grep -i "#$2 " | awk -F: '{s+=$1} END{print s+0}'; }
check "wm started" "grep -q 'river-wm: started' '$dir/wm.log'"
check "window centred 288,170" "grep -q 'window at 288,170 size 704x444' '$dir/wm.log'"
check "snap left" "grep -q 'window at 2,66 size 636x652' '$dir/wm.log'"
check "snap right" "grep -q 'window at 642,66 size 636x652' '$dir/wm.log'"
check "alt+enter spawned kitty" "grep -q 'action spawn' '$dir/wm.log' && grep -q app_id=kitty '$dir/toplevels-kitty.log'"
check "alt+q closed it" "grep -q 'action close' '$dir/wm.log' && ! grep -q app_id=kitty '$dir/toplevels-closed.log'"
check "no toplevels at start" "[ ! -s '$dir/toplevels-start.log' ]"
check "titlebar surface colour present" "[ $(count 2-kitty 35303F) -gt 5000 ]"
check "accent border present" "[ $(count 2-kitty F6B76B) -gt 500 ]"
check "kit bar present (top rows not black/empty)" "[ $(magick "$dir/in-1-start.png" -crop 1280x36+0+0 -format %c histogram:info:- | wc -l) -gt 2 ]"
echo "title=$(count 2-kitty 35303F) accent=$(count 2-kitty F6B76B)"
# Montage of the inner river screen.
magick montage "$dir"/in-1-start.png "$dir"/in-2-kitty.png "$dir"/in-3-left.png "$dir"/in-4-right.png "$dir"/in-5-closed.png \
  -tile 3x -geometry 640x360+4+4 -background '#111' "$dir/grid.png"
exit "$fail"
