# Audio in Fono

Fono verwendet Rust mit [GPUI 0.3](https://gpui.rs/) und zeichnet unter Windows nativ über Direct3D 11. Die Versionen sind in Cargo.lock fixiert.

CPAL nutzt WASAPI Shared Mode und die Windows-Audiopriorisierung. Das Mikrofon taktet den Mono-Mixer. Dieser mischt Clips mit linearer Abtastratenwandlung und begrenzt Spitzen mit etwa 2 ms Vorschau und sanfter Verstärkungsänderung. Die beiden Ausgänge gleichen Taktdifferenzen getrennt aus. Ihre Reserve startet bei 10 ms zusätzlich zum angefragten Block und steigt nach Pufferleerlauf schrittweise auf maximal 40 ms. Das ist keine Messung der Gesamtlatenz. Die App öffnet den Monitor nur bei Bedarf. Bluetooth, Treiber und Spiele fügen Verzögerung hinzu.

Die Audio-Engine wählt zwischen lokalem Vorhören, virtuellem Kabel und direktem Mikrofoneffekt. Der austauschbare `RoutingProvider` in `src/routing.rs` erkennt [VB-CABLE](https://vb-audio.com/Cable/) und [Virtual Audio Cable](https://vac.muzychenko.net/en/). [WASAPI Loopback](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) liest die Wiedergabe eines vorhandenen Geräts aus. Es kann keine Samples in ein physisches Mikrofon schreiben.

## Direktmix

Der offizielle Installer von [Equalizer APO 1.4.2](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) setzt systemweit `DisableProtectedAudioDG` auf 1. Die Auswirkungen bleiben auch bei geschlossener App bestehen. Die Einrichtung setzt die bereits installierte Version voraus. Fono öffnet die Windows-Adminabfrage nur nach einem Klick auf **Einrichten**. Die Benutzeroberfläche läuft ohne Adminrechte.

`Direct/configure.ps1` erstellt [Gerätefilter](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/) für im Device Selector aktivierte physische Eingänge. Änderungen an fremden Hauptkonfigurationen werden abgelehnt. Jede Regel enthält die vollständige Geräte-GUID, `Stage: capture` und einen geprüften, eindeutigen Slot. Die VST-Bibliothek aus `Direct/plugin.rs` wird als `FonoDirect-<Hash>.dll` in den geschützten Plugin-Ordner kopiert. Sie verarbeitet nur den gerade gewählten Slot.

`src/bus.rs` teilt einen 65.600 Byte großen, dateigestützten Ringpuffer mit dem Effekt. Er enthält nur Clipdaten und Steuerwerte. Die Mikrofonspur gelangt nie in diesen Puffer. Reguläres Stoppen leert den Clipanteil. Bei einem Absturz können dort bis zu 16.384 Clip-Samples verbleiben. Nach 500 ms ohne Nachschub reicht der Effekt die Stimme unverändert durch. Der Clipweg puffert zusätzlich zum Audioblock 20 ms. Fürs Mithören verwendet Fono das bereits bearbeitete Eingangssignal. Bei ausbleibender Rückmeldung meldet Fono den fehlenden Effekt.
