# Fono aktualisieren

Öffne **ⓘ Info → Nach Updates suchen**. Dort siehst du die laufende Version und das Ergebnis der Prüfung. Die installierte App prüft außerdem beim Start und alle zwölf Stunden das [neueste stabile GitHub-Release](https://github.com/Mailo037/Fono/releases/latest).

- **Kein Update verfügbar** – Es wurde kein neueres passendes stabiles Windows-Paket gefunden.
- **Update verfügbar** – Die installierte App lädt das Paket nach `%LOCALAPPDATA%\Fono\Updates`. Beende laufende Anrufe vor **Installieren und neu starten**. Der Mix wird unterbrochen. Das Kreuz schließt den Hinweis bis zur nächsten Prüfung.
- **Prüfung fehlgeschlagen** – Fono bleibt nutzbar. Prüfe den Internetzugang und versuche es erneut. Bei Bedarf lade den Installer manuell herunter.
- **Entwicklungsversion** – Außerhalb von `%LOCALAPPDATA%\Programs\Fono\Fono.exe` ist die manuelle Abfrage möglich. Automatische Prüfung, Download und Installation bleiben der installierten App vorbehalten.

Die ursprünglich veröffentlichte **0.1.0** hat keinen Updater. Fehlt der Knopf, lade den nächsten Installer von GitHub herunter und starte ihn nach dem Schließen von Fono. Einstellungen und Clips bleiben erhalten.

## Download prüfen

Lade die EXE und ihre `.sha256`-Datei in denselben Ordner. Ersetze die Beispielversion und vergleiche in PowerShell die Prüfsummen.

```powershell
$name = 'Fono-0.1.0-Setup-x64.exe'
$expected = ((Get-Content -LiteralPath "$name.sha256" -Raw).Trim() -split '\s+')[0]
(Get-FileHash -LiteralPath $name -Algorithm SHA256).Hash -eq $expected
```

Bei `False` oder einem Fehler den Installer nicht starten. Der eingebaute Updater prüft Größe und SHA-256 anhand der GitHub-Daten. Eine Prüfsumme vom selben Anbieter ersetzt keine unabhängige Herausgebersignatur.

GitHub erhält bei der Prüfung die IP-Adresse und Fono-Version. Einstellungen, Gerätenamen und Clips werden nicht übertragen.

[Einrichtung](../SETUP.md) · [Release veröffentlichen](https://github.com/Mailo037/Fono/blob/main/PUBLISH.md)
