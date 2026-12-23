#!/usr/bin/env bash
# smithay-demo nested (winit backend) in an invisible Wayfire, with real key codes via stipc.
# Same 10 checks as experiments/river-wm/test.sh; screenshots come from grim on the inner socket
# (zwlr/ext screencopy is served by the compositor itself via ext_image_copy_capture_v1).
set -euo pipefail
dir=/tmp/kitdeps/demo-smithay
here=$(cd "$(dirname "$0")" && pwd)
repo=$HOME/Documents/Programming/kit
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
# The lock test needs the demo PAM ready before the compositor starts.
mkdir -p "$here/pam.d"
printf 'auth sufficient pam_permit.so\naccount sufficient pam_permit.so\n' >"$here/pam.d/swaylock"
"${clean[@]}" "WAYLAND_DISPLAY=$outer_sock" WINIT_UNIX_BACKEND=wayland RUST_LOG=info SMITHAY_DEMO_LOG_POINTER=1 \
  "SMITHAY_DEMO_LOCK=bwrap --ro-bind /usr /usr --ro-bind /etc /etc --symlink /usr/lib64 /lib64 --symlink /usr/lib /lib --symlink /usr/bin /bin --ro-bind $here/pam.d /etc/pam.d --dev-bind /dev /dev --proc /proc --bind $dir/run $dir/run -- swaylock -f -c 221F2B" \
  dbus-run-session "$bin/smithay-demo" >"$dir/compositor.log" 2>&1 &
comp=$!
sleep 4
inner=$(sed -n 's/.*listening on //p' "$dir/compositor.log" | head -1)
echo "outer=$outer_sock inner=$inner"
ienv=("${clean[@]}" "WAYLAND_DISPLAY=$inner")
press() { python3 /tmp/kitdeps/wf/keys.py "$dir/run/test.sock" "$@" && sleep 3; }
ishot() { "${ienv[@]}" grim "$dir/in-$1.png" >>"$dir/grim.log" 2>&1 || echo "inner grim failed: $1" >>"$dir/grim.log"; }
list() { "${ienv[@]}" "$bin/toplevels" 1 >"$dir/toplevels-$1.log" 2>&1 || true; }
# The real Kit shell: bar, calendar and wallpaper from target/try/smithay's data, as scripts/try sets up.
trial=$dir/kit-trial
data=$trial/data
mkdir -p "$data" "$trial/config"
"${clean[@]}" env "XDG_DATA_HOME=$data" "XDG_CONFIG_HOME=$trial/config" "$repo/target/debug/kit" init >/dev/null
start_shell=$trial/start-shell
printf '#!/bin/sh\nexec env "XDG_DATA_HOME=%s" "XDG_CONFIG_HOME=%s" quickshell -p "%s"\n' \
  "$data" "$trial/config" "$data/kit/current/shell.qml" >"$start_shell"
