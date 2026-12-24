# Set up Fono

[Product](README.md) · [Usage](docs/USAGE.md) · [Troubleshooting](docs/TROUBLESHOOTING.md) · [Updates](docs/UPDATES.md)

On first launch, Fono opens a step-by-step setup. Choose your headphones and play the **Ping**, choose your microphone and test your voice, then choose how your mix reaches Discord. **Continue** or **Enter** moves on, **Skip setup** takes you straight to the soundboard. **? → Start** runs it again later.

## 1. Install and test locally

1. Download `Fono-X.Y.Z-Setup-x64.exe` for Windows 10 or 11 (x64) from [GitHub Releases](https://github.com/Mailo037/Fono/releases/latest). The first installer is unsigned, so Windows may show "Unknown publisher". The [checksum](docs/UPDATES.md#check-the-download) helps you verify the download.
2. Install Fono for your Windows account and start it from the Start menu. If you have an old portable version, read [Move from a portable version](#move-from-a-portable-version) before the first launch.
3. Choose your microphone and headphones. Start with a low headphone volume. Leave the mix off and click **Ping** or one of your own clips in the soundboard. You should hear the sound only on your headphones.
4. Turn on **Monitor** and say something. If you hear yourself, the microphone and local output work. Turn Monitor off again if you don't need it.

For local playback you are done. For voice chat you need one of the two routes below.

On the very first launch Fono picks the route itself. If VB-CABLE or Virtual Audio Cable is already installed, Fono uses the cable and turns on **Discord auto**. Otherwise it uses **Same as mic**. You can switch at any time in the **Discord** row. Fono does not change existing settings here.

Click the device in the **Discord** part to open **Settings → Mix output**. It lists every physical microphone under **Straight into the mic**, which is the **Same as mic** route, then your cables and **Other outputs**. Other outputs only play the mix, for example on speakers or into a program such as Voicemod. Discord cannot choose them as an input. The headphones you use in Fono cannot be chosen, because that would cause feedback.

| Route | Good for you if |
| --- | --- |
| **Same as mic** (2A) | you want to keep your normal microphone in Discord. Needs Equalizer APO. |
| **CABLE Output** (2B) | you already have VB-CABLE or don't want to install Equalizer APO. |

## 2A. Directly through your microphone

In Fono, **Video** next to a step shows it as a short clip in the language of the app.

**Before installing** – The official unsigned installer of [Equalizer APO 1.4.2](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) turns off the protection of the Windows audio process (Protected AudioDG) system-wide. This can affect protected media. The change stays after you close Fono. Uninstalling Equalizer APO the normal way removes the setting. Back up any existing filters. Fono does not overwrite anyone else's main configuration.

1. Install Equalizer APO separately. Its installer ends with the **Device Selector**. Tick your microphone under **Capture devices** there and restart Windows if asked. In Fono, choose your physical microphone at the top and under **Settings → Mix output** the same microphone under **Straight into the mic**. Both rows then show the same device name.
2. If **Set up** appears, click it and confirm the Windows prompt for Fono Direct. The app itself runs with normal user rights.
3. If the **Device Selector** appears, tick only the physical microphones you want under **Capture devices**. Leave playback devices and virtual cables unticked. Confirm with **OK**, wait for the device test and close the dialogs. Sound may drop out briefly.
4. Click **Start mix** if needed. **Live · Direct** means the microphone effect is responding. In Discord, choose the same physical microphone under **Voice & Video → Input Device**. Turn off **Bypass System Audio Input Processing**.
5. Repeat the setup when you switch to a new microphone. If Fono shows **Update** for the microphone effect, click it once and confirm the Windows prompt.

## 2B. Through a virtual cable

Choose the same recording device in the **Discord** row and in the target app. Fono opens the matching playback side by itself. This route does not need Equalizer APO.

| Cable | Input device in Fono and Discord | Fono's output |
| --- | --- | --- |
| [VB-CABLE](https://vb-audio.com/Cable/) | CABLE Output | CABLE Input |
| [Virtual Audio Cable](https://vac.muzychenko.net/en/) | Line 1 | Line 1 |

When you switch from **Same as mic** to a cable, Fono turns on **Discord auto**: the mix starts as soon as Discord uses the cable. For games, click **Start mix**. Keep the cable free for Fono, because other programs on the same cable can be heard too.

You can turn off Discord auto in the **Discord** row's menu. It detects active sessions of Discord, PTB and Canary on the desktop. If the direct effect is missing, Fono never switches to the cable by itself.

## 3. Check it in voice chat

Open the target app's microphone test outside a call. Speak, then play a clip **from the soundboard**. Check that both arrive. Previews in the Market always stay local. Other apps that use the same input with audio effects can also receive the direct mix.

Something missing? See [Troubleshooting](docs/TROUBLESHOOTING.md).

**Stop mix** ends the mixing. In direct mode, other apps then get the original microphone signal again. To mute yourself safely, use Discord or the microphone itself.

## Move from a portable version

Close both apps. After installing and before the first launch, run `.\installer\Migrate.ps1` in the source folder with PowerShell 7. The default source is `Documents\Fono`. Use `-Source` for another folder. If a target profile already exists, the move stops. Keep both profiles and check them separately.

## Uninstall

Remove Fono under **Windows → Apps → Installed apps**. Settings and downloaded clips in `%LOCALAPPDATA%\Fono` are kept. Fono Direct and Equalizer APO are managed separately. To turn off only the autostart, use **Settings → General → Start when I sign in**.
