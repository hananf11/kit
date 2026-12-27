#!/usr/bin/env bash
# Real quickshell in a headless sway: preview rejects a broken draft, and `kit run` rolls back a
# broken part that reached the live shell. Needs sway, quickshell, grim, bubblewrap, python3 and ImageMagick.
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

# Qt's default text colour is pure black, unreadable on our background.
python3 ci/check_popup.py "$(KIT_BIN=$kit scripts/shot calendar)" || fail "the calendar popup is unreadable"

sed -i 's/color: Theme.text/nope: 1/' "$XDG_DATA_HOME/kit/drafts/calendar/main.qml"
if "$kit" apply calendar --yes; then fail "a broken draft was applied"; fi

# A picture that loads is accepted; a file that is not a picture is refused and changes nothing.
"$kit" set wallpaper picture "$PWD/parts/wallpaper/wallpaper.jpg" || fail "a good wallpaper was refused"
"$kit" set calendar week-numbers true || fail "a calendar setting was refused"
chosen=$(cat "$XDG_DATA_HOME/kit/live.json")
echo "not a picture" >"$tmp/broken.png"
if "$kit" set wallpaper picture "$tmp/broken.png"; then fail "a broken wallpaper was accepted"; fi
[ "$(cat "$XDG_DATA_HOME/kit/live.json")" = "$chosen" ] || fail "a refused wallpaper changed the shell"

# Colours picked from the wallpaper follow it when it changes.
"$kit" theme set wallpaper || fail "the wallpaper theme was refused"
before=$(cat "$XDG_DATA_HOME/kit/live.json" | grep -o '"theme":{[^}]*}')
magick -size 64x64 'xc:#1e3cdc' "$tmp/blue.png"
"$kit" set wallpaper picture "$tmp/blue.png" || fail "a blue wallpaper was refused"
[ "$(grep -o '"theme":{[^}]*}' "$XDG_DATA_HOME/kit/live.json")" != "$before" ] || fail "the theme did not follow the wallpaper"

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
