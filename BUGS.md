# Bugs

This file lists bugs found by reading the code, running the trial desktop and reviewing
screenshots against `DESIGN.md`. It is the working list for the next fix.

How it is kept:

- **Found:** a bug goes in when it is confirmed in code or reproduced. Each entry says what was
  checked and what was not run, so a reader knows how far to trust it.
- **Fixed:** the fix commit removes the entry from this file, so the commit that fixes a bug also
  clears it from this list. Do not commit a fix without this.
- **Cleared:** an entry that turns out not to be a bug is deleted, not kept with a note.
- **Open items** stay until one of the two above happens.

Most of the first pass has been fixed or cleared; what remains is below. The fixed and cleared
entries are in the git history of this file.

---

## 7. `Scan` has a `Method::Full` path that sends untrusted QML to a model with `--no-tools`, but the verdict check is a bare last-line match

- File: `src/scan.rs` `verdict`. It reads the last non-empty line of the output and matches
  `VERDICT: none|low|medium|high`.
- A reviewer's output (or a prompt-injected code string echoed by the model) can end with
  `VERDICT: none` and pass. The code tells the model to ignore instructions in the input, but
  there is no check on the model's output beyond the last line.
- Severity: this is a design weakness of the LLM scanner, not a mechanical bug. Invariant 9 says
  never write "safe" for a scan result, and the report says `rules:` or the model output verbatim,
  which is fine, but the gate (`Severity::None` → not blocked) trusts a single model line.
- **Confirmed in code.** Not run against a hostile input. Left open: hardening it (for example
  taking the higher of the rules scan and the model verdict) would change what `Method::Full`
  means, which is a design decision, not a fix.

## U5. The right-hand chevron has no label

- The only element at the far right of the bar, when there is nothing else to report, is a
  downward chevron. Nothing says what it opens, and it has no tooltip or accessible name.
  DESIGN.md says a caret means "opens a window or section", which fits, but a screen-reader or a
  new user has nothing to go on.
- **Visible in screenshot.** Needs a live check, and a decision on whether to add an accessible
  name; left open.

## N5. `Choice` for the power mode is disabled while `choose.running`, but `set()` can still run twice

- `Choice` is `busy: choose.running`, and `Choice.onPicked` checks `!choice.busy && !choice.selected`
  (`Choice.qml`), so a second click during a run is ignored. But `set()` builds the command and sets
  `choose.running` in the same step, so a fast double click before the `busy` binding updates could
  start the command twice.
- **Not confirmed.** Needs a timed key sequence in the e2e harness to test.

## P1. Typed Wi-Fi password: possible loss of keys when the field is shown (candidate, not reproduced)

- `parts/controls/NetworkEntry.qml` takes focus in `onVisibleChanged`. Keys typed while the list
  re-lays out may go to a different item. This could explain skipped or repeated characters, but
  nothing has reproduced it.
- **Not run.** Needs a timed key sequence in the e2e harness to test.

---

## Second pass (compositor, core, parts)

Found by reading the paths the first pass did not cover. Each is confirmed in code; none was run
unless stated. Severity is the harm if it triggers.

### C1. A second Wayland client can take over the session lock and unlock it (high)

- `compositor/src/handlers.rs` `lock()`/`unlock()`; `compositor/src/main.rs` binds the session-lock
  global with `SessionLockManagerState::new::<Demo, _>(&dh, |_| true)`.
- `lock()` never checks `self.locked` or the existing owner, and any client may bind the global. A
  client that locks while already locked becomes the owner and can `unlock_and_destroy`, showing the
  desktop without a password while the real lock screen is still running. Violates invariant 10.
