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

Method: read `src/store.rs`, `src/update.rs`, `src/scan.rs`, `src/parts.rs`, `src/run.rs`,
`src/preview.rs`, `src/agent.rs`, `src/files.rs`, `src/settings.rs` (parts of it) and the
uncommitted `parts/controls/Network.qml` change. No fixes applied. Each item says what was
confirmed in code and what was not run.

Status key: **confirmed in code** = read the path and it does what is described. **Not run** = no
test or reproduction was executed.

---

## 1. `apply` does not commit on the live tree when `rebuild` fails (invariant 2, atomic apply)

- File: `src/store.rs`, `Store::apply`
- Order: `copy_dir(draft, live)` → `git add` → `git commit` → `self.rebuild()` → `save(state)` → `discard`.
- `live` (`repo/parts/<part>`) is overwritten and committed before `rebuild()` has checked that the
  new version assembles. If `rebuild()` fails (e.g. `settings::validate` rejects the new part.toml,
  or `assemble` errors), `apply` returns `Err`, but the repo already has the new commit and the
  draft is still there. The next `apply`/`undo` reads from a repo that the active generation does
  not match.
- Invariant 2 says the last working version is kept until the new one has loaded. Here the new
  part is written into the user's repo before it has been built at all. Only the `current` symlink
  is protected; `repo/` is not.
- **Confirmed in code.** Not run.
- Suggested direction: build the candidate generation first (`build` into a new generation dir),
  then write `repo`, then `activate`.

## 2. `apply` and `undo` change `state.taken` / `history` after the commit, without rollback

