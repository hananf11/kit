# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# Kit's own compositor prototype, built on Smithay. It floats windows centred and draws its own
# dusk title bars; snapping, spawning and closing are on Alt+arrows/Enter/Q.
compositor=(env "SMITHAY_DEMO_SHELL=$start_shell" experiments/smithay-demo/target/debug/smithay-demo)

echo "Alt+arrows snap, Alt+Enter terminal, Alt+Q close. Mouse is not wired up yet."

config() {
  cargo build --locked -q --manifest-path experiments/smithay-demo/Cargo.toml
  # The demo takes no config file yet; scripts/try passes one anyway.
  :
}
