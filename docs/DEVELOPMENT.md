# Fono entwickeln

Du brauchst PowerShell 7, Rustup, die Visual Studio C++ Build Tools, das Windows SDK und für den Installer Inno Setup 6. Die lokale Rust-Toolchain liegt unter target/rustup. Vor der Vorschau Fono schließen. Die Vorschau verwendet dasselbe Profil wie die installierte App.

```powershell
.\build.ps1 -Test
.\build.ps1 -Preview
.\build.ps1 -Installer
```

## Einzelne Tests vorbereiten

Der normale Testlauf prüft App und VST-Effekt ohne Audiogeräte. Für die optionalen Tests nach dem ersten Build in PowerShell 7 im Projektordner die lokale Toolchain auswählen. Diese Befehle öffnen noch keine Geräte.

```powershell
$env:RUSTUP_HOME = "$PWD\target\rustup"
$env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-msvc'
$env:RUSTC_WRAPPER = ''
$cargo = "$HOME\.cargo\bin\cargo.exe"
```

## Tests mit Audiogeräten

Schließe Fono und führe nur die für deine Geräte passenden Tests einzeln aus. Die ersten beiden prüfen das virtuelle Kabel, der dritte öffnet Mikrofon und Monitor mit stummen Ausgängen. Der vierte prüft die Effektrückmeldung der physischen Mikrofone ohne Testton. Dafür muss Fono Direct auf den Testgeräten eingerichtet sein.

```powershell
& $cargo test --locked check_local_cables -- --ignored
& $cargo test --locked windows_reports_only_active_cable_client -- --ignored
& $cargo test --locked independent_monitor_lifecycle -- --ignored
& $cargo test --locked physical_capture_acknowledges_only_selected_mic -- --ignored
```

### Mikrofonmodi vergleichen

Ersetze den Platzhalter durch die lokale Windows-Endpunkt-ID. Das Beispiel öffnet das Mikrofon im Standard-, Kommunikations- und Rohmodus und zeigt nur Pegel. Im Rohmodus greift Equalizer APO nicht.

```powershell
& $cargo run --locked --example modes -- '{0.0.1.00000000}.{GUID}'
```

## Signaltest mit hörbarem Ton

Für den separaten Signaltest Fono schließen und laufende Anrufe beenden. Der Test überspringt bereits belegte Mikrofone. Für jedes freie Mikrofon spielt er einen leisen, synthetischen Clip von einer halben Sekunde in den Mikrofonweg. Ein zweiter WASAPI-Stream prüft ausschließlich die Stärke der Testfrequenz bei 1100 Hz und verwirft alle Audiodaten unmittelbar. Die Ausgabe nennt für jedes Gerät die Zahl der erfolgreichen Messfenster und meldet, ob der Ton danach verschwunden ist.

```powershell
$env:FONO_VERIFY_CLIPS = '1'
try {
    & "$HOME\.cargo\bin\cargo.exe" test --locked -j 2 direct_clip_on_independent_capture_stream -- --ignored --nocapture --test-threads=1
} finally {
    Remove-Item Env:FONO_VERIFY_CLIPS
}
```

## Netzwerk und Veröffentlichung

In derselben PowerShell-Sitzung prüfen diese Tests die echten Dienste. Der letzte lädt den Installer nur in den Arbeitsspeicher.

```powershell
& $cargo test --locked live_sites -- --ignored
& $cargo test --locked github_metadata -- --ignored
& $cargo test --locked github_download -- --ignored
```

[Audioaufbau](ARCHITECTURE.md) · [Oberfläche](../design.md) · [Symbole](ICONS.md) · [Veröffentlichung](../PUBLISH.md)
