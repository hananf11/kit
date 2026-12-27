# Design

Warm, friendly and calm. The shell should be quieter than the apps on screen.

- **Tokens:** every colour, font size and bar size comes from the active theme, imported as `../theme/theme.js`. No literals in parts. Sizes and timings that are not theme tokens are named properties at the top of the file, so `ci/magic.sh` can check them.
- **Colour:** `text` for content, `muted` for labels, `accent` only for the current, selected or hovered thing.
- **Contrast:** text on `background` is at least 4.5:1.
- **Spacing:** multiples of 4; `space` by default.
- **Qt controls:** always provide your own delegate. Their default colours assume a light background.
- **Size:** popups fit their content, with no empty areas.
- **Friendly:** softly rounded corners (`radius`, 8 by default; never full pills), and anything clickable shows hover feedback and a pointing cursor.
- **Restraint:** no gradients, shadows or decoration without a purpose.

## Decided

- **Font:** Atkinson Hyperlegible Next everywhere, shipped in `parts/font`. Every text sets `font.family: Theme.font`.
- **Icons:** Phosphor, fill weight (bold where only a line reads well), from `parts/icons`, tinted by the theme.
- **Bar:** 30 tall. Clock left, workspaces centre, status right, with percentages beside sound and battery. Popups open flush against the bar and the screen edge they belong to, with no gap, and are rounded only on the corners that face the desktop.
- **Workspaces:** plain numbers; the current one sits on a filled accent shape.
- **Settings:** a sidebar with one page per area. On/off is a switch. "Reset" appears only after a change.
- **The look says what a click does:** a caret right opens a window or turns the menu to a page (the page has a caret left to go back), a caret down or up opens and closes a section, no caret acts at once. Information that does nothing is muted, with no hover and no pointing hand. The same look never means two things.
- **Choosing one of several** (an audio device) is a dropdown: the current one with a caret, the choices on click, the one in use ticked.
- **Popovers float:** a list of choices opens over the page and moves nothing under it. A click outside or Escape closes it.
- **Keys answer on screen:** a key that changes a level shows it briefly, low in the middle, without taking focus or clicks.
- **A workspace is its wallpaper and windows:** they move together; the bar stays put.
- **Now first, then the rest:** show what is connected or in use at once, never behind a search. While something is loading, say so with a spinner and words.
- **Switch audio from the menu:** the output and microphone can each be changed in the status menu, without opening Settings. A caret beside the slider opens the devices below; it appears only when there is more than one.
- **App icons wait in the menu:** a running app's tray icon is listed under Apps, and is on the bar only once pinned there.
- **Menus stay short:** a control gets one row when closed. Its details open below on click, only one section is open at a time, and an open section scrolls after about four items. The menu draws the row and limits the height, so a new control cannot break this.
- **Power:** such a section; restart and shut down ask twice.
- **Every way in has a way out:** whatever can be turned on, joined or connected can be turned off, left or forgotten from the same place. A connected network's row offers Disconnect and Forget; a mounted drive offers Eject.
- **A list of choices gets its own page:** a menu row that leads to something you pick from (Wi-Fi networks, Bluetooth devices) opens a page in place, with a title and a back arrow. A section that expands below is for a handful of options; a window is for things you rarely change. The caret says which.
- **The current thing is the one you can act on:** it sits first, is labelled with its state, and carries its actions (Disconnect, Forget). Other rows in the list are only ever "join".
- **Say what happened:** a click answers at once, with progress while it works. A failure names the thing and says what to try next; nothing fails silently, and nothing shows a state it has not confirmed.
- **On or off is a switch, a pick is a choice:** a button that flips between "Turn X on" and "Turn X off" is a switch in disguise. Use the switch.
- **Empty and absent states are written:** no networks, no devices, no battery, no service. Say so in a line of muted text, or hide the control when it can never work; never leave a blank area.
- **Names are the user's:** show a network or device by the name the user knows, never an internal profile name ("Home 1" for "Home").
- **You can always see when you are being recorded:** while anything uses the microphone or camera, its icon shows in orange at the left end of the status group, moving nothing else, and for a few seconds after. It is drawn like the other status icons: same set, size and spacing; only the colour differs. The compositor draws it, over the lock screen too, so no part, theme or setting can hide it.
- **One gap in the bar:** 12 between any two icons or readings, whoever draws them, and the right end is inset as far as the clock on the left.
- **Notifications:** bottom right, clear of window buttons.
- **Lock screen:** light text on the darkened photo in every theme (`Theme.onPhoto`).
- **Keyboard:** anything focusable shows a ring.
- **Motion:** quick and quiet, about 160 ms, no bouncing, only after something you did (or a notification arriving). Use `parts/motion`; one switch in Settings turns it off.

Choose or add a theme to restyle everything at once (`themes/*.toml` are the built-in ones).

`tests/design.rs` checks tokens, `src/theme.rs` checks contrast. `ci/e2e.sh` checks the open calendar for default black text. Neither judges taste: look at the screenshot.
