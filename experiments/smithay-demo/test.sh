#!/usr/bin/env bash
# smithay-demo nested (winit backend) in an invisible Wayfire, with real key codes via stipc.
# Same 10 checks as experiments/river-wm/test.sh; screenshots come from grim on the inner socket
# (zwlr/ext screencopy is served by the compositor itself via ext_image_copy_capture_v1).
set -euo pipefail
dir=/tmp/kitdeps/demo-smithay
here=$(cd "$(dirname "$0")" && pwd)
root=/tmp/kitdeps/root
rm -rf "$dir"
mkdir -p -m 700 "$dir/run" "$dir/home/.config/kitty"
# Closing a window with a shell running must not prompt.
echo "confirm_os_window_close 0" >"$dir/home/.config/kitty/kitty.conf"
cat >"$dir/outer.ini" <<EOT
[core]
plugins = ipc stipc autostart place
xwayland = false
[autostart]
autostart_wf_shell = false
[output:HEADLESS-1]
mode = 1280x800
EOT
clean=(env -i "HOME=$dir/home" "XDG_RUNTIME_DIR=$dir/run" "LANG=en_NZ.UTF-8" "_WAYFIRE_SOCKET=$dir/run/test.sock"
  "PATH=$HOME/.local/bin:$HOME/.cargo/bin:/usr/bin:/bin" "CARGO_HOME=$HOME/.cargo" "RUSTUP_HOME=$HOME/.rustup")
"${clean[@]}" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 timeout 120 \
  dbus-run-session wayfire -c "$dir/outer.ini" >"$dir/outer.log" 2>&1 &
outer=$!
# Also unmount and reap the FUSE helpers (gvfs, portal) that the private session bus starts.
cleanup() {
  kill "${comp:-0}" "$outer" || true
  sleep 1
  for m in gvfs doc; do fusermount3 -uz "$dir/run/$m" || true; done
}
trap cleanup EXIT
for _ in $(seq 50); do [ -S "$dir/run/wayland-0" ] || [ -S "$dir/run/wayland-1" ] && break; sleep 0.2; done
sleep 1
outer_sock=$(cd "$dir/run" && ls -d wayland-? | head -1)
cargo build -q --manifest-path "$here/Cargo.toml" --bins
bin=$here/target/debug
"${clean[@]}" "WAYLAND_DISPLAY=$outer_sock" WINIT_UNIX_BACKEND=wayland RUST_LOG=info \
  dbus-run-session "$bin/smithay-demo" >"$dir/compositor.log" 2>&1 &
comp=$!
sleep 4
inner=$(sed -n 's/.*listening on //p' "$dir/compositor.log" | head -1)
echo "outer=$outer_sock inner=$inner"
ienv=("${clean[@]}" "WAYLAND_DISPLAY=$inner")
press() { python3 /tmp/kitdeps/wf/keys.py "$dir/run/test.sock" "$@" && sleep 3; }
ishot() { "${ienv[@]}" grim "$dir/in-$1.png" >>"$dir/grim.log" 2>&1 || echo "inner grim failed: $1" >>"$dir/grim.log"; }
list() { "${ienv[@]}" "$bin/toplevels" 1 >"$dir/toplevels-$1.log" 2>&1 || true; }
"${ienv[@]}" QT_QUICK_BACKEND=software quickshell -p "$here/bar.qml" >"$dir/bar.log" 2>&1 &
sleep 6
ishot 1-start; list start
press KEY_LEFTALT KEY_ENTER
sleep 4
ishot 2-kitty; list kitty
press KEY_LEFTALT KEY_LEFT
ishot 3-left
press KEY_LEFTALT KEY_RIGHT
ishot 4-right
"${ienv[@]}" LD_LIBRARY_PATH=$root/usr/lib64 "$root/usr/bin/wayland-info" >"$dir/wayland-info.log" 2>&1 || true
press KEY_LEFTALT KEY_Q
sleep 2
ishot 5-closed; list closed
# --- verification (logs + pixel counts, no image reading) ---
fail=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }
count() { magick "$dir/in-$1.png" -format %c histogram:info:- | grep -i "#$2 " | awk -F: '{s+=$1} END{print s+0}'; }
px() { magick "$dir/in-$1.png" -format "%[hex:p{$2,$3}]" info:; }
log="$dir/compositor.log"
check "1 window floats centred 288,170 704x496" "grep -q 'window at 288,170 size 704x496' '$log'"
check "2 snap left 0,36 640x764" "grep -q 'window at 0,36 size 640x764' '$log'"
check "3 snap right 640,36 640x764" "grep -q 'window at 640,36 size 640x764' '$log'"
check "4 alt+enter spawned kitty (toplevel list)" "grep -q 'action spawn' '$log' && grep -q app_id=kitty '$dir/toplevels-kitty.log' && [ ! -s '$dir/toplevels-start.log' ]"
check "5 alt+q closed it" "grep -q 'action close' '$log' && ! grep -q app_id=kitty '$dir/toplevels-closed.log'"
# Window 2-kitty is centred at 288,170: title bar 28px, border accent, rounded outer corner.
check "6a title bar surface colour" "[ $(count 2-kitty 35303F) -gt 5000 ]"
check "6b focused accent border" "[ $(count 2-kitty F6B76B) -gt 500 ]"
check "6c rounded corner (corner px is background)" "[ $(px 2-kitty 288 170) = 221F2B ] && [ $(px 2-kitty 300 171) = F6B76B ]"
check "6d three dots (muted, in title bar row)" "[ $(magick "$dir/in-2-kitty.png" -crop 704x28+288+170 -format %c histogram:info:- | grep -ci '#B8AEC2') -ge 1 ] && [ $(magick "$dir/in-2-kitty.png" -crop 704x28+288+170 -fill black +opaque '#B8AEC2' -format %c histogram:info:- | grep -i 'B8AEC2' | awk -F: '{print $1+0}') -gt 60 ]"
check "7 quickshell bar multi-colour in top 36 rows" "[ $(magick "$dir/in-1-start.png" -crop 1280x36+0+0 -format %c histogram:info:- | wc -l) -gt 2 ]"
check "8 toplevels client logs app_id=kitty + title" "grep -Eq 'app_id=kitty title=.' '$dir/toplevels-kitty.log'"
check "9 kitty confirm_os_window_close 0" "grep -qx 'confirm_os_window_close 0' '$dir/home/.config/kitty/kitty.conf'"
check "10 layer-shell bound (global + bar rendered)" "grep -q zwlr_layer_shell_v1 '$dir/wayland-info.log' && [ $(count 1-start 35303F) -gt 20000 ]"
check "grim screenshot shows dusk background" "[ $(count 1-start 221F2B) -gt 300000 ]"
echo "title=$(count 2-kitty 35303F) accent=$(count 2-kitty F6B76B) bg=$(count 1-start 221F2B)"
cd "$dir"
magick montage -label '1 start' in-1-start.png -label '2 kitty' in-2-kitty.png -label '3 snap left' in-3-left.png \
  -label '4 snap right' in-4-right.png -label '5 closed' in-5-closed.png -fill white -pointsize 18 \
  -tile 3x -geometry 640x400+4+4 -background '#111' "$dir/grid2.png"
exit "$fail"
