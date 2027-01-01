# Kit

A desktop made of parts you can fork and still update: its own Wayland compositor, built on [Smithay](https://github.com/Smithay/smithay), with the shell on [Quickshell](https://quickshell.org). "Kit" is a working name.

**Early prototype.** It has a wallpaper, a top bar (calendar, workspaces, status menu), an action menu, notifications, a lock screen, a settings window and floating windows. **It is not ready to use as your desktop**: see [Limits](#limits).

## Try it (Fedora)

It runs in a window on your current desktop, with its own settings. Apps opened inside it use your real files.

```bash
sudo dnf install cargo gcc git quickshell kitty dbus-daemon libinput-devel libseat-devel mesa-libgbm-devel libxkbcommon-devel
scripts/try
```

| Keys | Action |
|---|---|
| Super (tap it), or Ctrl+Esc, or Alt+D, Alt+Space, `kit menu` | overview: workspaces, windows on this workspace, then apps and actions |
| Alt+1 to Alt+9 | switch workspace (Alt+Shift moves the window) |
| Alt+PageUp, Alt+PageDown | previous, next workspace |
| Alt+Tab | next window |
| `kit scale 1.5`, or Settings → Display | display scale |
| volume and mute keys, or `kit volume up` | change the level and show it |
| Alt+Enter | terminal |
| Alt+Q | close the window |
| Alt+Left, Alt+Right | snap |
| drag the title bar to the left, right or top edge | snap or maximise |
| Alt+drag | move or resize |
| Alt+S | settings |
| Alt+L, or `kit lock` | lock (the password is `password`) |

Tapping Super opens the overview on a real screen and in the nested window alike; Super with another key is left to that shortcut. The other shortcuts use Alt in the nested window.

It also locks after five minutes without input, unless an app asks to stay awake (`KIT_IDLE_LOCK_SECS` changes the time, 0 turns it off). Your own password is never involved; an enrolled fingerprint also unlocks.

`scripts/try-podman` runs the same thing inside a `fedora:45` container, with rootless podman by default (`PODMAN=docker` for docker). It builds on the host and shares only the Wayland socket, so there is no fingerprint reader, and it draws in software (`KIT_DEMO_GPU=1` passes the graphics card through).

`scripts/try-vm` boots Kit on a virtual machine's own screen, driving the display and keyboard directly (needs podman and qemu, no root). There the shortcuts use Super instead of Alt. This has not been run on real hardware.

## Tests

`scripts/test --changed` runs only what your uncommitted changes affect. `scripts/test` runs the Rust checks, then end-to-end tests that drive the whole desktop on an invisible screen (needs `uv wayfire grim ImageMagick`). What Kit promises is written as scenarios in `tests/e2e/features/`; a failure saves a screenshot and logs under `target/test/`. Older window and lock checks in `compositor/test.sh` and `compositor/idle-test.sh` are still to be moved over.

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

## Keyboard and touchpad

Settings has a page for each, or use `kit input layout gb`, `kit input repeat-delay 400`, `kit input tap off`, `natural on` or `speed 50`. Touchpad settings apply only when Kit drives the screen itself.

## Power

Settings → Power sets when the screen locks (1, 5 or 15 minutes, or never) and the power mode. The lock time is also `kit input lock-after 300` (0 for never). It starts at five minutes unless `KIT_IDLE_LOCK_SECS` says otherwise, and a saved choice takes precedence over that variable.

Power mode uses auto-cpufreq where it is running and power profiles otherwise. Changing auto-cpufreq's mode asks for an administrator password through `pkexec`; Kit cannot show that prompt yet, so a refused or failed change says only that the mode was not changed. Turning the screen off and what closing the lid does are not handled yet.

Kit locks before the machine sleeps and when the lid closes. It asks logind (through `systemd-inhibit` and `gdbus`) to wait a few seconds, locks, then lets the machine sleep; if the lock screen is slow it lets the machine sleep after four seconds rather than hold it. If either tool is missing the log says so, and the screen may show for a moment when the machine wakes. The idle time counts time asleep, so a laptop shut for an hour is an hour idle. A lock screen that does not start is started again, and one that starts but never locks is replaced after 30 seconds.

## Signing in

Kit has no login screen of its own. `scripts/session` starts it as a session on the real screen, with your own Kit folders and your real password (checked by PAM through the `swaylock` service, which it refuses to start without). A login manager starts it: copy `scripts/kit.desktop` to `/usr/share/wayland-sessions/`, setting `Exec` to the full path of `scripts/session`, then choose Kit at the login screen. `scripts/session --print` shows what it would run and starts nothing. This has not been run on real hardware.

## Drives

Plugged-in USB sticks, SD cards, external drives and discs appear in the status menu with an eject button. Kit never forces one: if files are open it says so. Phones, cameras and network shares are not handled.

## Settings

`kit open settings` opens a window for themes and every setting (Alt+S). It runs the commands below, so each change is tested before it applies.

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

Images are the exception: a `.jpg` change is not read as text, so a real picture is loaded as one.
A file that is not really a JPEG is reported and blocked instead.

## Limits

- Installing a newer `kit` puts its built-in parts in safe mode without a scan; scans cover updates to your own parts.
- Previews do not open popups, so errors that only appear on click are missed.
- Parts run with your full access. `access` in `part.toml` is not enforced.
- Only `kit agent` is sandboxed. An agent you run yourself can call `kit apply --yes`.
- `kit run` detects crashes and load errors, not a frozen shell or a part that misbehaves.
- The agent has no shell and can write only the draft, but it has network access, inherits your environment variables, and can read Pi's config (including credentials) and files outside your home directory. Read the diff before applying.
- One update per part and per release. Updates that depend on each other, and parts added by a newer release, are not handled yet.
- No maximise or fullscreen, and no notification history.
- Brightness, sound and Wi-Fi need `brightnessctl`, `pactl` and `nmcli`; there are no Bluetooth controls.
- Power mode needs auto-cpufreq or power profiles; the screen does not turn off by itself.
- Lock on suspend and lid close, and starting Kit from a login screen (below), have only been tried with stand-ins for logind and with no real login screen. Try them on a spare machine first.
- On a real screen: one screen only. Kit has no sign-in screen of its own; it is started from one (below).
- Kit's compositor has no `kit safe` shortcut yet, and X11 apps do not run.

## Develop

See [AGENTS.md](AGENTS.md).

### Dependencies (Fedora)

| For | Packages |
|---|---|
| Build (Rust 1.89 or newer; rustup also works) | `cargo rustfmt clippy gcc git` |
| `scripts/check` and `scripts/shot` | `bubblewrap sway quickshell grim python3 ImageMagick` |
| `scripts/try` | the packages under [Try it](#try-it-fedora) |
| `scripts/test` | both of the above, and `uv wayfire` |

CI also runs these linters. Install them to see the same results locally: `shellcheck` (0.11.0), `actionlint` (1.7.12), `cargo-deny`, `zizmor` and `cargo-mutants`.

## Licence

Code: [MIT](LICENSE). The wallpaper photo is © Hanan Fokkens, [CC BY-SA 4.0](parts/wallpaper/LICENSE): credit required, and changed versions keep the same licence.