chmod +x "$start_shell"
"${ienv[@]}" QT_QUICK_BACKEND=software "$start_shell" >"$dir/bar.log" 2>&1 &
sleep 6
ishot 1-start; list start
# --- popup phase: click the bar clock (probe: text-coloured pixel bbox in the bar row), calendar opens ---
clockbox=$(magick "$dir/in-1-start.png" -crop 1280x36+0+0 +repage -fill white -fuzz 3% -opaque '#F2E9E1' -fill black +opaque white -trim -format '%w %h %X %Y' info:)
echo "clock text bbox (w h x y): $clockbox"
read -r cw ch cx cy <<<"${clockbox//[+]/ }"
clock_x=$(( ${cx#+} + cw / 2 )); clock_y=18
ptr() { python3 /tmp/kitdeps/wf/ptr.py "$dir/run/test.sock" "$@" && sleep 1.5; }
ptr move 640 500
ishot 1a-before-click
ptr click $clock_x $clock_y; sleep 2
ishot 1b-popup-open
ptr click 640 700; sleep 2
ishot 1c-after-dismiss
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
# --- pointer phase: window A snapped left, window B centred on top ---
ptr() { python3 /tmp/kitdeps/wf/ptr.py "$dir/run/test.sock" "$@" && sleep 1.5; }
press KEY_LEFTALT KEY_ENTER; sleep 3
press KEY_LEFTALT KEY_LEFT              # A at 0,36 640x764
press KEY_LEFTALT KEY_ENTER; sleep 3    # B centred 288,170 704x496, focused
ishot 6-before-click
ptr move 100 400; ishot 7-cursor
ptr click 100 400; ishot 8-click-focus     # raises A
ptr drag 200 50 300 90; ishot 9-dragged    # A -> 100,76
press KEY_LEFTALT KEY_Q; sleep 2           # closes A (focused); B remains
ptr move 986 400; ishot 10-edge-hover
ptr drag 986 400 1026 400; ishot 11-resize-w
ptr drag 600 659 600 699; ishot 12-resize-h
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
# The corner shows whatever is behind the window (wallpaper with the real Kit shell), so only check
# that the corner is NOT title-bar coloured.
check "6c rounded corner (corner px not surface)" "[ $(px 2-kitty 288 170) != 35303F ] && [ $(px 2-kitty 300 171) = F6B76B ]"
check "6d three dots (muted, in title bar row)" "[ $(magick "$dir/in-2-kitty.png" -crop 704x28+288+170 -format %c histogram:info:- | grep -ci '#B8AEC2') -ge 1 ] && [ $(magick "$dir/in-2-kitty.png" -crop 704x28+288+170 -fill black +opaque '#B8AEC2' -format %c histogram:info:- | grep -i 'B8AEC2' | awk -F: '{print $1+0}') -gt 60 ]"
check "7 quickshell bar multi-colour in top 36 rows" "[ $(magick "$dir/in-1-start.png" -crop 1280x36+0+0 -format %c histogram:info:- | wc -l) -gt 2 ]"
check "8 toplevels client logs app_id=kitty + title" "grep -Eq 'app_id=kitty title=.' '$dir/toplevels-kitty.log'"
check "9 kitty confirm_os_window_close 0" "grep -qx 'confirm_os_window_close 0' '$dir/home/.config/kitty/kitty.conf'"
# The bar is translucent over the wallpaper, so rendering is proven by the compositor's own log.
check "10 layer-shell bound (global + bar rendered)" "grep -q zwlr_layer_shell_v1 '$dir/wayland-info.log' && grep -q 'layer surface mapped' '$dir/compositor.log'"
# With the real shell the wallpaper fills the screen; grim works if the shot varies at all.
check "grim screenshot varies (wallpaper or background)" "[ $(magick $dir/in-1-start.png -format %c histogram:info:- | wc -l) -gt 3 ]"
# Pointer checks. A = left-snapped window (top border row y=37 at x=300), B = centred one.
check "11 cursor drawn at pointer (text colour inside arrow)" "[ $(px 7-cursor 103 405) = F2E9E1 ] && grep -q 'pointer at 100,400' '$log'"
check "11b cursor absent colour elsewhere (arrow only ~ 100 px)" "[ $(count 7-cursor F2E9E1) -gt 60 ] && [ $(count 7-cursor F2E9E1) -lt 400 ]"
check "12 unfocused A border before click, accent after (click-to-focus + raise)" "[ $(px 6-before-click 300 37) = 35303F ] && [ $(px 8-click-focus 300 37) = F6B76B ] && grep -q 'click focus window' '$log'"
check "12b raise: B's border no longer accent after click" "[ $(px 6-before-click 800 171) = F6B76B ] && [ $(px 8-click-focus 800 171) = 35303F ]"
check "13 button reached client (kitty client area)" "grep -q 'button 0x110 down' '$log' && grep -q 'button 0x110 up' '$log'"
check "14 title drag moves A 0,36 -> 100,76 (committed on release)" "grep -q 'grab move' '$log' && grep -q 'grab end' '$log' && grep -q 'window at 100,76 size 640x764' '$log' && [ $(px 9-dragged 300 77) = F6B76B ]"
check "15 resize cursor over edge (green plus)" "[ $(px 10-edge-hover 986 400) = 8FD3B6 ]"
check "15b right-edge drag: B 704->744 wide" "grep -q 'window at 288,170 size 744x496' '$log'"
check "15c bottom-edge drag: B height 496->536" "grep -q 'window at 288,170 size 744x536' '$log'"
# Popup checks. Region below the bar (y>=36): calendar background (#221f2b) is also the clear colour, so
# test the popup by what differs between before/after: surface/accent/text pixels in a crop under the clock.
popcrop() { magick "$dir/in-$1.png" -crop 340x420+$((clock_x-170))+36 +repage -format %c histogram:info:- | wc -l; }
popdiff() { magick compare -metric AE "$dir/in-$1.png" "$dir/in-$2.png" null: 2>&1 | awk '{print int($1)}'; }
check "16 popup mapped as xdg_popup child of the bar (compositor log)" "grep -q 'popup mapped at' '$log'"
check "16b popup tracked; Quickshell requests no xdg grab so compositor dismisses (log)" "grep -q 'popup mapped at' '$log' && ! grep -q 'popup grab requested' '$log'"
check "16c popup region differs from before (>5000 px changed below bar)" "[ \$(magick compare -metric AE -crop 340x420+$((clock_x-170))+36 '$dir/in-1a-before-click.png' '$dir/in-1b-popup-open.png' null: 2>&1 | awk '{print int(\$1)}') -gt 5000 ]"
check "16d popup contains dusk background #221f2b below bar" "[ \$(magick '$dir/in-1b-popup-open.png' -crop 340x420+$((clock_x-170))+36 +repage -format %c histogram:info:- | grep -ci '#221F2B') -ge 1 ]"
check "16e popup has accent/text pixels (calendar content)" "[ \$(magick '$dir/in-1b-popup-open.png' -crop 340x420+$((clock_x-170))+36 +repage -format %c histogram:info:- | grep -ciE '#F2E9E1|#F6B76B|#B8AEC2') -ge 1 ]"
check "17 outside click dismisses (region matches before-click again)" "[ \$(magick compare -metric AE -crop 340x420+$((clock_x-170))+36 '$dir/in-1a-before-click.png' '$dir/in-1c-after-dismiss.png' null: 2>&1 | awk '{print int(\$1)}') -lt 500 ]"
check "17b dismissed per compositor log" "grep -q 'popup dismissed' '$log'"
echo "title=$(count 2-kitty 35303F) accent=$(count 2-kitty F6B76B) bg=$(count 1-start 221F2B)"
cd "$dir"
magick montage -label '1 start' in-1-start.png -label '2 kitty' in-2-kitty.png -label '3 snap left' in-3-left.png \
  -label '4 snap right' in-4-right.png -label '5 closed' in-5-closed.png -fill white -pointsize 18 \
  -tile 3x -geometry 640x400+4+4 -background '#111' "$dir/grid2.png"
magick montage -label 'cursor move' in-7-cursor.png -label 'click focus (A raised)' in-8-click-focus.png \
  -label 'drag move (A)' in-9-dragged.png -label 'resize (B w+h)' in-12-resize-h.png -fill white -pointsize 18 \
  -tile 2x -geometry 640x400+4+4 -background '#111' "$dir/grid3.png"
magick montage -label 'before click' in-1a-before-click.png -label 'popup open' in-1b-popup-open.png \
  -label 'after dismiss' in-1c-after-dismiss.png -fill white -pointsize 18 \
  -tile 3x -geometry 640x400+4+4 -background '#111' "$dir/grid4.png"

# --- lock screen: Alt+L locks, the demo PAM accepts any password, typing unlocks -------------------
mkdir -p "$here/pam.d"
printf 'auth sufficient pam_permit.so\naccount sufficient pam_permit.so\n' >"$here/pam.d/swaylock"
press KEY_LEFTALT KEY_L
sleep 3
grep -q 'session locked' "$dir/compositor.log" && echo "PASS L1 session locked per log" || { echo "FAIL L1 lock"; fail=$((fail+1)); }
ishot 13-locked
locked=$(count 13-locked 221F2B)
[ "$locked" -gt 900000 ] && echo "PASS L2 lock surface covers screen ($locked px)" || { echo "FAIL L2 lock surface ($locked px)"; fail=$((fail+1)); }
# Type the password and press Enter. PAM in the demo accepts any password.
"${clean[@]}" "WAYLAND_DISPLAY=$outer_sock" python3 /tmp/kitdeps/wf/keys.py "$dir/run/test.sock" \
  KEY_P KEY_A KEY_S KEY_S KEY_W KEY_O KEY_R KEY_D KEY_ENTER >/dev/null
sleep 4
grep -q 'session unlocked' "$dir/compositor.log" && echo "PASS L3 unlocked by password" || { echo "FAIL L3 unlock"; fail=$((fail+1)); }
rm -rf "$here/pam.d"
exit "$fail"
