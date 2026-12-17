# Fono für Windows

Mikrofon, Mithören, Stimmeffekte und ein Soundboard mit globalen Tastenkürzeln für Windows 10 und 11 (x64).

**[Windows-Installer herunterladen](https://github.com/Mailo037/Fono/releases/latest)** · [Anleitung](Anleitung.md)

Starte die Setup-Datei aus dem Release. Der Installer richtet Fono für dein Windows-Konto ein. Die erste Version ist unsigniert. Windows kann deshalb „Unbekannter Herausgeber“ anzeigen. Vergleiche bei Bedarf die Ausgabe von `Get-FileHash .\Fono-0.1.0-Setup-x64.exe` mit der beiliegenden `.sha256`-Datei.

- Programm und Deinstallation liegen in `%LOCALAPPDATA%\Programs\Fono`.
- Einstellungen und Downloads liegen in `%LOCALAPPDATA%\Fono\fono.json` und `%LOCALAPPDATA%\Fono\Clips`. Updates und Deinstallation lassen sie bestehen. Lokale Audiodateien werden an ihrem ursprünglichen Ort verknüpft.
- Beim Umstieg von der portablen Version beide Apps schließen und vor dem ersten Start `./installer/Migrate.ps1` mit PowerShell 7 ausführen. Standardquelle ist `Dokumente\Fono`. Mit `-Source` kannst du einen anderen Ordner angeben. Ein vorhandenes Zielprofil bleibt unberührt.
- Die Windows-Einstellungen unter **Apps → Installierte Apps** entfernen Fono. Der optionale Mikrofoneffekt und Equalizer APO werden getrennt verwaltet.

## Kurzstart

1. Oben das physische Mikrofon und darunter den Kopfhörer wählen. Für kurze Verzögerung möglichst USB oder Kabel verwenden. Den Kopfhörerpegel vor dem Einschalten niedrig einstellen.
2. **Mithören** öffnet den lokalen Weg. Der Regler daneben wirkt nur auf den Kopfhörer. Der Schalter am Mikrofon schaltet die Stimme stumm, Clips laufen weiter.
3. Bei **Discord** die Option **Wie Mikrofon** auswählen. **Einrichten** installiert bei Bedarf Fono Direct über die Windows-Adminabfrage. Im Device Selector nur die gewünschten physischen Aufnahmegeräte auswählen. Details und Nebenwirkungen stehen in der [Anleitung](Anleitung.md).
4. **Live · Direkt** erscheint nach einer Rückmeldung des Mikrofoneffekts. In Discord und Spielen das gleiche physische Mikrofon wählen. Die Anzeige beweist noch nicht, dass die jeweilige App den Effekt empfängt. Manche Clients umgehen Windows-Effekte. Die Windows-Standardgeräte bleiben unverändert.
5. **Mix stoppen** beendet die Zumischung. Ist Mithören weiter an, bleibt der lokale Weg mit der Anzeige **Nur Kopfhörer** aktiv. Das Mikrofon liefert dann anderen Anwendungen wieder das ursprüngliche Signal, auch wenn die Stimme in Fono stumm war. Beide Wege ausschalten oder das Fenster schließen, um die Streams freizugeben.

## Optionaler Kabelmodus

Ein vorhandenes virtuelles Kabel kann weiterhin manuell gewählt werden. Fono wechselt bei einem fehlenden Mikrofoneffekt nie automatisch zum Kabel.

| Auswahl in Fono und als Mikrofon im Spiel | Wiedergabeanschluss, den Fono öffnet |
| --- | --- |
| CABLE Output (VB-Audio Virtual Cable) | CABLE Input (VB-Audio Virtual Cable) |
| Line 1 (Virtual Audio Cable) | Line 1 (Virtual Audio Cable) |

Nur ein vollständiges, eindeutig zugeordnetes Paar ist wählbar. Falls ein Gerät fehlt, das Auswahlmenü öffnen und oben rechts aktualisieren. Gespeicherte IDs werden bei Geräteverlust nicht durch ein anderes Kabel ersetzt. Den Kabelweg für Fono freihalten, da weitere Programme auf demselben Kabel ebenfalls hörbar sein können. Wenn Discord Clips abschneidet, zum Gegencheck dessen Rauschunterdrückung und automatische Eingangsverstärkung prüfen.

## Clips

Über **••• → Tastenkürzel festlegen** lässt sich jedem Sound ein eigenes Windows-Kürzel zuweisen. F1 bis F11 oder Strg+Umschalt bzw. Strg+Alt mit A–Z oder 0–9 funktionieren auch bei minimiertem Fenster. Erneutes Drücken stoppt den Sound. **Kürzel entfernen** gibt das Kürzel frei. Die Zuordnung bleibt beim Hinzufügen weiterer Clips erhalten.

Über **+ Clip** lokale WAV-, MP3-, FLAC-, Ogg/Vorbis-, M4A- oder AAC-Dateien auswählen. Für Voicemod zuvor regulär exportierte, ungeschützte Dateien verwenden. Pro Datei gelten 64 MiB, 120 Sekunden und höchstens sechs Millionen Mono-Samples. Der Cache hält zwei Millionen Samples oder einen längeren zuletzt geladenen Clip bereit. Aktive Wiedergaben können zusätzlich Speicher belegen.

Audiodateien kannst du auch einfach ins Fenster ziehen oder im Explorer kopieren und in Fono mit Strg+V einfügen.

## Marktplatz

Der Tab **Marktplatz** zeigt beliebte Sounds von uwupad.me oder myinstants.com. Oben suchen, rechts die Seite wählen. Ein Klick auf eine Zeile spielt den Sound nur auf dem Kopfhörer vor, nie ins Mikrofon. Ein zweiter Klick stoppt ihn. **Hinzufügen** lädt ihn in `%LOCALAPPDATA%\Fono\Clips` und legt ihn aufs Soundboard.

Einen Link von uwupad.me (`/sound/…`) oder myinstants.com (`/instant/…`) kopieren und **Link einfügen** drücken oder überall in Fono Strg+V. Links aus dem Browser ins Fenster ziehen geht nicht, Windows gibt dabei nur Dateien weiter.

## Sprache

Oben rechts **DE** oder **EN** schaltet die ganze App zwischen Deutsch und Englisch um. Ohne Wahl folgt Fono der Windows-Sprache.

## Abspielen

Ein Klick oder die Ziffern 1 bis 9 im fokussierten Fenster starten und stoppen einzelne Clips. Bis zu acht können sich überlagern. Im Soundboard mit dem Mausrad scrollen. **Stopp** oder Escape beendet alle Clips. Im Rechtsklickmenü oder unter **•••** entfernt **Vom Soundboard entfernen** nur den Verweis und das zugehörige Kürzel. Bei Audiodateien direkt im Ordner **Clips** löscht **Datei löschen** nach Bestätigung auch die Datei endgültig. Andere laufende Clips spielen weiter. Bei gestopptem Mix geht die Wiedergabe ausschließlich an den ausgewählten Kopfhörer, auch wenn Mithören aus ist. Dessen Lautstärke gilt auch beim Vorhören.

Geräte-IDs, Pegel, Schalter und Dateipfade stehen in `%LOCALAPPDATA%\Fono\fono.json`. Die Quelldateien bleiben am ursprünglichen Ort. Mithören und manuell gestarteter Mix werden wiederhergestellt. Die Discord-Automatik prüft die aktiven WASAPI-Sitzungen am gewählten virtuellen Eingang und den Namen ihrer Anwendung. Sie unterstützt Discord, PTB und Canary auf dem Desktop. Fono zeichnet nichts auf, lädt nichts hoch, installiert keine Treiber und ändert keine Windows-Standardgeräte.

## Technik

Rust mit [GPUI 0.3](https://gpui.rs/) zeichnet unter Windows nativ über Direct3D 11. Die Versionen sind in Cargo.lock fixiert.

CPAL nutzt WASAPI Shared Mode und die Windows-Audiopriorisierung. Das Mikrofon taktet den Mono-Mixer. Dieser mischt Clips mit linearer Abtastratenwandlung und begrenzt Spitzen mit etwa 2 ms Vorschau und sanfter Verstärkungsänderung. Die beiden Ausgänge gleichen Taktdifferenzen getrennt aus. Ihre Reserve startet bei 10 ms zusätzlich zum angefragten Block und steigt nach Pufferleerlauf schrittweise auf maximal 40 ms. Das ist keine Messung der Gesamtlatenz. Die App öffnet den Monitor nur bei Bedarf. Bluetooth, Treiber und Spiele fügen Verzögerung hinzu.

Die Audio-Engine wählt zwischen lokalem Vorhören, virtuellem Kabel und direktem Mikrofoneffekt. Der austauschbare `RoutingProvider` in `src/routing.rs` erkennt [VB-CABLE](https://vb-audio.com/Cable/) und [Virtual Audio Cable](https://vac.muzychenko.net/en/). [WASAPI Loopback](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) liest die Wiedergabe eines vorhandenen Geräts aus. Es kann keine Samples in ein physisches Mikrofon schreiben.

### Direktmix

Der offizielle Installer von [Equalizer APO 1.4.2](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) setzt systemweit `DisableProtectedAudioDG` auf 1. Die Auswirkungen bleiben auch bei geschlossener App bestehen. Die Einrichtung setzt die bereits installierte Version voraus. Fono öffnet die Windows-Adminabfrage nur nach einem Klick auf **Einrichten**. Die Benutzeroberfläche läuft ohne Adminrechte.

`Direct/configure.ps1` erstellt [Gerätefilter](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/) für im Device Selector aktivierte physische Eingänge. Änderungen an fremden Hauptkonfigurationen werden abgelehnt. Jede Regel enthält die vollständige Geräte-GUID, `Stage: capture` und einen geprüften, eindeutigen Slot. Die VST-Bibliothek aus `Direct/plugin.rs` wird in den geschützten Plugin-Ordner kopiert. Sie verarbeitet nur den gerade gewählten Slot.

`src/bus.rs` teilt einen 65.600 Byte großen, dateigestützten Ringpuffer mit dem Effekt. Er enthält nur Clipdaten und Steuerwerte. Die Mikrofonspur gelangt nie in diesen Puffer. Reguläres Stoppen leert den Clipanteil. Bei einem Absturz können dort bis zu 16.384 Clip-Samples verbleiben. Nach 500 ms ohne Nachschub reicht der Effekt die Stimme unverändert durch. Der Clipweg puffert zusätzlich zum Audioblock 20 ms. Fürs Mithören verwendet Fono das bereits bearbeitete Eingangssignal. Bei ausbleibender Rückmeldung meldet Fono den fehlenden Effekt.

## Lokal bauen und prüfen

Du brauchst PowerShell 7, Rustup, die Visual Studio C++ Build Tools, das Windows SDK und für den Installer Inno Setup 6. Die lokale Rust-Toolchain liegt unter target/rustup. Vor der Vorschau Fono schließen. Die Vorschau verwendet dasselbe Profil wie die installierte App.

```powershell
.\build.ps1 -Test
.\build.ps1 -Preview
.\build.ps1 -Installer
```

Der normale Testlauf prüft App und VST-Effekt ohne Audiogeräte. Drei zusätzliche Tests prüfen die stummen Kabelwege, Mikrofon und Monitor sowie die Erkennung einer aktiven Sitzung am virtuellen Eingang. Ein vierter Test öffnet die physischen Mikrofone nacheinander ohne Clip und erwartet die Antwort des jeweiligen Effekts. Dafür muss er auf allen Testgeräten eingerichtet sein und der Fono-Mix muss gestoppt sein. So starten die Tests ohne Testton.

```powershell
$env:RUSTUP_HOME = "$PWD\target\rustup"
$env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-msvc'
$env:RUSTC_WRAPPER = ''
& "$HOME\.cargo\bin\cargo.exe" test --locked -j 2 -- --include-ignored --skip direct_clip_on_independent_capture_stream --test-threads=1
```

Für den separaten Signaltest Fono schließen und laufende Anrufe beenden. Der Test überspringt bereits belegte Mikrofone. Für jedes freie Mikrofon spielt er einen leisen, synthetischen Clip von einer halben Sekunde in den Mikrofonweg. Ein zweiter WASAPI-Stream prüft ausschließlich die Stärke der Testfrequenz bei 1100 Hz und verwirft alle Audiodaten unmittelbar. Die Ausgabe nennt für jedes Gerät die Zahl der erfolgreichen Messfenster und meldet, ob der Ton danach verschwunden ist.

```powershell
$env:FONO_VERIFY_CLIPS = '1'
try {
    & "$HOME\.cargo\bin\cargo.exe" test --locked -j 2 direct_clip_on_independent_capture_stream -- --ignored --nocapture --test-threads=1
} finally {
    Remove-Item Env:FONO_VERIFY_CLIPS
}
```
