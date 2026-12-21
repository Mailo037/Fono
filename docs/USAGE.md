# Using Fono

[Setup](../SETUP.md) · [Troubleshooting](TROUBLESHOOTING.md) · [Updates](UPDATES.md)

## What do others hear?

| Action | Effect |
| --- | --- |
| **Monitor** | You hear your voice on the selected headphones. This does not change the running mix for others. Windows process captures, such as Discord screen sharing with sound, leave this audio out automatically. |
| **Soundboard** | With the mix running, the clip goes to the selected audio route. With the mix stopped, only you hear it. |
| **Market** | Previews only ever play on your headphones. |
| **Turn off microphone** | Mutes your voice in the running mix. Clips keep playing. |
| **Stop mix** | Ends the mixing. In direct mode, other apps hear the original microphone again. |

If a device disconnects, the mix and Monitor continue once the same device is back. **Stop mix** ends the waiting. In direct mode, other apps can hear the original microphone for a few seconds after it returns, even if it is muted in Fono.

To mute yourself safely, turn off the microphone on the device or in the target app. To release all audio routes, also stop Monitor and playback, or close Fono.

## Soundboard

- **Play** – Click a sound or press **1–9** while the soundboard is focused. Pressing again stops the clip. With **Play the new sound over the other**, it starts once more on top instead, up to 32 sounds at a time. **Stop all** or **Esc** ends playback. **Playback** in the **Clips** strip on the left sets whether a click replaces the previous sound, plays both together or only stops the current sound.
- **View** – The icon next to **Add** switches between list and tiles. The tiles fill as many columns as the window has room for. A lighter area shows progress. Fono remembers the view separately for the soundboard and the Market.
- **Import** – Use **Add**, drag files into the window, or copy them in Explorer and press **Ctrl+V**. Local files stay where they are. Supported formats are WAV, MP3, FLAC, Ogg/Vorbis, M4A and AAC. Each file can have at most 64 MiB, 120 seconds and six million mono samples.
- **Shortcuts** – Open **right-click or ••• → Set keyboard shortcut**. Press for example **F8**, **Ctrl+K**, **Alt+7** or **Ctrl+Space**. Confirm with **Save** or Enter. Windows reserves the shortcut even while the window is minimised. Avoid combinations you need in other apps. **Remove shortcut** frees it again.
- **Remove** – **Remove from soundboard** removes the entry and its shortcut. The file stays. **Delete file** also deletes the file after you confirm, and is only available for audio files directly inside Fono's `Clips` folder.
- **Restore** – If built-in sounds are missing, use **Restore default sounds** at the end of the board. Your own clips and their shortcuts stay.

## Market

Search uwupad.me and Myinstants together or choose one source. Click a result to preview it and click again to stop. **Add** or **+** downloads the sound to your board.

For a direct link from uwupad.me (`/sound/…`) or Myinstants (`/instant/…`), use **Paste link** or **Ctrl+V**. Links from the browser cannot be dragged into the window like audio files.

## Voice and levels

The desk on the left has one strip each for **Mic**, **Clips** and **Monitor**. Drag a fader up for more. The button under each strip mutes the microphone, stops all clips or turns Monitor on and off. The **Discord** part shows the output level, **Start mix** and what Fono is doing right now.

The voice effects sit as knobs under the soundboard. Drag a knob up or down to set its level, and click its name to turn it on or off. The buttons next to **Voice** are the presets Natural, Deep, High and Robot, and **Reset**. Turn on **Monitor** to compare. Effects work while the mix or Monitor is on. You can hear the presets through Monitor too. **Reset** brings back the voice settings you had before choosing the first preset.

| Effect | When it helps |
| --- | --- |
| Noise suppression | Dampens fans and typing. Needs 44.1 or 48 kHz at the microphone and adds about 20 ms of delay. Avoid filtering twice in Discord. |
| Noise gate | Closes while you are not talking. If the start of words is cut off, turn the **Gate** knob down. |
| Compressor | Evens out quiet and loud parts. |
| Hum filter | Reduces low hum and rumble. |

Start with a microphone level of 100%. The fader goes up to 500% and amplifies noise too. If the sound distorts, first turn down the microphone itself. If **Update** appears for the microphone effect, confirm the setup so that all effects and levels above 150% get through.

## Window and settings

Right-click opens a menu almost everywhere: on a clip (also through **•••**), on a Market result, on a desk strip and on a voice knob. It holds the actions of that item, such as choosing a device, resetting a level or turning an effect on and off. **Esc** or a click elsewhere closes it.

**?** opens the help. **ⓘ** shows the version, build, audio route and update check. The sun or moon button switches between the dark and the light look. Dark is the default. **DE/EN** switches the language. Until you choose one, Fono follows the Windows language.

Fono stores devices, levels, switches, shortcuts and file paths in `%LOCALAPPDATA%\Fono\fono.json` and keeps a copy in `fono.backup.json`. If the settings are damaged, Fono loads the copy and keeps the damaged file as `fono.damaged-1.json`. Downloads are next to it in `Clips`. If you had started the mix manually or turned on Monitor, they can open the microphone again on the next launch. Single sounds never start by themselves. Fono does not record a microphone track.
