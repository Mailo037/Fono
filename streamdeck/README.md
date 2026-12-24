# Fono for Stream Deck

Install Fono 0.3.1 or later on Windows and open the matching `.streamDeckPlugin` file in Stream Deck 6.5 or later. Confirm installation. Start Fono, then drag an action from **Fono** to a key.

| Action | Press | The key shows |
| --- | --- | --- |
| **Mix** | Starts or stops the Fono mix | Bright when the mix runs |
| **Microphone** | Mutes or unmutes the microphone | Bright when on, red when muted |
| **Monitor** | Turns headphone monitoring on or off | Bright when on |
| **Clip** | Plays one soundboard clip | The clip name, bright with a progress bar while it plays |
| **Stop all** | Stops all clips | Bright while something plays |

Mix, Microphone and Monitor toggle by default. Under **Key** you can make a key only turn on or only turn off. When Fono is closed, every key turns dark and says **Fono off**. Your own key title replaces the word on the key.

For **Clip**, type part of a name and click a match or press Enter. Use ↻ to reload. A moved or deleted file may need to be selected again.

Keys from older versions keep working. With an older Fono, every key says **Fono off**, because that version cannot report its state yet.

Microphone mute affects the Fono mix. Stopping a direct mix can make the original microphone audible again.

The plugin asks the running app on loopback for clip names and its state. It stores the chosen clip and mode in Stream Deck. No audio files are copied.

Run `.\build.ps1 -Plugin` from the repository root with PowerShell 7 and npm to create the package in `dist`.
