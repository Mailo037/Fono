# Fono – Leitfaden für Agenten

Fono ist eine Windows-App für Mikrofon, Mithören, Stimmeffekte und Soundboard. Antworte in der Sprache der fragenden Person. Verwende die Bezeichnungen ihrer Oberfläche. Wenn jemand Hilfe beim Einrichten sucht, beginne mit dem nächsten passenden Schritt in Fono.

## Welche Anleitung passt?

| Anliegen | Einstieg |
| --- | --- |
| Was kann Fono? | [Produkt und Download](README.md) |
| Erste Einrichtung, Discord, kein Ton | [Schritt für Schritt einrichten](SETUP.md) |
| Clips, Tasten, Lautstärke, Effekte | [Bedienung](Anleitung.md) |
| Neue Version installieren | [Updatehilfe](docs/UPDATES.md) |
| Quellcode, Build, Tests | [Entwicklung](docs/DEVELOPMENT.md) und [Audioaufbau](docs/ARCHITECTURE.md) |
| Version für andere veröffentlichen | [Release-Ablauf](PUBLISH.md) |

## Bei Nutzern helfen

1. **Ziel klären.** Lokal hören, in Discord senden oder ein Update installieren? Nutze bereits gezeigte Screenshots und Fehlermeldungen. Falls nötig, frage gezielt nach der Statusanzeige oben und dem Audioweg unter **ⓘ Info**. Die ursprünglich veröffentlichte 0.1.0 kann diesen Dialog noch nicht haben.
2. **Lokal eingrenzen.** Kopfhörer leise stellen. Bei gestopptem Mix einen Soundboard-Clip testen, dann mit **Mithören** die Stimme. Wenn schon das nicht funktioniert, zuerst das betroffene Gerät, Pegel und Stummschaltung prüfen.
3. **Ziel-App prüfen.** Für „Ich höre den Clip, Discord nicht“ zuerst Soundboard und Marktplatz unterscheiden. Die Marktplatz-Vorschau bleibt lokal. **Nur Kopfhörer** bedeutet, dass kein Mix gesendet wird. Bei laufendem Mix den folgenden Weg wählen.
4. **Ergebnis bestätigen.** Im Mikrofontest der Ziel-App außerhalb eines Anrufs Stimme und Soundboard-Clip getrennt prüfen. **Live · Direkt** bestätigt nur die Rückmeldung des Effekts. Ein lokaler Pegel bestätigt keinen Empfang in Discord.
5. **Gezielt nachfassen.** Nenne die erwartete Anzeige und frage bei Misserfolg nach genau dem fehlenden Ergebnis. Gib an, was du selbst geprüft hast und was noch offen ist.

| Beobachtung | Nächste Prüfung |
| --- | --- |
| **Einrichten** bleibt sichtbar | Equalizer APO separat installiert? Physisches Mikrofon im Device Selector unter Aufnahmegeräte aktiv? Vor Installation auf die systemweite Änderung von Protected AudioDG in [SETUP.md](SETUP.md) hinweisen. |
| **Live · Direkt**, nur Stimme in Discord | Dasselbe Mikrofon in beiden Apps wählen. In Discord **Systemeingabeverarbeitung umgehen** ausschalten. Windows-Audioverbesserungen einschalten. Rohmodus umgeht Equalizer APO. |
| Virtuelles Kabel | In Fono und Discord denselben Aufnahmeanschluss wählen, bei VB-CABLE **CABLE Output**. Beide Kabelenden müssen aktiv sein. Die Discord-Automatik gilt nur hier. |
| Stimme oder Clip bricht ab | Noise Gate und Discord-Rauschunterdrückung einzeln prüfen. Nach jedem Schritt erneut testen. |
| Update fehlt | App-Update unter **ⓘ Info** und **Aktualisieren** für den Mikrofoneffekt unterscheiden. Pfad der laufenden EXE prüfen. Die Vorschau installiert keine App-Updates. |

## Nutzerdaten und laufendes Audio schützen

- Installation unter `%LOCALAPPDATA%\Programs\Fono`, Profil unter `%LOCALAPPDATA%\Fono\fono.json`, Downloads unter `%LOCALAPPDATA%\Fono\Clips`. Vorschau und installierte App teilen sich das Profil. **`fono.json` nie überschreiben.** Keine privaten Daten ins Repository.
- Als Diagnose reichen meist Status, Version und Fehlertext. Bei Bedarf lokal `%TEMP%\fono-setup.log` auf den letzten relevanten Fehler prüfen. Benutzernamen, Pfade, Geräte-IDs und Clipnamen vor der Weitergabe entfernen.
- Keine Adminrechte außerhalb der vorgesehenen Einrichtung über **Einrichten**. Fono selbst ohne erhöhte Rechte starten. Keine fremden Equalizer-APO-Konfigurationen ersetzen.
- Ein Neustart unterbricht einen laufenden Mix. **Mix stoppen** kann das Originalmikrofon wieder hörbar machen. Zum sicheren Stummschalten das Gerät oder die Ziel-App verwenden. Für einen Signaltest vorher aktive Gespräche beenden.
- Unterscheide das Aktualisieren einer Installation vom Veröffentlichen eines Releases. Eine Supportanfrage ist kein Auftrag, einen Tag oder ein Release anzulegen.

## Am Code arbeiten

- Rust 2024, GPUI 0.3 und CPAL/WASAPI. In `src/ui.rs` liegt der Zustand, in `src/ui/view.rs` die Ansicht. Oberfläche nach [design.md](design.md) mit Werten aus `src/theme.rs` und Symbolen aus `src/icons.rs`.
- Sichtbare Texte kurz auf Deutsch und Englisch mit `t("Deutsch", "English")` aus `src/lang.rs`. Dokumentation auf Deutsch.
- `src/market.rs` lädt Daten von uwupad.me und Myinstants. Vorhören ausschließlich über `engine::Preview` auf dem Kopfhörer, nie ins Mikrofon.
- `src/mix.rs` mischt, `src/engine.rs` verwaltet Streams, `src/routing.rs` Geräte und Einstellungen. `src/hotkeys.rs` registriert Windows-Kürzel, `src/update.rs` prüft Releases.
- `Direct/` enthält das eigene Cargo-Projekt für den Mikrofoneffekt und die Einrichtungsskripte. Nach Änderungen an `src/bus.rs`, `src/voice.rs` oder `Direct/plugin.rs` den Nutzer auf einmaliges **Aktualisieren** in Fono mit Windows-Abfrage hinweisen.
- `.\build.ps1 -Test` prüft App und Effekt. `.\build.ps1 -Preview` startet die Vorschau, `.\build.ps1 -Installer` baut das Setup unter `dist` und den Effekt unter `target/package/Direct/FonoDirect.dll`. Vorher Fono schließen. Optionale Tests für Marktplatz, Mikrofonmodi, Updates und Testton stehen in der [Entwicklungsanleitung](docs/DEVELOPMENT.md).
