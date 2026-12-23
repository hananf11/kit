#!/usr/bin/env bash
# smithay-demo nested (winit backend) in an invisible Wayfire, with real key codes via stipc.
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
cargo build -q --manifest-path "$here/Cargo.toml"
"${clean[@]}" "WAYLAND_DISPLAY=$outer_sock" WINIT_UNIX_BACKEND=wayland RUST_LOG=info \
  dbus-run-session "$here/target/debug/smithay-demo" >"$dir/compositor.log" 2>&1 &
comp=$!
sleep 4
inner=$(sed -n 's/.*listening on //p' "$dir/compositor.log" | head -1)
echo "outer=$outer_sock inner=$inner"
ienv=("${clean[@]}" "WAYLAND_DISPLAY=$inner")
press() { python3 /tmp/kitdeps/wf/keys.py "$dir/run/test.sock" "$@" && sleep 3; }
# The compositor has no screencopy, so screenshot the outer Wayfire, which shows its window.
ishot() { "${clean[@]}" "WAYLAND_DISPLAY=$outer_sock" grim "$dir/$1.png" 2>>"$dir/grim.log"; }
ishot 1-start
"${ienv[@]}" QT_QUICK_BACKEND=software quickshell -p "$here/bar.qml" >"$dir/bar.log" 2>&1 &
sleep 5
ishot 2-bar
press KEY_LEFTALT KEY_ENTER
sleep 4
ishot 3-kitty
press KEY_LEFTALT KEY_LEFT
ishot 4-left
press KEY_LEFTALT KEY_RIGHT
ishot 5-right
"${ienv[@]}" LD_LIBRARY_PATH=$root/usr/lib64 "$root/usr/bin/wayland-info" >"$dir/wayland-info.log" 2>&1 || true
press KEY_LEFTALT KEY_Q
sleep 4
ishot 6-closed
"${ienv[@]}" swaylock -c 000000 -f >"$dir/swaylock.log" 2>&1 || true
sleep 3
ishot 7-locked
pkill -x swaylock || true
# --- verification (logs + pixel counts) ---
fail=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }
count() { magick "$dir/$1.png" -format %c histogram:info:- | grep -i "#$2 " | awk -F: '{s+=$1} END{print s+0}'; }
check "background dusk at start" "[ $(count 1-start 221F2B) -gt 500000 ]"
check "bar colour present" "[ $(count 2-bar 35303F) -gt 20000 ]"
check "kitty opened" "grep -q 'action spawn' '$dir/compositor.log'"
check "accent border" "[ $(count 3-kitty F6B76B) -gt 500 ]"
check "title bar colour" "[ $(count 3-kitty 35303F) -gt 5000 ]"
check "snap left" "grep -q 'snap-left' '$dir/compositor.log'"
check "snap right" "grep -q 'snap-right' '$dir/compositor.log'"
check "close" "grep -q 'action close' '$dir/compositor.log'"
check "layer-shell global" "grep -q zwlr_layer_shell_v1 '$dir/wayland-info.log'"
check "foreign-toplevel-list global" "grep -q ext_foreign_toplevel_list_v1 '$dir/wayland-info.log'"
check "session-lock global" "grep -q ext_session_lock_manager_v1 '$dir/wayland-info.log'"
check "alt+q closed kitty (surface destroyed)" "grep -q 'toplevel destroyed' '$dir/compositor.log'"
check "swaylock locked" "grep -q 'session locked' '$dir/compositor.log'"
for f in 1-start 2-bar 3-kitty 4-left 5-right 6-closed 7-locked; do echo "$f: $(count $f 221F2B) bg, $(count $f 35303F) surface, $(count $f F6B76B) accent"; done
magick montage "$dir"/[1-7]-*.png -tile 3x -geometry 640x400+4+4 -background '#111' "$dir/grid.png"
exit "$fail"
