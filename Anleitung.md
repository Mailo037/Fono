# Fono im Alltag

[Erste Einrichtung und Fehlersuche](SETUP.md) · [Updates](docs/UPDATES.md)

## Was hören die anderen?

| Aktion | Wirkung |
| --- | --- |
| **Mithören** | Du hörst deine Stimme auf dem gewählten Kopfhörer. Das ändert den laufenden Mix für andere nicht. Windows-Prozess-Aufnahmen wie die Bildschirmübertragung mit Ton in Discord blenden diesen Ton automatisch aus. |
| **Soundboard** | Bei aktivem Mix geht der Clip in den gewählten Audioweg. Bei gestopptem Mix hörst nur du ihn. |
| **Marktplatz** | Vorhören läuft immer nur auf deinem Kopfhörer. |
| **Mikrofon ausschalten** | Schaltet deine Stimme im aktiven Mix stumm. Clips laufen weiter. |
| **Mix stoppen** | Beendet die Zumischung. Im Direktmodus hören andere Apps wieder das Originalmikrofon. |

Für eine sichere Stummschaltung schalte das Mikrofon am Gerät oder in der Ziel-App aus. Um alle Audiowege freizugeben, beende auch das Mithören und die Wiedergabe oder schließe Fono.

## Soundboard

- **Abspielen** – Klicke einen Sound an oder drücke im fokussierten Soundboard **1–9**. Erneutes Drücken stoppt den Clip. Bis zu acht Sounds können gleichzeitig laufen, wenn du das so einstellst. **Alle stoppen** oder **Esc** beendet die Wiedergabe. Über **Abspielen** neben den Tabs legst du fest, ob ein Klick den vorherigen Sound ablöst, beide zusammen laufen oder nur der laufende Sound stoppt.
- **Ansicht** – Das Symbol neben **+ Clip** wechselt zwischen Liste und Kacheln. Die grüne Fläche zeigt den Fortschritt. Fono merkt sich die Ansicht für Soundboard und Marktplatz getrennt.
- **Import** – Nutze **+ Clip**, ziehe Dateien ins Fenster oder kopiere sie im Explorer und drücke **Strg+V**. Lokale Dateien bleiben am ursprünglichen Ort. Unterstützt werden WAV, MP3, FLAC, Ogg/Vorbis, M4A und AAC. Pro Datei gelten maximal 64 MiB, 120 Sekunden und sechs Millionen Mono-Samples.
- **Kürzel** – Öffne **Rechtsklick oder ••• → Tastenkürzel festlegen**. Drücke z. B. **F8**, **Strg+K**, **Alt+7** oder **Strg+Leertaste**. Bestätige mit **Speichern** oder der Eingabetaste. Windows reserviert das Kürzel auch bei minimiertem Fenster. Vermeide Kombinationen, die du in anderen Apps brauchst. **Kürzel entfernen** gibt sie frei.
- **Entfernen** – **Vom Soundboard entfernen** entfernt den Eintrag und sein Kürzel. Die Datei bleibt erhalten. **Datei löschen** löscht nach Bestätigung auch die Datei und steht nur für Audiodateien direkt im Fono-Ordner `Clips` zur Verfügung.
- **Zurückholen** – Fehlen eingebaute Sounds, findest du am Ende des Boards **Standardsounds wiederherstellen**. Eigene Clips und ihre Kürzel bleiben erhalten.

## Marktplatz

Suche auf uwupad.me und Myinstants zusammen oder wähle eine Quelle. Klicke einen Treffer zum Vorhören an und noch einmal zum Stoppen. **Hinzufügen** oder **+** lädt den Sound in dein Board.

Für einen direkten Link von uwupad.me (`/sound/…`) oder Myinstants (`/instant/…`) nutze **Link einfügen** oder **Strg+V**. Links aus dem Browser lassen sich nicht wie Audiodateien ins Fenster ziehen.

## Stimme und Pegel

Öffne **Stimme** und schalte **Mithören** zum Vergleichen ein. Die Effekte wirken bei aktivem Mix oder Mithören.
Die Presets sind auch beim Mithören hörbar. **Zurücksetzen** stellt die Stimmeinstellungen wieder her, die vor dem ersten gewählten Preset aktiv waren.

| Effekt | Wann er hilft |
| --- | --- |
| Rauschunterdrückung | Dämpft Lüfter und Tippen. Benötigt 44,1 oder 48 kHz am Mikrofon und fügt rund 20 ms Verzögerung hinzu. Vermeide doppelte Filterung in Discord. |
| Noise Gate | Schließt in Sprechpausen. Fehlen Wortanfänge, ziehe den Regler nach links. |
| Kompressor | Gleicht leise und laute Stellen an. |
| Brummfilter | Reduziert tiefes Brummen und Rumpeln. |

Starte bei 100 % Mikrofonpegel. Der Regler reicht bis 500 % und verstärkt auch Rauschen. Bei Verzerrungen zuerst am Mikrofon selbst leiser stellen. Wenn **Aktualisieren** für den Mikrofoneffekt erscheint, bestätige die Einrichtung, damit alle Effekte und Pegel über 150 % ankommen.

## Fenster und Einstellungen

**?** öffnet die Hilfe, **ⓘ** zeigt Version, Build, Audioweg und die Updateprüfung. **DE/EN** wechselt die Sprache. Ohne eigene Auswahl folgt Fono der Windows-Sprache.

Fono speichert Geräte, Pegel, Schalter, Tastenkürzel und Dateipfade unter `%LOCALAPPDATA%\Fono\fono.json`. Downloads liegen daneben in `Clips`. Ein zuvor manuell gestarteter Mix und Mithören können das Mikrofon beim nächsten Start wieder öffnen. Einzelne Sounds starten nicht von selbst. Fono zeichnet keine Mikrofonspur auf.
