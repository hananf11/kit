---
name: kit-dev
description: Build, check and look at the Kit shell while developing it. Use after changing any part, the core or CI, and whenever you need to see what the shell looks like.
---

# Developing Kit

| Need | Run |
|---|---|
| See the shell | `scripts/shot`, then read `target/shot.png` |
| See the calendar popup | `scripts/shot calendar`, then read `target/shot.png` |
| Run every local check | `scripts/check` |
| Run the Rust unit tests for one module | `cargo test --offline --bin kit <module>::` (for example `scan::`) |
| Run one Rust integration test | `cargo test --offline --test <file> <name>` (for example `--test flow file_options`) |
| Run the e2e tests for what you changed | `scripts/test --changed` |
| Run one e2e area | `.venv/bin/pytest tests/e2e/test_<area>.py` (from the repo root) |
| Run one e2e scenario by name | `.venv/bin/pytest tests/e2e -k "<words>"` |

Unit tests are `cargo test`; e2e tests drive the whole desktop with pytest and the `features/*.feature` scenarios. A bug fix needs a test that fails without the fix, and you should show that run.

- After a visual change, look at the screenshot. Passing checks do not mean it looks right.
- If sway, quickshell or grim are not installed, set `KIT_DEV_ROOT` to a folder they were unpacked into.
- Screenshots come only from the invisible sandbox. Never capture or read the user's real screen, windows or clipboard: no `grim`, portal screenshots or `niri msg` against their session.
- A new popup needs a way to open it in `scripts/shot`.
