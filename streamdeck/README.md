# Fono for Stream Deck

Install Fono 0.3.0 or later on Windows and open the matching `.streamDeckPlugin` file in Stream Deck 6.5 or later. Confirm installation. Start Fono, then drag an action from **Fono** to a key.

- **Clip abspielen** opens a searchable list of soundboard clips. Type part of a name and click a match or press Enter. Use ↻ to reload. A moved or deleted file may need to be selected again.
- **Clips stoppen** stops all soundboard clips.
- **Mithören** controls headphone monitoring. Each of monitoring, microphone and mix has separate on, off and toggle actions.

Microphone mute affects the Fono mix. Stopping a direct mix can make the original microphone audible again.

The plugin requests names and identifiers from the running app on loopback. It stores the chosen name and key in Stream Deck. No audio files are copied.

Run `.\build.ps1 -Plugin` from the repository root with PowerShell 7 and npm to create the package in `dist`.
