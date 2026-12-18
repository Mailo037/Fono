# Fono einrichten

## Nach der Installation

Beim ersten Start öffnet Fono automatisch einen kurzen Assistenten. Wähle Kopfhörer und Mikrofon, spiele den **Ping** ab und teste anschließend **Mithören**. Über **Überspringen** wechselst du direkt zum Soundboard. Über **?** lässt sich die Anleitung später erneut öffnen.

[Produkt](README.md) · [Bedienung](Anleitung.md) · [Updates](docs/UPDATES.md)

## 1. Installieren und lokal testen

1. Lade unter [GitHub Releases](https://github.com/Mailo037/Fono/releases/latest) die Datei `Fono-X.Y.Z-Setup-x64.exe` für Windows 10 oder 11 (x64) herunter. Der erste Installer ist unsigniert. Windows kann „Unbekannter Herausgeber“ anzeigen. Die [Prüfsumme](docs/UPDATES.md) hilft dir, den Download zu prüfen.
2. Installiere Fono für dein Windows-Konto und starte es über das Startmenü. Bei einer alten portablen Version lies vor dem ersten Start den Abschnitt [Umstieg](#umstieg).
3. Wähle dein Mikrofon und deine Kopfhörer. Beginne mit niedrigem Kopfhörerpegel. Lass den Mix aus und klicke im Soundboard auf **Ping** oder einen eigenen Clip. Du solltest den Sound nur auf dem Kopfhörer hören.
4. Schalte **Mithören** ein und sprich kurz. Wenn du dich hörst, funktionieren Mikrofon und lokale Ausgabe. Schalte Mithören nach Bedarf wieder aus.

Für den Sprachchat brauchst du einen der beiden folgenden Wege. Für lokale Wiedergabe bist du fertig.

## 2A. Direkt über dein Mikrofon

**Vor der Installation** – Der offizielle unsignierte Installer von [Equalizer APO 1.4.2](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) deaktiviert den Schutz des Windows-Audioprozesses (Protected AudioDG) systemweit. Das kann geschützte Medien betreffen. Die Änderung bleibt nach dem Schließen von Fono bestehen. Die reguläre Deinstallation von Equalizer APO entfernt die Einstellung. Sichere vorhandene Filter. Fono überschreibt keine fremde Hauptkonfiguration.

1. Installiere Equalizer APO separat. Wähle in Fono oben dein physisches Mikrofon und in der Zeile **Discord → Wie Mikrofon**. Beide Zeilen zeigen anschließend denselben Gerätenamen.
2. Falls **Einrichten** erscheint, klicke darauf und bestätige die Windows-Abfrage für Fono Direct. Die App selbst läuft mit normalen Benutzerrechten.
3. Wenn der **Device Selector** erscheint, markiere unter **Aufnahmegeräte** nur die gewünschten physischen Mikrofone. Lass Wiedergabegeräte und virtuelle Kabel frei. Bestätige mit **OK**, warte den Gerätetest ab und schließe die Dialoge. Der Ton kann kurz aussetzen.
4. Klicke bei Bedarf auf **Mix starten**. **Live · Direkt** zeigt, dass der Mikrofoneffekt antwortet. Wähle in Discord unter **Sprach- und Videochat → Eingabegerät** dasselbe physische Mikrofon. Schalte **Systemeingabeverarbeitung umgehen** aus.
5. Wiederhole die Einrichtung beim Wechsel auf ein neues Mikrofon. Zeigt Fono **Aktualisieren** für den Mikrofoneffekt, klicke einmal darauf und bestätige die Windows-Abfrage.

## 2B. Über ein virtuelles Kabel

Wähle in der Zeile **Discord** und in der Ziel-App denselben Aufnahmeanschluss. Fono öffnet automatisch die passende Wiedergabeseite. Für diesen Weg brauchst du kein Equalizer APO.

| Kabel | Eingabegerät in Fono und Discord | Ausgabe von Fono |
| --- | --- | --- |
| [VB-CABLE](https://vb-audio.com/Cable/) | CABLE Output | CABLE Input |
| [Virtual Audio Cable](https://vac.muzychenko.net/en/) | Line 1 | Line 1 |

Starte den Mix. Halte das Kabel für Fono frei, denn andere Programme auf demselben Kabel können ebenfalls hörbar sein. Die optionale Discord-Automatik erkennt aktive Sitzungen von Discord, PTB und Canary auf dem Desktop. Fono wechselt bei einem fehlenden Direkt-Effekt nie automatisch zum Kabel.

## 3. Im Sprachchat prüfen

Öffne den Mikrofontest der Ziel-App außerhalb eines Anrufs. Sprich und spiele dann einen Clip **vom Soundboard** ab. Prüfe, ob beides im Test ankommt. Das Vorhören im Marktplatz bleibt immer lokal. Auch andere Apps, die denselben Eingang mit Audioeffekten nutzen, können den Direktmix empfangen.

| Symptom | Nächster Schritt |
| --- | --- |
| Lokal bleibt alles stumm | Kopfhörer auswählen, Clippegel prüfen und Geräte im Auswahlmenü aktualisieren. |
| Nur die Stimme fehlt | Mikrofon-Schalter, Pegel und Windows-Mikrofonzugriff prüfen. Mit 100 % beginnen. |
| „Nur Kopfhörer“ | **Mix starten**. Mithören allein sendet keinen Mix. |
| „Einrichten“ bleibt sichtbar | Equalizer APO und das ausgewählte Aufnahmegerät im Device Selector prüfen. |
| „Live · Direkt“, aber Discord hört nur die Stimme | Eingabegerät vergleichen, Windows-Audioverbesserungen einschalten und die Umgehung in Discord ausschalten. Rohmodus und exklusiver Zugriff können Effekte umgehen. |
| Clips brechen ab | Rauschunterdrückung und automatische Eingangsverstärkung in Discord testweise ausschalten. |
| Kabel fehlt | Beide Kabelenden aktivieren und die Geräteliste aktualisieren. Nur vollständige, eindeutige Paare erscheinen. |
| Mithören ist verzögert | Zum Vergleich kabelgebundene oder USB-Kopfhörer verwenden. |

**Mix stoppen** beendet die Zumischung. Beim Direktmodus liefert das Mikrofon anderen Apps dann wieder das Originalsignal. Für eine sichere Stummschaltung nutze Discord oder das Mikrofon selbst.

## Umstieg

Bei einer portablen Installation beide Apps schließen. Starte nach der Installation vor dem ersten Öffnen im Quellordner mit PowerShell 7 `.\installer\Migrate.ps1`. Die Quelle ist standardmäßig `Dokumente\Fono`. Ein anderer Ordner lässt sich mit `-Source` angeben. Bei vorhandenem Zielprofil bricht die Übernahme ab. Behalte beide Profile und prüfe sie getrennt.

## Deinstallation

Entferne Fono über **Windows → Apps → Installierte Apps**. Einstellungen und heruntergeladene Clips unter `%LOCALAPPDATA%\Fono` bleiben erhalten. Fono Direct und Equalizer APO werden getrennt verwaltet. Um nur den Autostart abzuschalten, entferne die Verknüpfung `Fono.lnk` aus `shell:startup`.
