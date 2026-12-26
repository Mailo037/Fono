# Changelog

## 0.4.2 – 2026-12-26

- **Taskbar controls:** Hover over Fono in the Windows taskbar to mute your microphone, switch Monitor or the mix on and off, or stop all clips.
- **Default output:** Under **Settings → Headphones**, Fono can always play on the output Windows uses and changes along with it. A virtual cable is never used for this.

## 0.4.1 – 2026-12-24

- **Microphone setup works on every Windows:** **Set up** stopped at once on a fresh Windows, because Windows blocks scripts by default. Fono now starts its own setup regardless of that setting.
- **Fresh Equalizer APO:** The example that Equalizer APO installs in `config.txt` no longer stops the setup. It still applies to playback, your microphone stays free of it. Your own filters stay untouched, and Fono now says which line to add.
- **Interrupted setup:** A setup that was cancelled halfway can be repeated. Work and school accounts (Entra ID) are supported.
- **Video per step:** The setup shows short clips for installing Equalizer APO, setting up the microphone and starting the mix, in German and English. They are part of the app and play offline.
- **Stream Deck:** Actions and settings appear in English, or in German if Stream Deck runs in German.

## 0.4.0 – 2026-12-22

Profiles, a separate Voice tab, colour themes and completely new settings.

- **In the background:** X only closes the window. Fono keeps running next to the clock. Right-click the icon to quit. You can turn this off under **Settings → General**.
- **Profiles:** Own sounds and shortcuts, and if you like also an own microphone, headphones, voice and colours. Switch at the top right or with **Ctrl+Tab**. Your previous settings become the first profile.
- **Voice:** Bass, mids, treble, distortion, radio and metallic, plus new presets and your own saved voices.
- **Settings:** A page of their own with search, help and **Start when I sign in**.
- **Colours:** Ten themes and a free accent colour, also as a hex code.
- **Setup:** Step by step. Fono checks by itself whether the cable, Equalizer APO and the microphone effect are ready and whether Discord uses the right device.
- **Soundboard:** Search with **Ctrl+F**, volume directly in the menu and also during playback. Click a number to type a value.
- **Mix output:** Other outputs can be chosen too.

After the update: with the direct way through the microphone, click **Update** once and confirm the Windows prompt. For the Stream Deck, open `Fono-0.4.0.streamDeckPlugin`.

Known limits: Fono 0.3.1 and older do not know profiles, saved voices and colours and delete them when saving. If a profile with the direct way has another microphone, it must be changed in Discord too.

## 0.3.1 – 2026-12-22

- Mix and Monitor continue by themselves once a lost microphone, cable or pair of headphones is back. **Stop mix** ends the waiting.
- The Stream Deck keys show live what Fono is doing. They need Fono 0.3.1.
- Settings are backed up and restored after damage. Clips with small damage still play.

Known limit: in direct mode, other apps can hear the original microphone for a few seconds after it returns, even if it is muted in Fono.

## 0.3.0 – 2026-12-21

- New desk design with faders for mic, clips and monitor, knobs for voice effects, the colours of the new app icon in dark and light, and the Geist font.
- Right-click menus for clips, Market, desk and knobs.
- Better Stream Deck actions and icons.

## 0.2.4 – 2026-12-20

- Stream Deck actions split up, Fono icons corrected and clip configuration simplified.

## 0.2.3 – 2026-12-20

- Fixes the installation of the Stream Deck plugin.

## 0.2.2 – 2026-12-20

- Stream Deck plugin and local control of Fono.

## 0.2.1 – 2026-12-19

- Up to 32 voices at the same time. A clip can overlap itself.
- The first launch prefers an installed virtual cable. The setup has its own Discord step and starts the mix only at the end.
- Guides in English.

## 0.2.0 – 2026-12-19

- Pitch, echo and voice presets, also audible with **Monitor**.
- Choose whether a click replaces the previous sound, plays several together or only stops the running one.
- Headphone output is left out of Windows process recordings such as Discord screen sharing.

## 0.1.2 – 2026-12-18

- See the [full list of changes](https://github.com/Mailo037/Fono/compare/v0.1.1...v0.1.2).

## 0.1.1 – 2026-12-17

- Fixes the crash when opening the Market filters. The installer includes the Visual C++ runtime.
- Search both Market sources together, filter and sort.
- Separate list and tile views, progress on every playing sound, restorable default sounds.
- Automatic check for updates.

## 0.1.0 – 2026-12-17

- First version: soundboard with global shortcuts and Market, microphone, monitoring and voice effects.
