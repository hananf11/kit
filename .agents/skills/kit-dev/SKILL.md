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

- After a visual change, look at the screenshot. Passing checks do not mean it looks right.
- If sway, quickshell or grim are not installed, set `KIT_DEV_ROOT` to a folder they were unpacked into.
- Screenshots come only from the invisible sandbox. Never capture or read the user's real screen, windows or clipboard: no `grim`, portal screenshots or `niri msg` against their session.
- A new popup needs a way to open it in `scripts/shot`.
