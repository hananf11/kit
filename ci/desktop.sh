#!/usr/bin/env bash
# The end-to-end desktop tests on a clean Fedora, as CI runs them. To run the same thing locally:
#   podman run --rm -v "$PWD:/src:ro" fedora:45 bash -c \
#     'dnf install -y -q git && git -c safe.directory=/src clone -q /src /kit && /kit/ci/desktop.sh'
# (that tests the last commit). It installs packages, so only run it in a throwaway container.
# `deps` only installs packages and `test` only builds and tests, so CI can restore its cache between.
set -euo pipefail
step=${1:-all}
cd "$(dirname "$0")/.."
[ -e /run/.containerenv ] || [ -e /.dockerenv ] || [ -n "${CI:-}" ] || {
  echo "ci/desktop.sh installs packages; run it in a container" >&2
  exit 2
}

if [ "$step" != test ]; then
dnf install -y -q --setopt=install_weak_deps=False \
  git cargo rust clippy rustfmt gcc pkgconf-pkg-config \
  libinput-devel libseat-devel mesa-libgbm-devel libdrm-devel systemd-devel libxkbcommon-devel \
  wayfire sway bubblewrap quickshell kitty libnotify grim ImageMagick dbus-daemon procps-ng uv python3 python3-gobject-base util-linux shadow-utils \
  mesa-dri-drivers mesa-libEGL mesa-libGL libglvnd-egl libwayland-client libwayland-egl \
  google-noto-sans-fonts
fi
[ "$step" != deps ] || exit 0

cargo build --locked -q
cargo build --locked -q --manifest-path compositor/Cargo.toml
# Linted here, where its system libraries are.
cargo fmt --manifest-path compositor/Cargo.toml --check
cargo clippy --manifest-path compositor/Cargo.toml --locked --all-targets -q -- -D warnings
uvx -q ruff@0.16.8 format --check tests
uvx -q ruff@0.16.8 check tests
uv venv -q --allow-existing .venv
uv pip sync -q --python .venv tests/e2e/requirements.txt
# No graphics card here, so everything draws in software.
export LIBGL_ALWAYS_SOFTWARE=1
tests=(env PYTHONDONTWRITEBYTECODE=1 KIT_TRY_SKIP_BUILD=1 .venv/bin/pytest tests/e2e -p no:cacheprovider -v)
if [ "$(id -u)" = 0 ]; then
  # wayfire refuses to run as root, and a desktop should not anyway.
  id tester >/dev/null 2>&1 || useradd -m tester
  mkdir -p target/test
  chown tester target/test
  tests=(runuser -u tester -- "${tests[@]}")
fi
"${tests[@]}"
