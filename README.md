# Kit

A desktop shell made of parts you can fork and still update, on [niri](https://github.com/niri-wm/niri) and [Quickshell](https://quickshell.org). "Kit" is a working name.

**Early prototype.** Today it is a wallpaper and a top bar with a clock and calendar. Tested headless with sway; not yet used as a daily desktop or run under niri.

## Install (Fedora)

```bash
sudo dnf install niri quickshell swayidle swaylock sway grim bubblewrap git cargo
cargo install --locked --git https://github.com/hananf11/kit
kit init
```

`sway` and `grim` are only for previews. Add to your niri config, with the full path to `kit` if niri does not find it:

```kdl
spawn-at-startup "kit" "run"
binds {
    Mod+Shift+Escape { spawn "kit" "safe"; }
}
```

For a blurred top bar (niri 26.04 or newer), also add:

```kdl
layer-rule {
    match namespace="^kit-bar$"
    background-effect {
        blur true
    }
}
```

`kit set bar opacity 60` to `100` controls how much shows through.

The keybinding brings back the built-in shell if yours stops working. `kit resume` returns to your parts.

## Use

```bash
kit fork calendar    # draft to edit
kit try calendar     # load it headless: errors and a screenshot
kit apply calendar   # preview, show the diff, ask, make live
kit undo calendar
kit updates          # upstream changes from a newer kit
kit scan <id>
kit take <id>        # three-way merge into a draft; or: kit skip <id>
kit agent calendar "show week numbers"   # Pi edits the draft
```

## Experiments

`scripts/try <name>` opens Kit under an experiment in a window on your current desktop. It keeps its Kit data in `target/try/<name>`, but apps opened inside it use your real files. Helium (Alt+B) gets a separate, empty profile there.

```bash
sudo dnf install wayfire quickshell kitty fuzzel cargo git bubblewrap
scripts/try wayfire   # floating windows, snapping, overview
scripts/try cosmic    # COSMIC's compositor (also needs cosmic-comp, cosmic-workspaces, cosmic-launcher)
scripts/try kwin      # KDE's window manager (also needs kwin)
scripts/try niri      # niri with floating windows
```

`scripts/try-podman <name>` runs the same demo inside a `fedora:45` container — rootless podman by default (`PODMAN=docker` for docker). It builds on the host and runs the prebuilt binary, sharing only the Wayland socket, so it is a reproducible way to try Kit and the basis for CI. Alt+L locks and the password is `password`, as in every run of this demo. It also locks after five minutes without input, unless an app asks to stay awake (`KIT_IDLE_LOCK_SECS` changes the time, 0 turns it off). The fingerprint reader is not available in the container, and rendering is software by default (set `KIT_DEMO_GPU=1` to pass the GPU through).

`scripts/try-vm` boots the Smithay compositor on a virtual machine's own screen, driving the display and keyboard directly (needs podman and qemu, no root). It is how the real-screen backend is tested; it has not been run on real hardware.

An experiment is one file in `experiments/` with a compositor command and its config. To vary one, source it in a new file and override `config` or `compositor`. Neither compositor is fully supported yet.

## Tests

`scripts/test` runs everything: the Rust checks, then end-to-end tests that drive the whole desktop on an invisible screen (needs `uv wayfire grim ImageMagick`). What Kit promises is written as scenarios in `tests/e2e/features/`; a failure saves a screenshot and logs under `target/test/`.

`kit lock` locks a Kit session from a script. On a real screen the shortcuts use Super (Super+L locks); in a window they use Alt.

## Settings

`kit open settings` opens a window for themes and every setting (Alt+S in the Smithay demo). It runs the commands below, so each change is tested before it applies.

Parts declare typed settings with defaults, so changing one is not a fork and does not block updates.

```bash
kit settings                        # every setting, its type and value (--json for a UI)
kit set calendar week-numbers true  # checked headless first
kit options wallpaper picture       # pictures installed on your system
kit set wallpaper picture <name or path>
kit reset wallpaper picture
```

A part declares them in `part.toml`:

```toml
[settings.week-numbers]
type = "bool"  # bool | int (min, max) | text | choice (options) | file (formats, search)
label = "Show week numbers"
default = false
```

Kit passes them to the part's `settings` property.

## Themes

```bash
kit theme list                 # dusk (default), midnight, daylight and yours
kit theme set daylight         # checked headless first
kit theme set wallpaper        # colours picked from your wallpaper, and follow it
kit theme import mine.toml     # copies it to ~/.config/kit/themes/
```

A theme is data only, so it cannot run anything:

```toml
background = "#221f2b"
surface = "#35303f"
text = "#f2e9e1"
muted = "#b8aec2"
accent = "#f6b76b"
font-size = 14   # optional, 10 to 18
radius = 12      # optional, 0 to 24
bar-height = 36  # optional, 28 to 64
```

`wallpaper` makes a dark theme from the current picture and needs ImageMagick (`sudo dnf install ImageMagick`).

Text that is hard to read is rejected. That check does not account for the wallpaper showing through a translucent bar. Themes style Kit's shell, not your apps.

## Scanning updates

`~/.config/kit/config.toml`:

```toml
[scan]
method = "rules"   # off | rules | diff | full | command
# model = "provider/model"                 # for diff and full, which use Pi
# command = ["my-scanner"]                 # reads the diff, ends with "VERDICT: none|low|medium|high"
block = "high"     # off | low | medium | high
```

A scan with no findings is not proof that code is harmless.

## Limits

- Installing a newer `kit` puts its built-in parts in safe mode without a scan; scans cover updates to your own parts.
- Previews do not open popups, so errors that only appear on click are missed.
- Parts run with your full access. `access` in `part.toml` is not enforced.
- Only `kit agent` is sandboxed. An agent you run yourself can call `kit apply --yes`.
- `kit run` detects crashes and load errors, not a frozen shell or a part that misbehaves.
- The agent has no shell and can write only the draft, but it has network access, inherits your environment variables, and can read Pi's config (including credentials) and files outside your home directory. Read the diff before applying.
- One update per part and per release. Updates that depend on each other, and parts added by a newer release, are not handled yet.
- No window switcher, launcher, notifications or manager UI yet.

## Develop

See [AGENTS.md](AGENTS.md).

### Dependencies (Fedora)

| For | Packages |
|---|---|
| Build (Rust 1.89 or newer; rustup also works) | `cargo rustfmt clippy gcc git` |
| `scripts/check` and `scripts/shot` | `bubblewrap sway quickshell grim python3 ImageMagick` |
| `scripts/try` | `quickshell kitty fuzzel dbus-daemon` (Helium optional), plus the experiment's compositor |
| `kit run` on a real session | `quickshell`, plus `niri` (or Wayfire, trial only) |

```bash
sudo dnf install cargo rustfmt clippy gcc git bubblewrap sway quickshell grim python3 ImageMagick wayfire kitty fuzzel dbus-daemon
```

CI also runs these linters. Install them to see the same results locally: `shellcheck` (0.11.0), `actionlint` (1.7.12), `cargo-deny`, `zizmor` and `cargo-mutants`.

## Licence

Code: [MIT](LICENSE). The wallpaper photo is © Hanan Fokkens, [CC BY-SA 4.0](parts/wallpaper/LICENSE): credit required, and changed versions keep the same licence.
