# Updates und GitHub Actions

Die installierte App prüft beim Start und alle zwölf Stunden das [neueste stabile Release](https://github.com/Mailo037/Fono/releases/latest). GitHub erhält dabei die übliche HTTPS-Anfrage mit IP-Adresse und Fono-Version. Einstellungen, Gerätenamen und Clips werden nicht übertragen. Entwicklungsversionen außerhalb des Installationsordners prüfen keine Updates.

Ein neuerer Installer wird unter `%LOCALAPPDATA%\Fono\Updates` zwischengespeichert. **Installieren und neu starten** beendet den Mix, aktualisiert Fono und öffnet die App wieder. Mit dem Kreuz lässt sich der Hinweis bis zur nächsten Prüfung schließen. Wenn GitHub nicht erreichbar ist, bleibt die App benutzbar. Fono 0.1.0 enthält noch keinen Updater. Der erste Wechsel von dieser Version erfolgt über den Download des nächsten veröffentlichten Installers.

## Prüfen

- **Windows CI** baut und testet App und Effekt bei Pull Requests und Pushes auf main. Der Workflow hat nur Lesezugriff auf den Repository-Inhalt.
- Lokal prüft `./build.ps1 -Test` auch Versionsvergleich und Prüfsummen. Der optionale Test `cargo test --locked github_download -- --ignored` lädt das aktuelle Paket nur in den Arbeitsspeicher.
- Für neue Versionen die Versionsnummer in `Cargo.toml` und den Fono-Eintrag in `Cargo.lock` aktualisieren und die Tests abwarten.

## Installer vorbereiten

Unter **Actions → Windows-Installer vorbereiten → Run workflow** den Branch main und die Versionsnummer ohne v auswählen. Der Standardlauf stellt den Installer und die Prüfsumme sieben Tage lang als Build-Artefakt bereit. Nur die zusätzliche Option für einen Entwurf erzeugt einen unveröffentlichten GitHub-Release-Entwurf. Kein Workflow veröffentlicht selbstständig.

Erst nach Prüfung des Installers den Entwurf manuell als stabiles Release veröffentlichen. Für Version X.Y.Z müssen Tag `vX.Y.Z`, Datei `Fono-X.Y.Z-Setup-x64.exe` und die Version im Programm zusammenpassen. GitHub muss den SHA-256-Digest für das Asset liefern. Fono überspringt Vorabversionen, Entwürfe und Pakete über 128 MiB. Es vergleicht Größe und SHA-256 vor der Installation. Die Prüfsumme stammt von GitHub und ersetzt keine unabhängige Herausgebersignatur.
