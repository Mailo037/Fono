# Fono – Design

## Design language
- **Feel**: a small, calm mixing desk. Taken from the app icon: ink-black bars on a warm paper tile.
- **Surface**: surfaces stand out through a slightly lighter fill (`field`, `tile`, `hover`). No shadows, no borders.
- **Shape**: `RAD` = 10 px for buttons, tiles, panels and dialogs. Small keys, pickers and badges use `RAD_SM` = 6 px. Fully round only for switches, fader caps, slider knobs, knobs, meter segments and dots.
- **Colour**: no hue by default: near-black surfaces, paper-white `accent`. Users can choose other themes and an accent hue. `src/theme.rs` derives all of them in OKLCH from the dark or light palette, with the same lightness, and a test checks the contrast of every combination. Never write a colour into a view, always use `pal()`. `accent` only for the main button, active switches, knobs that are on, the chosen icon in the settings and the level meter. `warn` and `hot` only in the level meter. `danger` only for deleting.
- **Type**: Geist (`FONT`), 13 px text, 12 px labels, 11 px small, 14 px titles. Regular and semibold. Geist Mono (`MONO`) for levels, keys and numbers. No all-caps labels. Both fonts ship in `assets/fonts` (SIL Open Font License).
- **Motion**: nothing jumps. Tabs, dialogs and messages fade in over 180 ms (`FADE_MS`, ease-out), without movement. Hover gets lighter, pressed gets slightly transparent.
- **Signature**: the app icon in the title bar, the vertical faders and the round meter segments, which echo the bars of the icon.
- **Never**: borders around tiles, gradients, shadows, colour hues outside the chosen theme, pill buttons, filler text.

## Layout
- Title bar: icon, **Fono**, the **Soundboard**, **Voice** and **Market** tabs, then the profile in use with arrows, help, settings and the window buttons. All of them fill the height of the bar, without round corners: `hover` under the pointer, `tile` when open.
- `XS` around the desk and between all parts of the window.
- Left: the desk. Strips for **Mic**, **Clips** and **Monitor** (`STRIP` wide): picker, vertical fader, value in `MONO`, one button. One divider, then the **Discord** part (`MASTER` wide): route picker, vertical output meter, **Start mix**, status.
- Right: a tool row (search, view, **Add**, **Stop all**), then the soundboard or market.
- **Voice** tab (`src/ui/view/voice.rs`): presets, then every effect as a `setting` row. Levels with a neutral middle fill from there. The voice rack is hidden there.
- Under the soundboard: the voice rack (`RACK` high) with presets and one `KNOB_COLUMN` wide knob per effect, packed from the left. Only when the window is too narrow does it move below the desk and span the whole width.
- Setup (`src/ui/view/guide.rs`): a full page with the steps on the left and one question per step, built from the same `section` boxes as the settings. One `primary` button moves on. **Video** opens a clip (`src/film.rs`) under its step, one at a time, with `RAD_SM` corners. Help is a settings page, Market filters are a bar under the search.
- Only questions about a single sound are dialogs: `field` box, 16 px padding, quiet header icon. Choices sit in a `tile` box; the selected one gets `hover`. Settings rows end in a switch.
- Settings (`src/ui/view/settings.rs`): a full page below the title bar, no dialog. Navigation (`SETTINGS_NAV`) on the left, one `field` surface with the title bar, grouped, with the device in use under its page. One topic (`SETTINGS_WIDTH`) centred in the space on the right on `base`, with a round top-left corner (`MD`). Each `section` is a `tile` box with a line in `active` between its rows. Icons stand on their own, without a box behind them. The open page and the chosen device get an `active` row and an `accent` icon. Every device picker opens its page here.
- Soundboard tiles are `PAD_TILE` high and as many per row as fit at `PAD_MIN_WIDTH`. During playback the tile fills from left to right with `active`, and its key turns `accent`.

## Values
All values are in `src/theme.rs`. Colours come from `pal()`, which returns the palette of the chosen look. The values below are **Graphite** and **Paper**.
- Spacing: 4 (`SMALL`), 6 (`XXS`), 8 (`XS`), 12 (`SM`), 16 (`MD`), 24 (`LG`).
- Heights: title bar 32, row 28, button 26, list row 39, tile 96, rack 96. Knobs 40.
- Dark: `base` #161617, `field` #1e1e1f, `tile` #262627, `hover` #303031, `track` #48484a, `text` #f2f2f0, `light` #c9c8c4, `soft` #9d9c98, `accent` #f2f2f0, `active` #3a3a39, `ink` #212122.
- Light: `base` #e8e7e3, `field` #f2f2f0, `tile` #fbfbfa, `hover` #ffffff, `track` #cfcec9, `text` #212122, `light` #4b4b4d, `soft` #6f6e6b, `accent` #212122, `active` #dcdbd6, `ink` #f6f6f4.

## Building blocks
In `src/ui/view.rs`: `button`, `square` (icon button), `toggle`, `slider`, `fader`, `knob`, `select`, `device`, `label`, `title`, `meter`, `level_meter`. Build new views only from these.
- **Text field** (`text_area`): every input uses it, so caret, mouse selection, **Ctrl+A/C/X/V** and word steps work the same. The selection is `accent` with low opacity.
- **Tooltip** (`tip`, `tip_with` with a key): `active` box with `label` text. Every control without a text gets one, and so do names that may be cut off. Not on controls that already say what they do.
- **Right-click menu** (`popup_view`, rows from `entry`): `hover` box at the pointer, kept inside the window, rows with an icon, `active` on hover. A line in `track` separates groups. Destructive rows sit last, in `danger`. Clips, Market results, desk strips and knobs have one. **•••** opens the same menu.
- **Clip menu**: play, shortcut, the volume slider itself, remove and delete. No second window with the same choices. Only shortcut, removing and deleting open a small dialog. **Enter** confirms it, **Esc** closes it. Only permanent deletion shows the trash can and action name in `danger`, also in the confirmation.
- Soundboard and Market switch between a list and tiles.
- Market: search field like `select` (fill `tile`, height `ROW`, cursor as a 1.5 px `accent` line). Rows like clip tiles (`PAD_HEIGHT`, `tile`, `active` while previewing).
- Dropping: while files are dragged in, `scrim` darkens the app, with a `field` box and a hint in the middle.

## Exceptions
- One divider between the strips and the **Discord** part of the desk, lines between the rows of a settings box and between the groups of a menu. No others.
- Scroll areas have no soft edge yet. GPUI has no masks, so this is still missing.
- Icons: see `docs/ICONS.md`.