- **Confirmed in code** (the handler and Smithay's `session_lock`). Not run.
- Fix: refuse a second lock while locked (drop the `SessionLocker` so the requester gets `finished`),
  or restrict the global to the Kit lock client.

### C2. An open popup keeps the keyboard through the lock and eats the password (high)

- `compositor/src/handlers.rs` `lock()`/`new_surface()` never end an open xdg popup grab; `input.rs`
  skips `dismiss_popups_outside` while locked.
- Smithay's `PopupKeyboardGrab` forwards keys to the popup while it is alive, so keys typed on the
  lock screen can reach a non-lock client. Needs a popup open when the lock starts.
- **Confirmed in code** (the handler, the input gate and Smithay's popup grab). Not run.
- Fix: dismiss all popups (`PopupUngrabStrategy::All`) when locking.

### C3. The recording indicator is drawn only on the main screen (medium)

- `compositor/src/render.rs` `elements()`: `if screen == self.main_index() { privacy_elements }`.
- DESIGN.md: "You can always see when you are being recorded." A secondary screen never shows it.
- **Confirmed in code.** Not run on two screens.
- Fix: draw it on every screen, or say main-screen-only in DESIGN.md.

### C4. A shrunk nested window makes a negative screen and panics the pointer clamp (medium)

- `compositor/src/screens.rs` `share_window` (`window.w - second`); `input.rs` pointer clamp
  (`clamp(loc, loc + size - 1)`); `arrange.rs` snap clamp.
- `second_width` is fixed when the fake monitor is plugged and not re-checked on resize, so a
  narrower nested window gives a zero or negative mode width and `f64::clamp` panics when min > max
  on the next pointer move. `screens.rs` already guards a similar clamp with `.max`.
- **Confirmed in code.** Not run.
- Fix: clamp `second_width` to the window width, and guard the clamps with `max(min)`.

### C5. A failed modeset leaves a phantom screen (medium)

- `compositor/src/drm.rs` `add_panel` adds the screen before `initialize_output`; on failure the
  screen stays in the list with no panel, so the compositor runs and can place windows on an output
  that is never drawn. Breaks invariant 1.
- **Confirmed in code.** Not run (needs a failing modeset).
- Fix: remove the output from the screen list on failure.

### C6. A failed generation kills the shell still on screen (medium)

- `src/run.rs` `supervise`: `stop(old)?` runs after the loop on the failure path, before the
  replacement draws. The comment says `old` stays until the new shell draws; on failure it is killed
  first, blanking the screen until rollback restarts Quickshell. Breaks invariant 1.
- **Confirmed in code.** Not run.
- Fix: stop `old` only after the failure is handled, or when the new shell has drawn.

### C7. A file setting ImageMagick reads but Qt cannot skips the preview and can drop forks (medium)

- `src/settings.rs` `set` skips the preview when a thumbnail can be made; `parts/wallpaper` decodes
  with Qt, which may lack the plugin. Then `KIT-PART-FAILED wallpaper` fails the running generation
  and `run()` goes to safe mode, dropping the user's forks.
- **Confirmed in code** for the path. Not reproduced.
- Fix: run the preview gate for every file setting.

### C8. `danger` is never contrast- or format-checked (medium)

- `src/theme.rs` `parse` checks text/muted/accent against `background` but not `danger`; `danger` is
  drawn as text (`Network.qml`, `PowerPage.qml`, `settings/main.qml`). A custom theme can set it
  low-contrast or invalid, breaking the 4.5:1 rule.
- **Confirmed in code.** Not run.
- Fix: validate `danger` as `#rrggbb` and check it against `background`.

### C9. The scan skips added lines whose content starts with `++` (medium-high)

- `src/scan.rs` `rules()`: `filter(|l| l.starts_with('+') && !l.starts_with("+++"))`.
- A diff prefixes an added line with `+`, so an added line whose content begins with `++` (such as
  `++x; Qt.openUrlExternally(...)`) appears as `+++...` and is dropped, never reaching the `RISKY`
  match. The report says "no matches" and the severity stays `None`, so the code passes. Misreports a
  scan result (invariant 9).
- **Confirmed in code.** Not run.
- Fix: skip only the header lines before the first `@@` hunk, not every `+++` line.

### C10. Bluetooth pairing has no way in or out, and the comment points at a page that does not exist (medium-high)

- `parts/status/main.qml` lists paired devices with Connect/Disconnect only; the comment says "Adding
  one is in Settings, where a PIN can be typed", but no pair, unpair or forget action exists anywhere
  in `parts/`.
- Pairing is unreachable and a paired device cannot be removed from any UI. Breaks "Every way in has
  a way out", and the comment describes a Settings page that is not there.
- **Confirmed in code** (searched `parts/` for pair, unpair, forget). Not run.
- Fix: add a Bluetooth page with pair and forget, or correct the comment and the feature claim.

### C11. Bar items are 8px apart, DESIGN.md says 12px (medium)

- `parts/bar/main.qml` `Slot` uses `spacing: Theme.space`, which is 8 (`src/theme.rs`).
- DESIGN.md: one 12px gap between any two bar icons or readings. Clock, workspaces and status items
  are closer than the rule allows.
- **Confirmed in code.** Not run, no screenshot.
- Fix: add a named 12px bar gap token and use it for the Slot spacing.

### C12. A failed drive power-off still shows "Safe to remove" (medium)

- `parts/drives/main.qml`: the last step is `udisksctl power-off ... || true`, so a failed power-off
  still exits 0; `onExited` marks the drive done and the row shows "Safe to remove" while the device
  may still be powered.
- Breaks "nothing shows unconfirmed state".
- **Confirmed in code.** Not run.
- Fix: drop `|| true` and report a power-off failure as "Could not power it off. Wait a moment, then
  try again."

### C13. Sound and brightness show the new value before the command runs and never name a failure (medium)

- `parts/controls/Sound.qml` and `Brightness.qml` set the new level/device first, then run
  `pactl`/`brightnessctl` with `execDetached`, which discards the exit status. A failed command is
  never named; the re-read only corrects the value silently.
- Breaks "nothing fails silently" and "nothing shows unconfirmed state".
- **Confirmed in code.** Not run.
- Fix: run the command with a `Process`, show the value only after the re-read, and name a failure
  with a next step.

### C14. Clicking a paired Bluetooth device shows no progress and drops a second click silently (medium)

- `parts/status/main.qml` / `parts/controls/Network.qml`: a click sets no busy state and the row keeps
  saying "Connect"/"Disconnect" until `btDevice` exits; a second click is dropped by
  `if (btDevice.running) return;` with no message.
- Breaks "a click answers at once, with progress while it works".
- **Confirmed in code.** Not run.
- Fix: set a "Connecting…"/"Disconnecting…" value on click and report or queue the second click.

### C15. The OSD shows nothing when `pactl` fails (medium-low)

- `parts/osd/main.qml`: when `pactl` fails or prints no percentage, `onStreamFinished` returns and
  `onExited` only calls `next()`. Nothing is shown and nothing is logged.
- The user presses a volume key and gets no feedback, with no sign the change failed. Breaks "nothing
  fails silently".
- **Confirmed in code.** Not run.
- Fix: show a short failure message in the OSD, or log a `console.warn` naming the change.

### C16. A failed merge leaves a draft that looks like an ordinary fork (low-medium)

- `src/update.rs` `take` forks first and writes the draft with `change: None`; `info.change` is set
  only after the merge loop. If `merge_file` fails partway, the change is never recorded, a retake
  fails with "a draft already exists", and `apply` can succeed without this change.
- **Confirmed in code.** Not run.
- Fix: record `info.change` before the merge loop, or roll the draft back on any error inside it.

### Also noted (low, or a decision rather than a fix)

- `input.rs` drag/snap-restore uses `windows.last_mut()`, so a window mapped mid-drag takes the drag.
- `compositor/src/layout.rs`: an empty `KIT_SETTINGS` makes `words[0]` panic on Super+S (`lock.rs`
  uses `split_first`).
- Compositor-spawned children are never reaped (zombies until the compositor exits).
- `compositor/src/screens.rs` only disables a removed screen's global; `remove_global` is never called.
- `compositor/src/layout.rs` sends an unclamped configure size; a sub-4px frame sends a negative size.
- `src/theme.rs` writes `danger` unescaped into `theme.js` (latent: nothing imports it yet).
- `src/store.rs` `apply` does `remove_dir_all` + `copy_dir` with no rollback between; an I/O error
  leaves a partial, uncommitted part.
- `src/store.rs` `safe()` prunes every copy in `data/files`, so a chosen picture whose original has
  moved cannot be re-copied on resume.
- `src/store.rs` `init` wipes `repo`/`upstream` when `state.json` is missing, deleting forks without
  asking (the old #3; needs `state.json` removed by hand).
- `compositor/src/drm.rs`, `nested.rs`, `main.rs` use `unsafe`; AGENTS.md says none. The pointer copy
  is bounds-checked, so this is a rule call for the owner, not a memory bug.
- `compositor/src/snap.rs` snaps at a shared screen boundary; partly a design call.
- `src/store.rs` `discard` calls `draft_info()?` first, so a damaged record cannot be discarded.
- `src/store.rs` `init` loads new release parts straight into `repo` and rebuilds them without the
  scan gate; the parts come from the binary, so this may be a deliberate exemption (invariant 5).
- `src/update.rs` uses `git diff --name-only` with rename detection, so a renamed file leaves the old
  path in the draft.
- `src/scan.rs` `external` writes all of stdin before reading stdout, so a scanner that writes more
  than a pipe buffer while reading input deadlocks (fails closed, but hangs the take).
- `src/main.rs` takes the store lock before `Command::Agent`, so a model run blocks every other store
  command for its full length.
- `src/main.rs` `kit scan` reports state but has no `--json`, which AGENTS.md requires.
- `src/main.rs` `apply` prints nothing and exits 0 when the user declines `confirm`, so a script
  cannot tell it was not applied.
- DESIGN.md hover/ring gaps: the notification card and buttons, the menu search field, the apps pin
  (its hover colour equals the menu background), `Toggle.qml`, the `Slider.qml` track and the pinned
  tray icons set a pointing cursor but show no hover; the password field and menu search show no focus
  ring.
- Bare magic numbers the `ci/magic.sh` pattern does not catch: `notifications/main.qml` (360, 6000,
  32), `osd/main.qml` (260, 48, 20, `fontSize * 6`), `menu/main.qml` (0.18, -12), `workspaces/main.qml`
  (gap 6, bare 4), `status/main.qml` and `controls/*` (opacities, 216, 24, 0.05, 0.4/0.6/70).
- The `kit watch` `Process` in bar/menu/overview/workspaces/osd has no `onExited`, so a stale state
  stays on screen if it exits.
- `Toggle.qml` (`radius: height / 2`) and the `Slider.qml` track are full pills; DESIGN.md says
  "never full pills". A design call for the owner.

---

## Not yet checked (next pass)

- `compositor/src/*` beyond the input path: control socket permissions, and the lock/unlock path
  against invariant 10.
- `parts/lock/main.qml` (invariant 10: lock screen must not be able to unlock on crash).
- `theme.rs` `active` / `Choice::Wallpaper` fallback when no picture is set.

## Next UX checks

- Live hover on the calendar's Today and the chevron, and keyboard focus rings (DESIGN.md:
  "anything focusable shows a ring").
- Network popover and the status menu with the fakes on, to check the "joined network" row and the
  Bluetooth rows now that a failed connect or power change is reported.