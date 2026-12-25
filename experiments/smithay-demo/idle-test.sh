#!/usr/bin/env bash
# Auto-lock checks in an invisible wayfire. Needs the same /tmp/kitdeps key tools as test.sh.
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd)
dir=/tmp/kitdeps/idle-test
rm -rf "$dir"
rm -f "$repo/target/try/smithay/compositor.log"
mkdir -p "$dir/run" "$dir/home"
chmod 700 "$dir/run"
printf '[core]\nplugins = ipc stipc autostart place\nxwayland = false\n[autostart]\nautostart_wf_shell = false\n[output:HEADLESS-1]\nmode = 1280x800\n' >"$dir/outer.ini"
clean=(env -i "HOME=$dir/home" "XDG_RUNTIME_DIR=$dir/run" LANG=C.UTF-8 "PATH=$HOME/.cargo/bin:/usr/bin:/bin"
  "CARGO_HOME=$HOME/.cargo" "RUSTUP_HOME=$HOME/.rustup" DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent)
"${clean[@]}" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 timeout 200 wayfire -c "$dir/outer.ini" >"$dir/outer.log" 2>&1 &
outer=$!
demo=""
trap 'kill $demo "$outer" 2>/dev/null || true' EXIT
for _ in $(seq 50); do [ -S "$dir/run/wayland-1" ] && break; sleep 0.2; done
(cd "$repo" && "${clean[@]}" WAYLAND_DISPLAY=wayland-1 KIT_IDLE_LOCK_SECS=12 timeout 180 scripts/try smithay) >"$dir/try.log" 2>&1 &
demo=$!
log=$repo/target/try/smithay/compositor.log
ipc=$dir/run/wayfire-wayland-1-.socket
fail=0
check() { if eval "$2"; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }
count() { grep -ac "$1" "$log" || true; }
typ() { python3 /tmp/kitdeps/wf/type.py "$ipc" 150 "$@"; }
unlock() { typ KEY_ESC KEY_P KEY_A KEY_S KEY_S KEY_W KEY_O KEY_R KEY_D KEY_ENTER; sleep 4; }
sleep 8
grep -aq "listening on" "$log" || { echo "FAIL the demo did not start"; cat "$dir/try.log"; exit 1; }
for _ in 1 2 3 4 5 6; do typ KEY_A; sleep 3; done
check "I1 input keeps it unlocked past the limit" "[ $(count 'session locked') = 0 ]"
sleep 18
check "I2 locks by itself when idle" "[ $(count 'session locked') = 1 ]"
pkill -KILL -f "quickshell -p $dir/run/kit-lock" || echo "no lock screen to kill"
sleep 8
check "I3 a killed lock screen is replaced and the session never unlocks" "[ $(count 'session locked') = 2 ] && [ $(count 'session unlocked') = 0 ]"
unlock
check "I4 the new lock screen unlocks" "[ $(count 'session unlocked') = 1 ]"
# An app that asks to stay awake.
printf 'import Quickshell\nimport Quickshell.Wayland\nShellRoot {\n  PanelWindow {\n    id: w\n    implicitWidth: 10\n    implicitHeight: 10\n    IdleInhibitor { window: w; enabled: true }\n  }\n}\n' >"$dir/awake.qml"
inner=$(sed -n 's/.*listening on //p' "$log" | head -1)
"${clean[@]}" "WAYLAND_DISPLAY=$inner" QT_QUICK_BACKEND=software quickshell -p "$dir/awake.qml" >"$dir/awake.log" 2>&1 &
awake=$!
sleep 22
check "I5 no lock while an app asks to stay awake" "[ $(count 'session locked') = 2 ] && [ $(count 'idle inhibited') -ge 1 ]"
kill "$awake"
sleep 18
check "I6 locks again once that app is gone" "[ $(count 'session locked') = 3 ]"
exit "$fail"
