# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# Kit's own compositor prototype, built on Smithay. It floats windows centred and draws its own
# dusk title bars; snapping, spawning and closing are on Alt+arrows/Enter/Q.
compositor=(env "SMITHAY_DEMO_SHELL=$start_shell" experiments/smithay-demo/target/debug/smithay-demo)

echo "Alt+arrows snap, Alt+Enter terminal, Alt+Q close, Alt+S settings, Alt+L lock (the password is: password)."
echo "Locks by itself after ${KIT_IDLE_LOCK_SECS:-300}s without input (KIT_IDLE_LOCK_SECS=0 turns that off)."

config() {
  # KIT_TRY_SKIP_BUILD: reuse the host build (see scripts/try-podman).
  [ -n "${KIT_TRY_SKIP_BUILD:-}" ] || cargo build --locked -q --manifest-path experiments/smithay-demo/Cargo.toml
  export SMITHAY_DEMO_SETTINGS="env XDG_DATA_HOME=$trial/data XDG_CONFIG_HOME=$trial/config $PWD/target/debug/kit open settings"
  # The demo takes no config file yet; scripts/try passes one anyway.
  #
  # The demo's password is always "password" (demo-auth.sh); your own password is never involved.
  # An enrolled fingerprint also unlocks, outside containers.
  # The lock helper is named by path, not bare name: the compositor spawns it with env, which
  # resolves a bare name through PATH (where this folder is not) but a slashed path against its
  # working directory, which scripts/try sets to the repo root.
  export SMITHAY_DEMO_LOCK="env KIT_LOCK_DATA=$trial/data KIT_LOCK_USER=${USER:-$(id -un)} KIT_LOCK_AUTH=$PWD/experiments/smithay-demo/demo-auth.sh experiments/smithay-demo/lock-client.sh"
}
