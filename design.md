# Fono – Design

## Design language
- **Feel**: a small, calm, dark tool. Almost black, with one mint-green accent.
- **Surface**: surfaces stand out through a slightly lighter fill (`FIELD`, `TILE`, `HOVER`). No shadows, no borders.
- **Shape**: `RAD` = 10 px for buttons, tiles and dialogs. Small keys and badges use `RAD_SM` = 6 px. Inner surfaces use the outer radius minus the gap, at least 6 px. Fully round only for switches, slider knobs and dots.
- **Colour**: background `BASE`. Text in three steps: `TEXT`, `LIGHT`, `SOFT`. `ACCENT` only for the main button, active switches and the running state. `WARN` and `HOT` only in the level meter.
- **Type**: Segoe UI. 13 px text, 12 px labels, 11 px small, 14 px titles. Regular and semibold. No all-caps labels.
- **Motion**: nothing jumps. Tabs, dialogs and messages fade in over 180 ms (`FADE_MS`, ease-out), without movement. Hover gets lighter, pressed gets slightly transparent.
- **Signature**: the five-bar logo and the 18-bar level meter.
- **Never**: borders around tiles, gradients, shadows, new colours, pill buttons, filler text.

## Values
All values are in `src/theme.rs`.
- Spacing: 4 (`SMALL`), 6 (`XXS`), 8 (`XS`), 12 (`SM`), 16 (`MD`), 24 (`LG`).
- In the soundboard, the view switch and clip import sit next to the tabs. Volume and **Stop all** stay reachable below the scrolling list.
- Heights: title bar 28, row 28, button 26, clip tile 39, effect row 44.
- Colours: `BASE` #18191c, `FIELD` #222328, `TILE` #282a30, `HOVER` #34363e, `BOUNDARY` #313237, `TRACK` #494c54, `TEXT` #f1f2f4, `LIGHT` #c7c9d0, `SOFT` #a2a5af, `ACCENT` #85e2bc, `ACTIVE` #203e35, `INK` #12221c.

## Building blocks
In `src/ui/view.rs`: `button`, `square` (icon button), `toggle`, `slider`, `select`, `label`, `title`, `meter`. Build new views only from these.
- **Clip options** through right-click or **•••**. Each action gets a full row with an icon and a short explanation. Confirm removing and deleting separately. Only permanent deletion shows the trash can and action name in red (`DANGER`, #ff8989), also in the confirmation.
- Soundboard and Market switch between a list and three tiles per row. During playback, the whole background fills from left to right with `ACTIVE`.
- Market: search field like `select` (fill `TILE`, height `ROW`, cursor as a 1.5 px `ACCENT` line). Rows like clip tiles (`PAD_HEIGHT`, `TILE`, `ACTIVE` while previewing). Sources as `button`, the selected one with `TILE`.
- Dropping: while files are dragged in, `SCRIM` darkens the app, with a `FIELD` box and a hint in the middle.
- Language: **DE/EN** button in the title bar, as wide as the window buttons.

## Exceptions
- One divider (`line`) between mixer and soundboard. No others.
- Scroll areas have no soft edge yet. GPUI has no masks, so this is still missing.
- Icons: see `docs/ICONS.md`.