(Same root cause as #1.)

- `Store::undo`: `git rm`, `git checkout`, `git commit`, `rebuild()`, then `state.taken.remove(...)`.
- If `rebuild()` fails, the repo is already reverted, `state.json` is not saved, and the history
  entry is still there. A retry of `undo` then pops the history entry again, which is wrong.
- Same class as bug 1.
- **Confirmed in code.** Not run.

## 3. `init` on a failed rebuild leaves a half state that `init` repairs by wiping `repo`/`upstream`

- `Store::init` with no `state.json` deletes `repo` and `upstream` and recreates them. That is
  documented as intentional for interrupted init.
- But `init` on an existing install with `state.json` present calls `sync_upstream`,
  `add_new_parts`, `rebuild`. Nothing here is atomic. Fine as far as it goes, but see bug 1.
- **Not confirmed as a bug**; listed to check the first-run path against a fresh-install test.

## 4. `Store::safe()` removes and recreates `safe-parts` without the lock held by the caller in `run`

- `run::run` takes `store.lock()` before `store.safe()` on the failure path, which is correct.
- But `Command::Safe` in `main.rs` is inside the `let _lock = store.lock()?` block, so it is
  also correct. **Not a bug.** Recorded because `safe()` also rewrites `live.json` through
  `live(...)` without going through `write_atomic` for the parts directory, and `run::supervise`
  may read `live.json` while it is being replaced. Not checked further.

## 5. `merge_file` writes conflicted files into the draft with `<<<<<<<` markers, but `apply` only checks files directly in the draft dir

- File: `src/store.rs` `Store::apply`, the conflict check iterates `fs::read_dir(&draft)` and only
  looks at `file.is_file()` at the top level.
- A conflict in a nested directory (`parts/<part>/sub/x.qml`) is not detected, so `apply` will
  install a file with conflict markers.
- Parts today are flat, but `copy_dir` supports subdirectories and `update::take` writes
  `draft.join(name)` where `name` can contain `/` (path from `git diff --name-only` with the
  prefix stripped).
- **Confirmed in code** that the check does not recurse. Whether a nested part path can occur in
  practice: **not run**.

## 6. `merge_file` keeps the user's binary copy silently when it differs from upstream

- `if [&base, &yours, &theirs].iter().any(|v| v.contains(&0)) { return Ok(yours == theirs); }`
- If yours != theirs and the file is binary, it returns `false` (conflict). That is correct.
- But when `yours == base` the first branch already takes upstream. Fine.
- **Not a bug on reading.** Noted because `wallpaper.jpg` is excluded from the scan
  (`:(exclude)*.jpg`) and `take` follows it without the scan. Upstream JPEGs are therefore loaded
  unscanned, which is the design, but it deserves a line in the docs. Not run.

## 7. `Scan` has a `Method::Full` path that sends untrusted QML to a model with `--no-tools`, but the verdict check is a bare last-line match

- File: `src/scan.rs` `verdict`. It reads the last non-empty line of the output and matches
  `VERDICT: none|low|medium|high`.
- A reviewer's output (or a prompt-injected code string echoed by the model) can end with
  `VERDICT: none` and pass. The code tells the model to ignore instructions in the input, but
  there is no check on the model's output beyond the last line.
- Severity: this is a design weakness of the LLM scanner, not a mechanical bug. Invariant 9 says
  never write "safe" for a scan result, and the report says `rules:` or the model output verbatim,
  which is fine, but the gate (`Severity::None` → not blocked) trusts a single model line.
- **Confirmed in code.** Not run against a hostile input.


## 9. `settings::set` skips the preview for a picture it considers readable, but `readable` is computed from `thumbnails()` on the path, which may not exist

- File: `src/settings.rs` `set`. `readable` is `thumbnails(once(&path)).first() != Some(&path)`.
- If the file does not exist, `thumbnails` may return the path unchanged (or nothing) and the
  value is accepted without any check. `validate` only checks that the *default* file exists, not
  the user-supplied path. `Setting::accepts` for a File kind is what decides, and that is not read
  here.
- **Not confirmed**: need `accepts` and `thumbnails` for File kind to decide. Flagged for the next
  read.

## 10. `live()` deletes files in `live/files/` whose names do not appear in `live.json` text, by substring match

- File: `src/parts.rs` `live`. `used = text.to_string()`; a file is kept only if its name is a
  substring of that JSON.
- Substring match means `wall.jpg` is kept if `old-wall.jpg` appears in the text, and a chosen
  file whose name is escaped in JSON (a name with a `"` or `\`) would never match and get deleted
  while still in use. File names with `\` or unicode escapes are the failing case.
- Also: any file in `folder/files` is removed on every `live()` call, including files being
  written by `settings::file` / `library` in the same moment, which is a race with the running
  shell reading them.
- **Confirmed in code.** The substring logic is certain; the escaping failure needs a test. Not run.

## 11. `run::supervise` treats `"Failed to load configuration"` and `"KIT-PART-FAILED"` as failure but never checks `"ReferenceError"` / `"TypeError"` from the live shell

- `preview::Report::new` counts `TypeError` and `ReferenceError` as errors for drafts. `run` only
  looks for the two strings above. A QML `TypeError` at runtime in a part that loaded fine is not
  treated as a failed generation, so `run` never rolls back for it.
- Inconsistent with the preview gate: a draft that throws a TypeError is refused by `try`/`apply`
  but if it reaches the live shell (for example via `set` path or a live-reloaded value) no
  rollback happens.
- **Confirmed in code** that the two checks differ. Not run.


## 13. Uncommitted `parts/controls/Network.qml`: a profile whose name differs from the SSID is listed as joinable

- In progress, not committed. The change adds `activeSsid` and `current`. Parsing now uses
  `IN-USE,SIGNAL,SECURITY,SSID`. The `split` and `root.fields(line)` are unchanged, so an SSID with
  `:` in it is still split wrongly, and `f.length < 4` drops rows where the SSID itself is empty
  but a field after it is non-empty. `fields()` is not shown in the diff; it must be checked.
- `activeSsid` is only set when `f[0] === "*"`. With `--rescan no` nmcli still prints the in-use
  column, so that is fine. But `root.activeSsid = active` is set on every scan, so a scan that
  returns no `*` row clears the connected name to `""` and the UI falls back to `wifiName`.
  That is intended. Not a bug on reading.
- The e2e test covers "the joined network is not offered again" but the fake nmcli prints
  `"*:80:WPA2:Cafe Kit"` for a joined state, and the `fields()` split must produce `"*"` as f[0].
  **Not run.**

---

## Live checks run in the trial desktop (`scripts/try` build, data in `target/try/kit`)

- Preview gate, **works**: a draft of `calendar` with a syntax error was refused with
  `KIT-PART-FAILED calendar` and `Error: preview failed; nothing was changed`. Repo HEAD stayed
  `ab70b15`. The draft was then discarded cleanly.
- Agent sandbox (see #12), **withdrawn**: the sockets and home are hidden as intended.
- Bug #1 (apply commits before rebuild): **not reproduced.** `apply` runs the preview gate first, so
  a draft has to pass preview and still fail `rebuild` to trigger it. Not yet found a way to do that.

## Not yet checked (next pass)

- `settings.rs` `accepts`, `thumbnails`, `library` for File kinds (bug 9).
- `compositor/src/*` (the Rust compositor, control socket permissions, lock/unlock path against
  invariant 10). Not read in this pass.
- `parts/lock/main.qml` (invariant 10: lock screen must not be able to unlock on crash).
- `theme.rs` `active` / `Choice::Wallpaper` fallback when no picture is set.

## UX findings (from screenshots in the invisible sandbox: `target/shot-bar.png`, `target/shot-calendar.png`)

Static screenshots show layout, colour and labels only. Hover, focus rings and motion were not
checked; those are listed as "needs live check".

### U1. Weekend dates look disabled in the calendar
- Screenshot: in the December grid, Sat and Sun numbers (5, 6, 12, 13, 19, 20, 26, 27) are a
  dimmer grey than the weekdays, the same tone as the days from other months.
- The design says muted means "information that does nothing". Weekend days are clickable, so
  they should not read as disabled. Users may think weekends cannot be picked.
- **Visible in screenshot.** Whether weekend days open anything: needs live check.

### U2. Days from the neighbouring months are hard to read
- The leading `30` and trailing `1 2 3 4 5 6 7 8 9 10` are very faint on the dark popover.
- The design requires text on `background` to reach 4.5:1 contrast. Those faint numbers look
  well below that. The contrast check in `src/theme.rs` covers theme tokens, not this muted
  colour, so it would not catch this.
- **Visible in screenshot.** Exact ratio not measured.

### U3. "Today" button is muted, which reads as information, not an action
- "Today" sits beside the month arrows in the same muted grey as the labels, but it is an action
  that jumps back to today. DESIGN.md says anything clickable has a caret or is accented, and
  muted is for non-clickable information. The same look means two things here.
- **Visible in screenshot.** Whether it shows hover: needs live check.

### U4. The status area is missing from the bar screenshot
- DESIGN.md says the bar has "status right, with percentages beside sound and battery". The
  screenshot shows only a single chevron on the far right and no sound, network, battery or
  clock-status items.
- This may be the sandbox (no `pactl`, `nmcli` or battery) rather than a bug. Not confirmed.
- **Visible in screenshot.** Cause: needs live check with the fakes on.

### U5. The right-hand chevron has no label
- The only element at the far right is a downward chevron. Nothing says what it opens, and in
  the screenshot it has no tooltip or text. DESIGN.md says a caret means "opens a window or
  section", which fits, but a screen-reader or a new user has nothing to go on.
- **Visible in screenshot.** Needs live check for tooltip.

### U6. Calendar popover is not clearly tied to the clock button
- The clock pill is highlighted only as a faint pill; when the popover is open, nothing on the
  pill shows it is the open source. A small accent or pressed state would make the link obvious.
- **Visible in screenshot** only as "pill not highlighted while popover is open". Needs live check
  on the pressed/open state.

## Next UX checks
- Live hover on the calendar's Today, weekend days and the chevron.
- Network popover (the uncommitted `Network.qml` change) and the status menu: screenshot them with
  the fakes on, to check U4 and the "joined network" row.
- Keyboard focus rings (DESIGN.md: "anything focusable shows a ring").

## Re-check against the updated DESIGN.md (new rules: way out, list pages, current thing first, say what happened, switch vs choice, written empty states, user's names)

DESIGN.md changed since the last pass (new "Decided" rules). Results below are from reading the
code; none were checked live.

### R1. Violates "Every way in has a way out": Wi-Fi cannot be disconnected or forgotten
- Rule: a connected network's row offers Disconnect and Forget.
- Code: `parts/controls/Network.qml` and `parts/settings/NetworkPage.qml` have no Disconnect or
  Forget action (grep for Forget/Disconnect finds nothing in `parts/controls` or `parts/settings`).
  The only exit is the global Wi-Fi switch.
- The Eject rule is met: `parts/drives/main.qml` has "Ejecting…" / "Safe to remove".
- **Confirmed in code.**

### R2. Violates "The current thing is the one you can act on": the connected network has no actions
- Rule: the current item sits first, is labelled with its state, and carries its actions.
- Code: the sort in `Network.qml` puts the current network first (good), and the status line
  says "Connected", but the row has no action (see R1).
- **Partly confirmed in code**; the row itself was not rendered.

### R3. Violates "On or off is a switch": Wi-Fi uses a button that flips its label
- Rule: "a button that flips between 'Turn X on' and 'Turn X off' is a switch in disguise. Use the switch."
- Code: `parts/settings/NetworkPage.qml:14`: `text: wifi.enabled_ ? "Turn Wi-Fi off" : "Turn Wi-Fi on"`.
- **Confirmed in code.** Settings elsewhere uses switches (DESIGN.md "On/off is a switch").

### R4. Violates "A list of choices gets its own page" in the status menu
- Rule: a menu row leading to a list of networks or devices opens a page in place, with a title
  and a back arrow. A section that expands below is for a handful of options.
- Code: the Wi-Fi network list in the status menu is an inline section (`Network.qml`
  `Repeater` of up to 8 networks under the row), not a page. The Settings window does have a
  network page, so the rule may be met there.
- **Confirmed in code** for the status menu; the Settings page is not checked for a back arrow.

### R5. "Names are the user's": partly fixed, uncommitted
- Rule: never show an internal profile name such as "Home 1" for "Home".
- Code: the uncommitted `Network.qml` change takes the name from the scan (`activeSsid`) instead
  of the profile, which is the fix this rule asks for. Its tests pass only under the fake nmcli.
- **Addressed in the uncommitted change; not verified live.**

### R6. Possible violation of "Say what happened": failures to join are not shown in the menu
- Rule: a failure names the thing and says what to try next; nothing fails silently.
- Code: `Network.qml` `join_` starts the join process; no error text was found in the menu path.
  Not confirmed what happens when `nmcli device wifi connect` fails.
- **Not confirmed.** Needs a live run with a failing fake nmcli.

### R7. Written empty states are mostly present
- "No other networks found.", "No sound system is answering.", "Nothing matches. Try fewer letters."
  Good. Calendar and bar empty states were not checked.
- "Not connected" and "Cable unplugged" are present in `Network.qml`.
- **Met in code** for the parts reviewed.

### R8. New audio choice in the menu: looks like it follows "Switch audio from the menu"
- `parts/controls/Sound.qml` (uncommitted) adds a caret beside the slider that opens the device
  list below; the caret is shown only when there is more than one device (`choice` checks
  `sinks.length > 1`). Matches the rule.
- Potential issue: the caret is a 32px `Rectangle` with a `MouseArea`; the design says clickable
  things show hover feedback and a pointing cursor. The code sets `cursorShape: Qt.PointingHandCursor`
  and `color: over.containsMouse ? Theme.surface` (hover). Met in code.
- **Not visually checked.** Possible issue: `Sound.qml` uses `Image` with `Icons.url(...)` for the caret
  with no focus ring, while DESIGN.md requires "anything focusable shows a ring". Not confirmed
  (MouseArea only, not focusable).

### R9. Previous UX items still open
- U1 to U6 from the earlier screenshot pass are not changed by the new rules. Checked against
  the new text: the "Today" muted-action issue (U3) and the faint weekend and neighbour dates
  (U1, U2) still conflict with "Information that does nothing is muted"; the clock pill (U6) is
  not covered by the new rules. Still open.

## New code review (uncommitted: `PowerPage.qml`, `devices.rs` lock-after, `README.md` Power section, e2e power tests)

Read in code. Not run live unless stated.

### N1. Power mode choice is not checked for a valid value before running a command as root
- `PowerPage.qml` `set(value)` builds `pkexec auto-cpufreq --force=<value>` where `value` comes from
  the fixed `modes` list, so the QML side is safe. But `--force=` is concatenated with a value that
  `choose.command` runs under `pkexec`. The list is constant, so this is only a risk if `modes` is ever
  made user-editable. Low severity.
- **Confirmed in code**, low severity. Not a current exploit.

### N2. The "not changed" message promises a password prompt Kit cannot show
- `PowerPage.qml`: "The mode was not changed. It may need an administrator password, which Kit cannot
  ask for yet." Any non-zero exit shows this, including `auto-cpufreq` errors that are not about the
  password. The message names one cause, and gives no next step. DESIGN.md "Say what happened": a
  failure names the thing and says what to try next.
- **Confirmed in code.**

### N3. A failed `pkexec` leaves the mode buttons selected from a stale read
- `choose.onExited` sets `failed` and then runs `read`, which rereads the mode. Good. But while
  `choose.running` is true, `Choice` is `busy` (opacity 0.6), and nothing shows progress or words.
  DESIGN.md: "a click answers at once, with progress while it works". Only the opacity changes.
- **Confirmed in code.** Needs a live look at the dimmed state.

### N4. `read` runs `auto-cpufreq --get-state` in the same shell as `systemctl is-active`, so a machine with auto-cpufreq installed but not running reports `profiles` with a wrong mode
- Command: `if command -v auto-cpufreq && systemctl is-active --quiet auto-cpufreq; then ... elif mode=$(powerprofilesctl get)`.
- If `systemctl is-active` fails (service stopped), the `elif` branch runs `powerprofilesctl get`.
  That is right. But if `powerprofilesctl` is absent and `auto-cpufreq` is installed and stopped, the
  page shows "This system has no power modes" with no reason given. Empty state is written, but
  the reason is missing.
- **Confirmed in code** for the branch logic. Not run.

### N5. `Choice` for the mode is disabled while `choose.running`, but `read` is not guarded, so two quick clicks run two commands
- `Choice` is `busy: choose.running`, and `Choice.onPicked` checks `!choice.busy && !choice.selected`
  (`Choice.qml` line 14), so a second click during a run is ignored. Good. But `set()` can still be
  called by a fast double click before `busy` propagates. Not confirmed.
- **Not confirmed.**

### N6. `lock-after` value written with no upper check in QML; compositor also accepts 0 as "never" but the README says 0 for never
- README: "`kit input lock-after 300`, 0 for never". `devices.rs` accepts 0 and maps it to `None`. Matches.
- But `Options.qml` shows "Never" as `"0"` and the value `0` is stored as `Some(0)`, so the saved file
  contains `lock-after 0`. Consistent.
- **Not a bug.** Recorded as checked.

### N7. Shortening the lock time does not lock immediately, but lengthening it after a long idle period locks at once
- `apply_input` resets `last_input = now` on every change, so shortening the limit does not lock at once
  (intended, per the comment). But if the user picks a longer limit the `last_input` reset also restarts the
  count, so it does not lock at once either. Both cases are fine.
- **Not a bug.**

### N8. Lock-after uses the compositor's idle clock, but `KIT_IDLE_LOCK_SECS` in the environment overrides the saved setting on start
- `compositor/src/main.rs:260` reads `KIT_IDLE_LOCK_SECS` to set `idle_limit`. `restore_input` then applies the
  saved `lock-after`, which overwrites it. So the environment variable only sets the value until the saved
  file is read. The `try` script documents `KIT_IDLE_LOCK_SECS=0` as a way to turn the lock off, and that
  only works when no saved `lock-after` exists.
- Real effect: a developer who runs `KIT_IDLE_LOCK_SECS=0 scripts/try` after choosing a lock time in the
  trial gets the saved lock time back, not "never".
- **Confirmed in code** from the restore order. Not run.

### N9. The Power section in the README says the feature is partial, but the Settings page shows no hint
- README: "Turning the screen off and what closing the lid are not handled yet." DESIGN.md "Empty and absent
  states are written": the page should say what is not available, not only the README.
- **Confirmed in code** that the page has no such line. Minor.

### N10. Power e2e fake `pkexec` runs the real command after the `denied` check, and the refused scenario checks that `cpufreq-mode` file does not exist, but `auto-cpufreq --force=powersave` is only blocked when pkexec exits early
- `tests/e2e/fakes/pkexec`: if `.denied` exists it exits 126 before `exec "$@"`. The "refused" scenario asserts
  `not Path(cpufreq-mode).exists()`. That holds only because the page was never run before the test. A
  previous run's `.cpufreq-mode` file in the same fakes folder would make the assertion fail or pass for the wrong reason.
  `auto-cpufreq` fake writes that file only on `--force=`.
- **Confirmed in code** that the fake state is not reset between scenarios. Not run.


### N12. Uncommitted `compositor/src/devices.rs` and `control.rs`: `Input::json` now always reports `lock-after`, so the shell gets `0` when the lock is unset, which the page treats as "Never"
- `json(idle)` writes `idle.map_or(0, ...)`. When the session has no idle limit (`None`) it reports 0,
  shown as "Never". But when the limit is unset because the saved file has no `lock-after`, the session's
  own default (`KIT_IDLE_LOCK_SECS`, default 300?) is hidden behind "Never". `devices.rs` says "unset keeps
  the session's own", and the page would show "Never" for a session whose real limit is 300.
- Default value not checked (`compositor/src/main.rs:260` was not read in full).
- **Partly confirmed in code.** Needs the default and a live check.

## B1. A failed connect or disconnect is not reported; the row keeps the old state until the next poll

- `parts/controls/Network.qml` `toggleDevice` runs `bluetoothctl connect|disconnect` with
  `execDetached`, so the menu never learns the result. A device that is off or out of range leaves
  the row saying "Connect" with nothing shown.
- **Confirmed in code** (`Network.qml`, `toggleDevice`). Not run. DESIGN.md "say what happened"
  applies.

## B2. The Bluetooth switch shows the new state before the adapter has changed

- `bluetoothPower` sets `bluetoothOn` before running `bluetoothctl power`, and nothing checks the
  result. If the command fails, the switch stays on while the adapter is off until the next
  3-second poll corrects it.
- **Confirmed in code.** Not run.

## B3. Bluetooth is polled every 3 seconds even on a machine with no adapter

- Three `bluetoothctl` processes start every 3 seconds, forever, whether or not an adapter exists.
  On a machine where `bluetoothd` hangs, they can pile up.
- **Confirmed in code** (`Network.qml`, the timer). **Not measured:** the cost, and whether
  processes actually pile up.

## P1. Typed Wi-Fi password: possible loss of keys when the field is shown (candidate, not reproduced)

- `parts/controls/NetworkEntry.qml` takes focus in `onVisibleChanged`. Keys typed while the list
  re-lays out may go to a different item. This could explain the skipped or repeated characters
  you reported, but nothing has reproduced it.
- **Not run.** Needs a timed key sequence in the e2e harness to test.
