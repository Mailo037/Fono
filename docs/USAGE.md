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

**Default output** at the top of **Settings → Headphones** always plays on the output Windows uses and changes along with it. A virtual cable is never used for this, even if it is the Windows default.

If a device disconnects, the mix and Monitor continue once the same device is back. With **Default output**, Monitor continues on the next output Windows chooses. **Stop mix** ends the waiting. In direct mode, other apps can hear the original microphone for a few seconds after it returns, even if it is muted in Fono.

To mute yourself safely, turn off the microphone on the device or in the target app. To release all audio routes, also stop Monitor and playback, or quit Fono from its icon in the notification area.

## Soundboard

- **Play** – Click a sound or press **1–9** while the soundboard is focused. Pressing again stops the clip. With **Play the new sound over the other**, it starts once more on top instead, up to 32 sounds at a time. **Stop all** or **Esc** ends playback. **Playback** in the **Clips** strip on the left sets whether a click replaces the previous sound, plays both together or only stops the current sound.
- **Search** – Click the search field above the sounds or press **Ctrl+F**. **Enter** plays the first match, **Esc** clears the search. While the field is active, **1–9** type numbers.
- **View** – The icon next to **Add** switches between list and tiles. The tiles fill as many columns as the window has room for. A lighter area shows progress. Fono remembers the view separately for the soundboard and the Market.
- **Import** – Use **Add**, drag files into the window, or copy them in Explorer and press **Ctrl+V**. Local files stay where they are. Supported formats are WAV, MP3, FLAC, Ogg/Vorbis, M4A and AAC. Each file can have at most 64 MiB, 120 seconds and six million mono samples.
- **Shortcuts** – Open **right-click or ••• → Set keyboard shortcut**. Press for example **F8**, **Ctrl+K**, **Alt+7** or **Ctrl+Space**. Confirm with **Save** or Enter. Windows reserves the shortcut even while the window is minimised or closed. Avoid combinations you need in other apps. **Remove shortcut** frees it again.
- **Volume** – The slider in the **right-click or •••** menu sets the volume of one sound, also while it plays. All of them are in **Settings → Soundboard**.
- **Remove** – **Remove from soundboard** removes the entry and its shortcut. The file stays. **Delete file** also deletes the file after you confirm, and is only available for audio files directly inside Fono's `Clips` folder.
- **Restore** – If built-in sounds are missing, use **Restore default sounds** at the end of the board. Your own clips and their shortcuts stay.

## Profiles

Every profile has its own sounds, shortcuts, clip volumes, playback behavior and **Clips** level. Four more things follow a common standard until you want them to differ:

| Group | What it holds | Where to switch |
| --- | --- | --- |
| **Microphone** | Device and level | **Settings → Microphone** |
| **Headphones** | Device and Monitor level | **Settings → Headphones** |
| **Voice** | All effects and tone controls | **Voice** tab |
| **Colours** | Theme and accent colour | **Settings → Colours** |

With two or more profiles, each of these places shows **Own values for …**. Switched off, your changes are the standard for all profiles without own values. Switched on, they apply only to the profile in use. If you switch it off, Fono remembers the own values for the next time. The mix output, mute and whether Monitor is on stay the same for all profiles.

With the direct route, Discord has to use the same microphone. If a profile has another one, change it in Discord too.

The profile in use is shown at the top right. Click it to choose another one, use the arrows next to it, or press **Ctrl+Tab** and **Ctrl+Shift+Tab** in the Fono window. The arrows are hidden in a small window. Switching stops playing sounds. The mix keeps running. Only the shortcuts of the profile in use are active.

Create, rename, copy and delete profiles under **Settings → Profiles**, up to ten. The pencil also lets you choose a symbol or your own picture (PNG, JPG or WebP). Fono keeps a small copy of the picture in `%LOCALAPPDATA%\Fono\Icons`. A new profile starts with the default sounds and your standard values. Deleting a profile keeps your audio files. **Delete file** on a sound removes it from every profile.

## Market

Search uwupad.me and Myinstants together or choose one source. Click a result to preview it and click again to stop. **Add** or **+** downloads the sound to your board.

For a direct link from uwupad.me (`/sound/…`) or Myinstants (`/instant/…`), use **Paste link** or **Ctrl+V**. Links from the browser cannot be dragged into the window like audio files.

## Voice and levels

The desk on the left has one strip each for **Mic**, **Clips** and **Monitor**. Drag a fader up for more. The button under each strip mutes the microphone, stops all clips or turns Monitor on and off. The **Discord** part shows the output level, **Start mix** and what Fono is doing right now.

