# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# Kit's own compositor prototype, built on Smithay. It floats windows centred and draws its own
# dusk title bars; snapping, spawning and closing are on Alt+arrows/Enter/Q.
compositor=(env "SMITHAY_DEMO_SHELL=$start_shell" experiments/smithay-demo/target/debug/smithay-demo)

lock_note="your real password unlocks"
[ -z "${KIT_IN_CONTAINER:-}" ] || lock_note="cannot unlock in a container; close the window to quit"
echo "Alt+arrows snap, Alt+Enter terminal, Alt+Q close, Alt+L lock ($lock_note)."

config() {
  # KIT_TRY_SKIP_BUILD: reuse the host build (see scripts/try-podman).
  [ -n "${KIT_TRY_SKIP_BUILD:-}" ] || cargo build --locked -q --manifest-path experiments/smithay-demo/Cargo.toml
  # The demo takes no config file yet; scripts/try passes one anyway.
  #
  # Locking checks your REAL password through PAM (the helper uses Fedora's swaylock service, which
  # includes the login stack). The fingerprint button checks the reader separately.
  # The lock helper is named by path, not bare name: the compositor spawns it with env, which
  # resolves a bare name through PATH (where this folder is not) but a slashed path against its
  # working directory, which scripts/try sets to the repo root.
  export SMITHAY_DEMO_LOCK="env KIT_LOCK_DATA=$trial/data KIT_LOCK_USER=$USER experiments/smithay-demo/lock-client.sh"
}
