# Update Fono

Open **Settings (gear) → About Fono → Check for updates**. It shows the running version and the result of the check. The installed app also checks the [latest stable GitHub release](https://github.com/Mailo037/Fono/releases/latest) at launch and every twelve hours.

- **No update available** – No newer matching stable Windows package was found.
- **Update available** – The installed app downloads the package to `%LOCALAPPDATA%\Fono\Updates`. End any calls before you click **Install and restart**, because the mix is interrupted. The cross hides the notice until the next check.
- **Check failed** – You can keep using Fono. Check your internet connection and try again. If needed, download the installer manually.
- **Development version** – Outside `%LOCALAPPDATA%\Programs\Fono\Fono.exe` you can check manually. Automatic checks, downloads and installation only work in the installed app.

The originally released **0.1.0** has no updater. If the button is missing, download the next installer from GitHub, quit Fono and run it. Settings and clips are kept.

## Check the download

Download the EXE and its `.sha256` file into the same folder. Replace the example version and compare the checksums in PowerShell.

```powershell
$name = 'Fono-0.1.0-Setup-x64.exe'
$expected = ((Get-Content -LiteralPath "$name.sha256" -Raw).Trim() -split '\s+')[0]
(Get-FileHash -LiteralPath $name -Algorithm SHA256).Hash -eq $expected
```

If you get `False` or an error, do not run the installer. The built-in updater checks size and SHA-256 against GitHub's data. A checksum from the same provider does not replace an independent publisher signature.

During the check, GitHub receives your IP address and Fono version. Settings, device names and clips are not sent.

[Setup](../SETUP.md) · [Publish a release](https://github.com/Mailo037/Fono/blob/main/PUBLISH.md)
