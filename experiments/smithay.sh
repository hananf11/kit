# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# Kit's own compositor prototype, built on Smithay. It floats windows centred and draws its own
# dusk title bars; snapping, spawning and closing are on Alt+arrows/Enter/Q.
compositor=(env "SMITHAY_DEMO_SHELL=$start_shell" experiments/smithay-demo/target/debug/smithay-demo)

echo "Alt+arrows snap, Alt+Enter terminal, Alt+Q close, Alt+L lock (any password unlocks)."

config() {
  cargo build --locked -q --manifest-path experiments/smithay-demo/Cargo.toml
  # The demo takes no config file yet; scripts/try passes one anyway.
  #
  # Locking: swaylock under bubblewrap with a demo PAM that accepts ANY password (pam_permit), so
  # the lock screen can be tried without touching the real one. The real password and fingerprint
  # check come with the login session.
  mkdir -p "$trial/pam.d"
  printf 'auth sufficient pam_permit.so\naccount sufficient pam_permit.so\n' >"$trial/pam.d/swaylock"
  export SMITHAY_DEMO_LOCK="bwrap --ro-bind /usr /usr --ro-bind /etc /etc --symlink /usr/lib64 /lib64 --symlink /usr/lib /lib --symlink /usr/bin /bin \
    --ro-bind $trial/pam.d /etc/pam.d --dev-bind /dev /dev --proc /proc \
    --bind $XDG_RUNTIME_DIR $XDG_RUNTIME_DIR -- swaylock -f -c 221F2B"
}
