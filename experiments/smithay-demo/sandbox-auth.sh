#!/usr/bin/env bash
# SANDBOX ONLY. Runs the password helper (the arguments) under bubblewrap with a FAKE /etc/shadow
# in which the user's password is "password", so the real PAM stack (/etc/pam.d/swaylock) can be
# exercised without anyone's real password. Selected by KIT_LOCK_AUTH_WRAPPER; never set on a real
# desktop. The fake shadow must be world-readable so pam_unix reads it itself instead of calling
# the setuid unix_chkpwd helper (setuid is stripped under bwrap). Later binds win, so it goes last.
set -euo pipefail
: "${KIT_FAKE_SHADOW:?path of the fake shadow file}"
if [ -n "${KIT_LOCK_TRACE:-}" ]; then
  { printf '%s auth' "$(date +%T)"; printf ' "%s"' "$@"; echo; } >>"$KIT_LOCK_TRACE"
fi
helper_dir=$(dirname "$1")
err=$(mktemp)
rc=0
bwrap --ro-bind /usr /usr --ro-bind /etc /etc --symlink /usr/lib64 /lib64 --symlink /usr/lib /lib \
  --symlink /usr/bin /bin --dev-bind /dev /dev --proc /proc --tmpfs /tmp --ro-bind "$helper_dir" "$helper_dir" \
  --ro-bind "$KIT_FAKE_SHADOW" /etc/shadow --unshare-net -- "$@" 2>"$err" || rc=$?
if [ -n "${KIT_LOCK_TRACE:-}" ]; then
  printf '  -> rc=%s %s\n' "$rc" "$(tr '\n' ' ' <"$err" | cut -c1-300)" >>"$KIT_LOCK_TRACE"
fi
rm -f "$err"
exit "$rc"
