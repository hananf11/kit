# What a window manager has to do for Kit

Every option is judged against this list. Each item is **pass**, **partly** or **fail**, with a
screenshot or command output as evidence. "Not tested" is a valid answer; a guess is not.

## Must have

1. Floating windows by default, with drag to move and resize.
2. Snap left, right and maximise by shortcut (Alt+Left, Alt+Right, Alt+Up) and by dragging to an edge.
3. An overview opened by a key that shows every window as a live preview; choosing one focuses it.
4. Title bars in the Kit theme (colours, radius, font) with close, maximise and minimise.
5. Kit's bar, wallpaper and calendar popup work.
6. Open apps from a launcher.
7. Lock screen that unlocks by **fingerprint or password, both offered at once**, fails closed if it
   crashes, and looks close to GDM's (wallpaper, clock, name, password box).
8. Agents can change window behaviour and looks without maintaining a fork of someone else's code.
9. Changing the Kit theme changes title bars, overview, launcher and lock screen.

## Should have

- A Kit part can list and focus windows (dock, switcher).
- Alt+Tab, workspaces, idle lock, screenshots, 167% scaling.
- Light themes reach apps as well as dark ones.
- Survives a crash of the custom code without losing windows.

## Also report

- Memory of the compositor and its helpers at idle with two windows open (Pss).
- Extra packages or builds needed, and their licences.
- Lines of code Kit would have to maintain.
- Every crash or oddity seen.
