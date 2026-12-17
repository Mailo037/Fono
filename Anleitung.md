# Fono

Starte Fono über das Startmenü. Wenn du im Installer den Autostart auswählst, startet Fono bei der Windows-Anmeldung minimiert. Mit einem Doppelklick auf **Fono.exe** holst du das Fenster zurück.

## Direkt über dein Mikrofon

Für den Direktmodus muss Equalizer APO separat eingerichtet sein. Fono überschreibt keine fremden Filterkonfigurationen.

1. Oben das Mikrofon wählen. In der Zeile **Discord** die Option **Wie Mikrofon** auswählen. Fono zeigt jetzt in beiden Zeilen denselben Namen.
2. Falls **Einrichten** erscheint, anklicken und die Windows-Abfrage für PowerShell bestätigen. Der Knopf installiert den lokalen Effekt Fono Direct für Equalizer APO. Er öffnet bei Bedarf die Geräteauswahl.
3. Im **Device Selector** unter **Aufnahmegeräte** nur die gewünschten physischen Mikrofone anhaken. Wiedergabegeräte und virtuelle Kabel frei lassen. Mit **OK** bestätigen, den Gerätetest abwarten und die Fenster mit **OK** schließen. Der Ton kann kurz aussetzen. Einen angebotenen PC-Neustart ablehnen.
4. Bei **Live · Direkt** ist der Effekt mit Fono verbunden. In Discord unter **Sprach- und Videochat → Eingabegerät** dasselbe Mikrofon wählen. Die Windows-Standardgeräte bleiben unverändert. Beim Wechsel zu einem anderen Mikrofon muss auch in Discord dieses Gerät ausgewählt sein.

Der Effekt mischt Clips in den gewählten Windows-Eingang. Das kann jede App hören, die diesen Eingang mit Audioeffekten nutzt. Exklusiver Zugriff, der Rohmodus oder ausgeschaltete Audioverbesserungen können den Effekt umgehen. Bei neuen Mikrofonen die Einrichtung für das neue Gerät wiederholen.

**Wichtig** – Der offizielle unsignierte Installer von Equalizer APO 1.4.2 deaktiviert den Schutz des Windows-Audioprozesses (Protected AudioDG) systemweit. Das kann geschützte Medien betreffen. Fono zu schließen hebt diese Änderung nicht auf. Die reguläre Deinstallation von Equalizer APO entfernt die Einstellung. Wenn du Equalizer APO später auch anderweitig nutzt, sichere vorher deine Filter.

## Im Alltag

- **Mithören** steuert nur deine Kopfhörer. Der Schalter hat keinen Einfluss auf einen laufenden Direktmix. **Nur Kopfhörer** bedeutet, dass nur der lokale Weg läuft.
- **Mix stoppen** beendet die Zumischung. Auch wenn Fono geschlossen wird oder ausfällt, geht das Originalmikrofon wieder unverändert durch. Der Mikrofon-Schalter in Fono schaltet nur die Stimme im aktiven Mix stumm. Für eine sichere Stummschaltung in Discord dort oder am Gerät stummschalten.
- Der Mikrofonregler geht bis **500 %**. Hohe Werte machen auch Rauschen lauter. Am besten dann die Rauschunterdrückung anlassen. Erscheint **Aktualisieren**, einmal anklicken und die Windows-Abfrage bestätigen. Erst danach hört Discord mehr als 150 %.
- **Mix starten** aktiviert die Zumischung wieder. Bleibt **Einrichten** sichtbar, fehlt die Rückmeldung des Effekts. Bis zur Einrichtung kannst du die Clips lokal vorhören.
- **+ Clip** importiert eigene Audiodateien und regulär exportierte Clips. Du kannst Dateien auch ins Fenster ziehen oder mit Strg+V einfügen.
- **Marktplatz** findet Sounds auf uwupad.me und myinstants.com. Klick auf eine Zeile hört vor (nur Kopfhörer), **Hinzufügen** legt den Sound aufs Soundboard. Links von dort mit **Link einfügen** oder Strg+V übernehmen.
- Ein Rechtsklick auf den Sound oder ein Klick auf **•••** öffnet die Optionen. **Vom Soundboard entfernen** behält die Datei. Bei Audiodateien im Ordner **Clips** kannst du mit **Datei löschen** nach Bestätigung auch die Datei endgültig löschen.
- **Tastenkürzel festlegen** und dann z. B. **F8** oder **Strg+Umschalt+K** drücken. Das Kürzel startet und stoppt diesen Sound auch bei minimiertem Fenster. Fono reserviert es während der Laufzeit in Windows. Über **Kürzel entfernen** gibst du es wieder frei.
- **DE / EN** oben rechts wechselt die Sprache. Ein Klick oder die Tasten 1 bis 9 im Fenster spielen sie ab. Erneuter Klick stoppt den Clip. Escape stoppt alle Clips.

## Stimme: Rauschunterdrückung und Co.

Unten auf **Stimme** klicken. Jeder Effekt hat einen Schalter, manche einen Regler:

- **Rauschunterdrückung** filtert Lüfter, Tippen und Rauschen heraus. Der Regler sagt, wie stark.
- **Noise Gate** macht das Mikrofon stumm, solange du nicht sprichst. Rutscht der Anfang deiner Sätze weg, den Regler nach links schieben.
- **Kompressor** macht leise Stellen lauter und laute leiser.
- **Brummfilter** nimmt tiefes Brummen und Rumpeln weg.

Die Effekte wirken nur, solange der Mix oder Mithören läuft. Mit Mithören hörst du selbst, wie es klingt. Erscheint bei Stimme **Aktualisieren**, einmal anklicken und die Windows-Abfrage bestätigen. Danach hört auch Discord die Effekte. Die Rauschunterdrückung braucht 44,1 oder 48 kHz am Mikrofon und verzögert die Stimme um etwa 20 ms. Am besten die Rauschunterdrückung in Discord dann ausschalten.

## Was bleibt gespeichert?

Geräte, Direktmodus, Pegel, Stimmeffekte, Stummschaltung, Mithören, Mix, Kabelautomatik und Clip-Pfade stehen in **%LOCALAPPDATA%\Fono\fono.json**. Beim Schließen gibt Fono seine Audiogeräte frei. **Wenn Mithören oder der Mix eingeschaltet war, öffnet Fono beim nächsten Start wieder das gespeicherte Mikrofon.** Einzelne Sounds starten nicht von selbst. Die App zeichnet nichts auf und lädt nichts hoch. Nur der Marktplatz lädt Sounds von uwupad.me und myinstants.com herunter, in den Ordner **%LOCALAPPDATA%\Fono\Clips**.

Der optionale Kabelweg bleibt im Discord-Menü verfügbar. Nur in diesem Modus gilt die Discord-Automatik. Sie kann den Mix automatisch starten, wenn Discord den gewählten Kabeleingang nutzt.

Bei Verzerrungen zuerst den Mikrofonregler auf 100 % setzen und den Kopfhörerpegel vorsichtig anpassen. Ein schon im Mikrofon übersteuertes Signal kann die App nicht reparieren. Bei Aussetzern zum Gegencheck einen kabelgebundenen Kopfhörer verwenden. Die Discord-Rauschunterdrückung kann Clips abschneiden.

Zum Abschalten des Windows-Autostarts lösche nur die Verknüpfung **Fono.lnk** im Ordner **shell:startup**. Die App und ihre Einstellungen bleiben erhalten.
