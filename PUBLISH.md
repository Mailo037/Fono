# Fono für Windows veröffentlichen

Diese Anleitung richtet sich an Personen, die eine Version freigeben. Für Nutzer gibt es [Installation](SETUP.md) und [Updates](docs/UPDATES.md). Die Schritte folgen dem [Installer-Workflow](.github/workflows/installer.yml).

## 1. Version vorbereiten

- Wähle eine neue stabile Version `X.Y.Z`. Aktualisiere `version` in [Cargo.toml](Cargo.toml) und den Eintrag für das Paket `fono` in [Cargo.lock](Cargo.lock). Prüfe, dass keine unbeabsichtigten Abhängigkeitsänderungen enthalten sind.
- Halte die sichtbaren Änderungen, bekannte Einschränkungen und nötige Schritte nach dem Update fest. Bei Änderungen an `src/bus.rs`, `src/voice.rs` oder `Direct/plugin.rs` auf **Aktualisieren** für den Mikrofoneffekt hinweisen.
- Schließe Fono und führe `.\build.ps1 -Test` aus. Für einen lokalen Probelauf mit Inno Setup 6 verwende `.\build.ps1 -Installer -Test`. Die Dateien landen in `dist\`. Siehe [Entwicklung](docs/DEVELOPMENT.md).
- Prüfe den vorgesehenen Commit auf `main` und das Ergebnis von [Windows CI](.github/workflows/ci.yml). Keine Nutzerprofile, Audiodateien, Logs oder privaten Screenshots ins Release aufnehmen.

## 2. Paket bauen

Öffne [Actions → Windows-Installer vorbereiten](https://github.com/Mailo037/Fono/actions/workflows/installer.yml) und wähle **Run workflow**.

| Eingabe | Wert |
| --- | --- |
| Branch | `main` |
| `version` | exakt wie in Cargo.toml, ohne `v` |
| `draft` deaktiviert | Nur das Artefakt `fono-windows`, sieben Tage verfügbar |
| `draft` aktiviert | Zusätzlich ein unveröffentlichter Release-Entwurf mit Tag `vX.Y.Z` und generierten Notizen |

Der Workflow baut und testet unter Windows. Er veröffentlicht nichts automatisch. Wenn du nach einem Probelauf einen neuen Lauf mit Entwurf startest, prüfe die Dateien **dieses** Laufs vor der Freigabe.

## 3. Genau das Release-Paket prüfen

Lade beide Dateien aus dem Entwurf oder dem entpackten Artefakt in denselben Ordner. Führe dort mit PowerShell 7 die Prüfung aus. Ersetze die Beispielversion.

```powershell
$version = '0.2.0'
$name = "Fono-$version-Setup-x64.exe"
$hash = (Get-FileHash -LiteralPath $name -Algorithm SHA256).Hash.ToLowerInvariant()
$expected = (Get-Content -LiteralPath "$name.sha256" -Raw).Trim()
if ($expected -cne "$hash  $name") { throw 'Prüfsumme oder Dateiname stimmt nicht.' }
if ((Get-Item -LiteralPath $name).Length -gt 128MB) { throw 'Installer zu groß.' }
```

- Teste Neuinstallation und Upgrade in einem separaten Windows-Testprofil. Prüfe Start, Version unter **Info**, lokale Clipwiedergabe, vorhandene Einstellungen und Tastenkürzel nach dem Upgrade.
- Vergleiche Tag, Dateiname, App-Version und Ziel-Commit des Entwurfs. Prüfe die generierten Notizen und ergänze die Schritte für Nutzer. Bei einer Abweichung die Freigabe stoppen und das Paket korrigieren.

## 4. Freigeben und kontrollieren

Öffne den geprüften Entwurf unter [Releases](https://github.com/Mailo037/Fono/releases). Veröffentliche ihn nach Freigabe als stabiles, neuestes Release. Der Updater verwendet GitHubs `releases/latest` und erwartet `vX.Y.Z` sowie `Fono-X.Y.Z-Setup-x64.exe` mit einem von GitHub gelieferten `sha256:…`-Digest.

1. Prüfe [das neueste Release](https://github.com/Mailo037/Fono/releases/latest) und die beiden Downloads. Vergleiche den Digest des Installers mit der lokalen Prüfsumme.
2. Prüfe mit einer älteren installierten Version mit Updater **Info → Nach Updates suchen → Installieren und neu starten**. Kontrolliere anschließend Version und Profil. Die ursprünglich veröffentlichte Version 0.1.0 braucht den manuellen Download.
3. Der [Netzwerktest](docs/DEVELOPMENT.md) `github_download` prüft zusätzlich den öffentlichen Installer im Speicher. Er führt ihn nicht aus.
