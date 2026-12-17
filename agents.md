# Fono – Hinweise für KI-Agenten

Fono ist eine kleine Windows-App: Mikrofon, Mithören und Soundboard. Clips und Stimme-Effekte gehen über einen eigenen Equalizer-APO-Effekt direkt ins Mikrofon.

## Aufbau
- Quellcode in Dokumente\Fono, installierte App in %LOCALAPPDATA%\Programs\Fono, Einstellungen und Clips in %LOCALAPPDATA%\Fono. Keine privaten Daten ins Repository.
- Rust 2024, GPUI 0.3 für die Oberfläche, CPAL/WASAPI für Audio.
- `src/`: App. `src/ui.rs` Zustand, `src/ui/view.rs` Ansicht, `src/theme.rs` Werte, `src/icons.rs` eigene Symbole.
- `src/market.rs` Marktplatz: uwupad.me (JSON-API) und myinstants.com (HTML), Links, Download nach `Clips\`. `src/lang.rs` Sprache: jeder sichtbare Text als `t("Deutsch", "English")`.
- `src/mix.rs` Mixer, `src/engine.rs` Streams, `src/voice.rs` Stimme-Effekte, `src/bus.rs` geteilter Puffer.
- `Direct/`: der Mikrofon-Effekt (`plugin.rs`, eigenes Cargo-Projekt) und die Einrichtungsskripte. `target/package/Direct/FonoDirect.dll` ist das gebaute Ergebnis.
- `fono.json` sind die Einstellungen des Nutzers. Nie überschreiben.

## Bauen und prüfen
- `.\build.ps1 -Test` baut und testet App und Effekt.
- `.\build.ps1 -Preview` startet die App unter target\debug. Mit -Installer entsteht das Windows-Setup unter dist. Fono muss vorher zu sein.
- Ändert sich `src/bus.rs`, `src/voice.rs` oder `Direct/plugin.rs`, braucht der Nutzer danach einmal **Aktualisieren** in der App (Windows-Abfrage).

## Marktplatz prüfen
- `cargo test live_sites -- --ignored` fragt beide Seiten wirklich ab (Internet nötig).

## Prüfen, ob Effekte in anderen Apps ankommen
- `cargo run --example modes -- '{0.0.1.00000000}.{GUID}'` öffnet das Mikrofon im Standard-, Kommunikations- und Roh-Modus und zeigt nur die Lautstärke. Im Roh-Modus läuft Equalizer APO nicht, also auch Fono nicht.
- Discord nutzt den Roh-Modus, wenn dort **Systemeingabeverarbeitung umgehen** an ist.

## Regeln
- Texte in der App immer auf Deutsch und Englisch über `t(…)`, kurz und einfach. Dokus auf Deutsch.
- Vorhören im Marktplatz läuft über `engine::Preview` nur auf dem Kopfhörer, nie ins Mikrofon.
- Oberfläche nach `design.md` bauen. Nur Werte aus `src/theme.rs`.
- Keine Adminrechte außer über den Knopf **Einrichten**.
