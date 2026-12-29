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