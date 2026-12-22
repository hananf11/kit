#!/usr/bin/env bash
# Real quickshell in a headless sway: preview rejects a broken draft, and `kit run` rolls back a
# broken part that reached the live shell. Needs sway, quickshell, grim, bubblewrap and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -q
kit=$PWD/target/debug/kit

tmp=$(mktemp -d)
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" || true; done
  wait || true
  rm -rf "$tmp"
}
trap cleanup EXIT

export HOME=$tmp/home XDG_DATA_HOME=$tmp/data XDG_CONFIG_HOME=$tmp/config XDG_RUNTIME_DIR=$tmp/run
mkdir -p "$HOME" && mkdir -m 700 "$XDG_RUNTIME_DIR"

fail() {
  echo "e2e: $1" >&2
  cat "$XDG_DATA_HOME"/kit/*.log "$tmp"/run.log >&2 || true
  exit 1
}

wait_for() {
  for _ in $(seq 100); do
    if "$@"; then return 0; fi
    sleep 0.2
  done
  return 1
}

"$kit" init
"$kit" fork calendar
"$kit" try calendar || fail "the built-in parts did not load"

# Open the popup and look for pure black in it: Qt's default text colour, unreadable on our background.
draft=$XDG_DATA_HOME/kit/drafts/calendar/main.qml
cp "$draft" "$tmp/calendar.qml"
sed -i 's/id: popup$/id: popup\n        Timer { running: true; interval: 200; onTriggered: popup.visible = true }/' "$draft"
"$kit" try calendar || fail "the calendar popup did not open"
python3 ci/check_popup.py "$XDG_DATA_HOME/kit/preview/screenshot.png" || fail "the calendar popup is unreadable"
cp "$tmp/calendar.qml" "$draft"
sed -i 's/color: Theme.text/nope: 1/' "$XDG_DATA_HOME/kit/drafts/calendar/main.qml"
if "$kit" apply calendar --yes; then fail "a broken draft was applied"; fi

# A picture that loads is accepted; a file that is not a picture is refused and changes nothing.
"$kit" wallpaper set "$PWD/parts/wallpaper/wallpaper.jpg" || fail "a good wallpaper was refused"
chosen=$(readlink "$XDG_DATA_HOME/kit/current")
echo "not a picture" >"$tmp/broken.png"
if "$kit" wallpaper set "$tmp/broken.png"; then fail "a broken wallpaper was accepted"; fi
[ "$(readlink "$XDG_DATA_HOME/kit/current")" = "$chosen" ] || fail "a refused wallpaper changed the shell"

: >"$tmp/sway.conf"
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
  sway -c "$tmp/sway.conf" >"$tmp/sway.log" 2>&1 &
pids+=($!)
wait_for test -S "$XDG_RUNTIME_DIR/wayland-1" || fail "sway did not start"
export WAYLAND_DISPLAY=wayland-1 QT_QUICK_BACKEND=software

"$kit" run >"$tmp/run.log" 2>&1 &
pids+=($!)
current() { readlink "$XDG_DATA_HOME/kit/current"; }
good=$(current)
sleep 8 # longer than the time a generation needs to count as working

sed -i 's/color: Theme.text/nope: 1/' "$XDG_DATA_HOME/kit/repo/parts/calendar/main.qml"
"$kit" resume
rolled_back() { grep -q "rolling back" "$tmp/run.log" && [ "$(current)" = "$good" ]; }
wait_for rolled_back || fail "the broken part was not rolled back"
echo "e2e: ok"
