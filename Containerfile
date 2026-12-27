# Runtime environment for the Kit desktop demo (scripts/try). scripts/try-podman builds on
# the host and runs the prebuilt binary, mounting the repo at the same absolute path it has on the
# host (Kit's `current` generation is an absolute symlink, so the path must match). The image never
# compiles — no rust/cargo/gcc. git IS a runtime dependency: the Kit core is git-based (kit init
# runs git init; drafts, updates and scan shell out to it). The rest are the demo's runtime:
# quickshell (the shell), kitty/grim (apps, screenshots), dbus (private session bus), libxkbcommon
# (the compositor's one dynamic lib), mesa (software rendering), fonts.
FROM fedora:45
RUN dnf install -y --setopt=install_weak_deps=False \
      git pam libxkbcommon \
      quickshell kitty libnotify NetworkManager grim dbus-daemon dbus-tools \
      mesa-dri-drivers mesa-libEGL mesa-libgbm libglvnd-egl libinput libseat \
      libwayland-client libwayland-egl google-noto-sans-fonts \
      ImageMagick \
    && dnf clean all
WORKDIR /kit
