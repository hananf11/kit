#!/usr/bin/env bash
# Starts the lock screen (parts/lock) as its own Quickshell. The compositor runs this on Alt+L.
# Needs in the environment: KIT_LOCK_DATA (a Kit data dir, for the theme and wallpaper).
# Optional: KIT_LOCK_AUTH_WRAPPER + KIT_FAKE_SHADOW (sandbox-only fake password, see sandbox-auth.sh).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/.." && pwd)
: "${KIT_LOCK_DATA:?Kit data dir}"
run=${XDG_RUNTIME_DIR:?}/kit-lock
rm -rf "$run"
mkdir -p "$run/parts"
# The part imports ../theme/theme.js, so give it the same layout the shell has.
cp -r "$repo/parts/lock" "$run/parts/lock"
cp -r "$KIT_LOCK_DATA/kit/current/parts/theme" "$run/parts/theme"
cp -r "$KIT_LOCK_DATA/kit/current/parts/font" "$run/parts/font"
printf 'import Quickshell\nimport QtQuick\nShellRoot {\n  Loader {\n    Component.onCompleted: setSource("parts/lock/main.qml", { settings: { "clock": "24-hour", "dim": 60, "blur": false, "fingerprint": true } })\n    onStatusChanged: if (status === Loader.Error) console.warn("KIT-PART-FAILED lock")\n  }\n}\n' >"$run/shell.qml"
export KIT_LOCK_AUTH=${KIT_LOCK_AUTH:-$("$here/build-pam-auth.sh")}
export KIT_LOCK_WALLPAPER=${KIT_LOCK_WALLPAPER:-$KIT_LOCK_DATA/kit/current/parts/wallpaper/wallpaper.jpg}
exec env "KIT_LIVE=$KIT_LOCK_DATA/kit/live.json" QT_FORCE_STDERR_LOGGING=1 quickshell -p "$run/shell.qml"
