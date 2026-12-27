# Kit

A desktop shell made of forkable parts, with its own Smithay compositor and a Quickshell shell. Users change any part and still receive updates.

Status: early prototype. Core, CLI, compositor and a few parts work. See README.md for limits.

## Layout

- `src/`: the `kit` core and CLI (Rust). Load, try, apply, undo, update, scan, safe mode.
- `parts/<name>/`: `part.toml`, `main.qml`, `CHANGES.md`.
- `compositor/`: the Wayland compositor (its own Cargo project).
- `tests/`: integration and failure tests; `tests/e2e/` drives the whole desktop.

## Invariants

Breaking one of these is a bug, even if every check passes.

1. A bad change never leaves the user without a working shell.
2. Apply is atomic. The last working version is kept until the new one has loaded.
3. The core and CLI are not forkable and contain no AI. Every UI, including the manager, is a part.
4. Agents edit drafts and preview them. Only the user applies.
5. No code from an update is loaded before the configured scan has run.
6. A user's fork is never overwritten or discarded without being asked.
7. Parts use each other only through declared interfaces.
8. `part.toml` permissions are declarations, not a sandbox. Never present them as enforced.
9. Never write "safe" for a scan result. Report what was checked and by what.
10. Only the compositor can unlock the session, and a crashed or broken lock screen never does.
11. No agent sees or controls the user's real screen, windows or clipboard. Previews run in an isolated headless session.
12. Anything a user might want to change is a typed setting with a sensible default. The core knows setting types, never what a part does with them.

## Code

- Solve the task in front of you. No speculative options, traits or layers.
- Search for existing code before adding a function.
- No `unsafe`, `unwrap`, `expect`, `todo!` or `dbg!`. Return errors with context that says what to do next.
- Comments explain why, not what.
- The core never assumes a distro, package manager or Fedora path. Compositor-specific code stays out of the core.
- Ask before adding a dependency or changing a version.
- Commands that report state support `--json`.
- No magic numbers. A size, radius, spacing or timing is a named value: `Theme` for design tokens, or a named `readonly property` / `const` with a comment saying why. `0`, `1` and `2` are exempt, as are counts and indexes. `ci/magic.sh` fails on a new bare number in a part; existing ones are listed in `ci/magic.baseline`. Only remove entries from the baseline, never add them (run `ci/magic.sh --update` only to remove entries you have fixed).

## Design

Follow [DESIGN.md](DESIGN.md). After a visual change, open every popup you touched and look at the screenshot.

## Tests

- A bug fix includes a test that fails without the fix.
- Changes to apply, undo, update or safe mode include a failure test: broken part, merge clash or interrupted write.
- Tests run in a temporary `HOME` and runtime directory. Never touch the real session or config.

## Checks

```bash
scripts/check          # format, lint, tests, guard, end to end
scripts/test           # the above, then the whole desktop
scripts/shot calendar  # screenshot to target/shot.png
```

There are two kinds of test. Run the one your change needs, and the narrowest one that covers it.

- **Unit and integration tests (Rust):** `src/`, `tests/*.rs`, `compositor/`. Run one by name or file:
  ```bash
  cargo test --offline --bin kit scan::               # unit tests in src/scan.rs
  cargo test --offline --test flow file_options       # one test in tests/flow.rs
  cargo test --manifest-path compositor/Cargo.toml    # the compositor's own tests
  ```
- **End-to-end tests (the whole desktop, invisible screen):** `tests/e2e/`. Each `test_<area>.py` runs the matching `features/<area>.feature`.
  ```bash
  scripts/test --changed                  # only the scenarios your uncommitted changes can affect
  scripts/test -k "not connected"         # by scenario name
  .venv/bin/pytest tests/e2e/test_controls.py   # one area
  ```
  `scripts/test` runs four desktops at once; add `-n 4` when calling pytest on several files (more than four times out).

  Run pytest from the repo root with `.venv/bin/pytest`; `scripts/test` also builds the compositor and syncs the venv first. A failing scenario saves a screenshot and logs under `target/test/<name>`, which you should look at.

Before you say a change works, run the tests that cover it and say which ones you ran. `scripts/check` and `scripts/test` run everything and are what CI runs.

See `.agents/skills/kit-dev/SKILL.md`.

Git hooks autofix and check on commit, and test on push. Enable them once per clone:

```bash
git config core.hooksPath .githooks
```

Never bypass them with `--no-verify`. CI (`.github/workflows/ci.yml`) also runs cargo-deny, zizmor, actionlint, shellcheck and, on pull requests, cargo-mutants.

## Working

- Work in this checkout, on `main`. No worktrees or side copies: the user runs what is here.
- Land small changes as soon as they pass `scripts/test --changed`, one at a time; CI runs everything.
- Commit as you go: one commit per finished change, made right after it is checked, not saved up for the end. Stage only your own files, since the tree may hold other unstaged work.

## Do not

- Weaken a lint, test, threshold or workflow to get a change through. Stop and say why it blocks you.
- Add `#[allow]` or `#[ignore]` without the user's approval.
- Commit or push to `main` without being asked, once the first release exists.
- Add AI or LLM credits to commits.
- Claim something works without running it. Say what was not tested.

## Pull requests

One change per pull request. State what changed, why, how it was tested and what was not.
