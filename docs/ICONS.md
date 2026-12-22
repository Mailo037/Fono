# Icons

The custom SVGs in `src/icons.rs` use a 24 × 24 grid, a stroke width of 1.85 and round ends and corners. Play and stop are filled shapes. On switches, the accent-coloured right position marks the active state. The gear opens the settings. The app icon (light rounded tile with dark five-bar waveform) lives in `assets/fono.png` (512 × 512) and `assets/fono.ico` (16 to 256 pixels) and is embedded directly in the title bar, the Welcome dialog and the About page via `app_icon`.

Market (bag), search, link, download, keyboard, minus in a square, trash can and arrow follow the same rules. Device icons depend on the device: microphone, webcam, headset, speaker, monitor, cable or another program. `Endpoint::classify` in `src/routing.rs` decides.

Labelled rows use 16-pixel icons, window buttons 14 pixels. Geometry, colours and type are in `src/theme.rs`. Compare new icons with their neighbours in the running app at 100 and 150 percent.