The voice effects sit as knobs under the soundboard. Drag a knob up or down to set its level, and click its name to turn it on or off. The buttons next to **Voice** are the presets Natural, Deep, High and Robot, and **Reset**. The **Voice** tab has more: volume, pitch, bass, mid and treble, the effects distortion, radio, metallic and reverb, and the presets **Radio** and **Monster**. Right-click a row to reset it. **Save voice** keeps the current effects as your own voice next to the presets, with a name and an icon. The arrow on it opens a menu to rename, replace or delete it. Your voices are available in every profile, up to twelve. The volume is not part of them. Turn on **Monitor** to compare. Effects work while the mix or Monitor is on. You can hear the presets through Monitor too. **Reset** brings back the voice settings you had before choosing the first preset.

| Effect | When it helps |
| --- | --- |
| Noise suppression | Dampens fans and typing. Needs 44.1 or 48 kHz at the microphone and adds about 20 ms of delay. Avoid filtering twice in Discord. |
| Noise gate | Closes while you are not talking. If the start of words is cut off, turn the **Gate** knob down. |
| Compressor | Evens out quiet and loud parts. |
| Hum filter | Reduces low hum and rumble. |
| Bass, Mid, Treble | Raise or lower one part of your voice by up to 12 dB. |
| Distortion | Makes the voice rough. Quiet noise gets louder too, so turn on the noise gate with it. |
| Radio | Cuts lows and highs like a walkie-talkie. |
| Metallic | Makes the voice buzz like a robot. |

Start with a microphone level of 100%. The fader goes up to 500% and amplifies noise too. If the sound distorts, first turn down the microphone itself. If **Update** appears for the microphone effect, confirm the setup so that all effects and levels above 150% get through.

## Window and settings

Right-click opens a menu almost everywhere: on a clip (also through **•••**), on a Market result, on a desk strip and on a voice knob. It holds the actions of that item, such as choosing a device, resetting a level or turning an effect on and off. **Esc** or a click elsewhere closes it.

**?** opens the help with the setup, the steps for your way to Discord and the most common problems. While it is open, Fono keeps checking what is installed, whether the chosen microphone is set up and whether Discord is using the right device. **Check now** looks at once. Discord only counts while its mic test or a call is running. The gear opens the settings. **Done** or **Esc** closes them. The search field at the top, also with **Ctrl+F**, finds a setting by name or by related words such as "autostart", including the voice effects.

Click any level, on the desk too, to type a number. **Enter** applies it, **Esc** cancels.

| Page | What you find there |
| --- | --- |
| **Microphone**, **Headphones** | Device, level, mute, Monitor and a test sound |
| **Mix output** | Cable, direct mix or another output, and Discord auto |
| **Soundboard** | Playback behavior, the volume of all clips and of every single sound |
| **Profiles** | Create, rename, copy and delete profiles |
| **Colours** | Six dark and four light themes and the accent colour, from the palette, any hue or a hex code such as `#7FC4FF`. Fono makes a code lighter or darker if it would be hard to see in the theme. **Graphite** is the default. |
| **General** | Language, whether Fono starts when you sign in, and whether it keeps running when closed. Until you choose a language, Fono follows Windows. |
| **About Fono** | Version, build, audio route, update check and the link to GitHub |

The device buttons on the desk open the matching page.

**X** closes only the window. Fono keeps running in the notification area next to the clock, possibly behind the **^** arrow: the mix, Monitor, soundboard shortcuts, Discord auto and Stream Deck keep working. Click the icon or start Fono again to bring the window back. To quit, right-click the icon and choose **Quit**. If **X** should quit Fono, turn off **Keep running when closed** under **Settings → General**.

Hover over Fono in the Windows taskbar. Below the preview, click the microphone to mute your voice in the mix or the headphones to hear yourself. A slash means that switch is off. Click the power symbol to start the mix or the waveform to stop it. The square stops all clips.

Fono stores devices, levels, switches, shortcuts and file paths in `%LOCALAPPDATA%\Fono\fono.json` and keeps a copy in `fono.backup.json`. If the settings are damaged, Fono loads the copy and keeps the damaged file as `fono.damaged-1.json`. Downloads are next to it in `Clips`. If you had started the mix manually or turned on Monitor, they can open the microphone again on the next launch. Single sounds never start by themselves. Fono does not record a microphone track.
