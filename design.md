# Fono – Design

## Design language
- **Feel**: ein kleines, ruhiges, dunkles Werkzeug. Fast schwarz, ein mintgrüner Akzent.
- **Surface**: Flächen heben sich durch eine etwas hellere Füllung ab (`FIELD`, `TILE`, `HOVER`). Keine Schatten, keine Rahmen.
- **Shape**: `RAD` = 10 px für Knöpfe, Kacheln und Dialoge. Kleine Tasten und Badges nutzen `RAD_SM` = 6 px. Innenliegende Flächen nutzen den Außenradius abzüglich Abstand, mindestens 6 px. Rund nur für Schalter, Knöpfe der Regler und Punkte.
- **Colour**: Hintergrund `BASE`. Text in drei Stufen: `TEXT`, `LIGHT`, `SOFT`. Akzent `ACCENT` nur für den Hauptknopf, aktive Schalter und den laufenden Zustand. `WARN` und `HOT` nur im Pegelmesser.
- **Type**: Segoe UI. 13 px Text, 12 px Beschriftung, 11 px klein, 14 px Titel. Normal und halbfett. Keine Großbuchstaben-Labels.
- **Motion**: nichts springt. Tabs, Dialoge und Meldungen blenden in 180 ms ein (`FADE_MS`, ease-out), ohne Bewegung. Hover wird heller, Drücken leicht durchsichtig.
- **Signature**: das Signet mit fünf Balken und der Pegelmesser aus 18 Balken.
- **Never**: Rahmen um Kacheln, Verläufe, Schatten, neue Farben, Pillen-Knöpfe, Fülltext.

## Werte
Alle Werte stehen in `src/theme.rs`.
- Abstände: 4 (`SMALL`), 6 (`XXS`), 8 (`XS`), 12 (`SM`), 16 (`MD`), 24 (`LG`).
- Im Soundboard stehen Ansichtswechsel und Clip-Import neben den Tabs. Lautstärke und **Alle stoppen** bleiben unter der scrollbaren Liste erreichbar.
- Höhen: Titelleiste 28, Zeile 28, Knopf 26, Clip-Kachel 39, Effektzeile 44.
- Farben: `BASE` #18191c, `FIELD` #222328, `TILE` #282a30, `HOVER` #34363e, `BOUNDARY` #313237, `TRACK` #494c54, `TEXT` #f1f2f4, `LIGHT` #c7c9d0, `SOFT` #a2a5af, `ACCENT` #85e2bc, `ACTIVE` #203e35, `INK` #12221c.

## Bausteine
- **Clip-Optionen** über Rechtsklick oder **•••**. Jede Aktion bekommt eine ganze Zeile mit Symbol und einer kurzen Erklärung. Entfernen und Löschen getrennt bestätigen. Nur beim endgültigen Löschen erscheinen Papierkorb und Aktionsname in Rot (`DANGER`, #ff8989), auch in der Bestätigung.
In `src/ui/view.rs`: `button`, `square` (Symbolknopf), `toggle`, `slider`, `select`, `label`, `title`, `meter`. Neue Ansichten nur daraus bauen.
- Soundboard und Marktplatz wechseln zwischen Liste und drei Kacheln pro Zeile. Bei der Wiedergabe füllt sich der gesamte Hintergrund von links nach rechts mit `ACTIVE`.
- Marktplatz: Suchfeld wie `select` (Füllung `TILE`, Höhe `ROW`, Cursor als 1,5 px `ACCENT`-Strich). Zeilen wie Clip-Kacheln (`PAD_HEIGHT`, `TILE`, beim Vorhören `ACTIVE`). Quellen als `button`, die gewählte mit `TILE`.
- Ablegen: beim Reinziehen von Dateien dunkelt `SCRIM` die App ab, mittig ein `FIELD`-Feld mit Hinweis.
- Sprache: Knopf **DE/EN** in der Titelleiste, so breit wie die Fensterknöpfe.

## Ausnahmen
- Eine Trennlinie (`line`) zwischen Mixer und Soundboard. Sonst keine.
- Scrollbereiche haben noch keinen weichen Rand. GPUI kann keine Maske, das fehlt noch.
- Symbole: siehe `docs/ICONS.md`.
