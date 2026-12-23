# shellcheck shell=bash disable=SC2016,SC2034,SC2154
# river with a small window manager of ours (experiments/river-wm). river has no config file: the
# "config" is the startup script river runs with -c. Alt stands in for Super.
compositor=(sh -c 'exec river -c "sh $0"')

echo "Windows float centred. Alt+Left / Alt+Right snap to a half. Alt+Enter terminal, Alt+Q close."
echo "List windows from outside: toplevels (experiments/river-wm), uses ext_foreign_toplevel_list_v1"

config() {
  local wm=$PWD/experiments/river-wm
  # KIT_TRY_SKIP_BUILD: reuse the host build (see scripts/try-podman).
  if [ -z "${KIT_TRY_SKIP_BUILD:-}" ]; then
    cargo build -q --locked --manifest-path "$wm/Cargo.toml" >&2 ||
      cargo build -q --manifest-path "$wm/Cargo.toml" >&2
  fi
  cat <<EOF2
export XDG_CURRENT_DESKTOP=river
$wm/target/debug/river-wm 2>"$trial/wm.log" &
$start_shell &
wait
EOF2
}
