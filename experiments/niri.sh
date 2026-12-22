# shellcheck shell=bash disable=SC2034,SC2154
# niri with every window floating. Nested niri uses Alt as Mod.
compositor=(niri -c)

echo "Alt+Enter terminal, Alt+E editor, Alt+F files, Alt+Q close, Alt+S overview"
echo "Alt+W previous window, Alt+drag move, Alt+right-drag resize"

config() {
  cat <<EOF
spawn-at-startup "$start_shell"
hotkey-overlay {
    skip-at-startup
}
prefer-no-csd
window-rule {
    open-floating true
    geometry-corner-radius 12
    clip-to-geometry true
    draw-border-with-background false
    background-effect {
        blur true
    }
}
layer-rule {
    match namespace="^kit-bar$"
    background-effect {
        blur true
    }
}
binds {
    Mod+Return { spawn "alacritty" "-o" "window.opacity=0.85"; }
    Mod+E { spawn "gnome-text-editor" "--standalone"; }
    Mod+F { spawn "nautilus" "--new-window"; }
    Mod+Q { close-window; }
    Mod+S { toggle-overview; }
    Mod+W { focus-window-previous; }
}
EOF
}
