# Fono

Die eigenen SVGs in `src/icons.rs` haben ein Raster von 24 × 24, eine Strichstärke von 1,85 und runde Enden und Ecken. Wiedergabe und Stopp haben gefüllte Formen. Bei Schaltern markiert die rechte, mintfarbene Stellung den aktiven Zustand. Das Signet mit fünf Balken hat eine Strichstärke von 2,9. Dasselbe Motiv steckt in `assets/fono.ico` in den Größen 16 bis 256 Pixel.

Marktplatz (Tasche), Suche, Link, Download, Tastatur, Minus im Quadrat, Papierkorb und Pfeil folgen denselben Regeln.

Beschriftete Zeilen nutzen 16-Pixel-Symbole, die Fensterknöpfe 14 Pixel. Geometrie, Farben und Schrift stehen in `src/theme.rs`. Neue Symbole in der laufenden App bei 100 und 150 Prozent mit ihren Nachbarn vergleichen.
