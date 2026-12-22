# Design

Warm, friendly and calm. The shell should be quieter than the apps on screen.

- **Tokens:** every colour, font size and bar size comes from `parts/theme/theme.js`. No literals in other parts.
- **Colour:** `text` for content, `muted` for labels, `accent` only for the current, selected or hovered thing.
- **Contrast:** text on `background` is at least 4.5:1.
- **Spacing:** multiples of 4; `space` by default.
- **Qt controls:** always provide your own delegate. Their default colours assume a light background.
- **Size:** popups fit their content, with no empty areas.
- **Friendly:** rounded corners (`radius`), and anything clickable shows hover feedback and a pointing cursor.
- **Restraint:** no gradients, shadows or decoration without a purpose.

Fork `theme` to restyle everything at once.

`tests/design.rs` checks tokens and contrast. `ci/e2e.sh` checks the open calendar for default black text. Neither judges taste: look at the screenshot.
