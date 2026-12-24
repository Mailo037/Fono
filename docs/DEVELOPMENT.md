# Develop Fono

## Build and test on GitHub

The maintainer's computers only hold the source code. GitHub builds and tests. You need Git and the GitHub CLI (`gh`).

Every push to `main` starts Windows CI. Show the last runs, and the errors of a failed one:

```powershell
gh run list --workflow ci.yml --limit 3
gh run view RUN_ID --log-failed
```

To try the app, wait until Windows CI is green for the latest commit, then build the installer. Use the version from `Cargo.toml`. This publishes nothing.

```powershell
gh workflow run installer.yml --ref main -f version=X.Y.Z
gh run list --workflow installer.yml --limit 1
gh run download RUN_ID --name fono-windows --dir dist
```

The installer replaces the installed Fono and keeps the profile.

## Build on your own computer

This is for other contributors. You need PowerShell 7, Rustup, the Visual Studio C++ Build Tools, the Windows SDK and, for the installer, Inno Setup 6. The local Rust toolchain is in `target/rustup`. Close Fono before starting the preview: right-click its icon in the notification area and choose **Quit**, because **X** only hides the window. The preview uses the same profile as the installed app.

```powershell
.\build.ps1 -Test
.\build.ps1 -Preview
.\build.ps1 -Installer
```

## Setup clips

`assets/steps` holds one silent clip per setup step in German and English. `src/film.rs` builds them into the app, so they also play offline. Record new ones in Windows Sandbox, never on a computer with private device names. Fono, Windows and Equalizer APO must show the language of the clip. Crop to 680 × 360 and encode with ffmpeg:

```powershell
ffmpeg -i mic.mkv -vf "fps=10" -c:v libwebp_anim -quality 70 -compression_level 5 -loop 0 -an assets\steps\mic-en.webp
```

## Prepare single tests

The normal test run checks the app and VST effect without audio devices. For the optional tests, select the local toolchain in PowerShell 7 in the project folder after the first build. These commands do not open any devices yet.

```powershell
$env:RUSTUP_HOME = "$PWD\target\rustup"
$env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-msvc'
$env:RUSTC_WRAPPER = ''
$cargo = "$HOME\.cargo\bin\cargo.exe"
```

## Tests with audio devices

Close Fono and run only the tests that fit your devices, one at a time. The first two check the virtual cable. The third opens the microphone and monitor with silent outputs. The fourth checks the effect's response on the physical microphones without a test tone. It needs Fono Direct set up on the test devices.

```powershell
& $cargo test --locked check_local_cables -- --ignored
& $cargo test --locked windows_reports_only_active_cable_client -- --ignored
& $cargo test --locked independent_monitor_lifecycle -- --ignored
& $cargo test --locked physical_capture_acknowledges_only_selected_mic -- --ignored
```

### Compare microphone modes

Replace the placeholder with the local Windows endpoint ID. The example opens the microphone in default, communications and raw mode and shows only levels. Equalizer APO has no effect in raw mode.

```powershell
& $cargo run --locked --example modes -- '{0.0.1.00000000}.{GUID}'
```

## Signal test with an audible tone

Close Fono and end any calls before this separate test. It skips microphones that are already in use. For each free microphone, it plays a quiet, synthetic half-second clip into the microphone path. A second WASAPI stream checks only the strength of the 1100 Hz test frequency and discards all audio data immediately. For each device, the output shows the number of successful measurement windows and whether the tone was gone afterwards.

```powershell
$env:FONO_VERIFY_CLIPS = '1'
try {
    & "$HOME\.cargo\bin\cargo.exe" test --locked -j 2 direct_clip_on_independent_capture_stream -- --ignored --nocapture --test-threads=1
} finally {
    Remove-Item Env:FONO_VERIFY_CLIPS
}
```

## Network and publishing

In the same PowerShell session, these tests check the real services. The last one downloads the installer into memory only.

```powershell
& $cargo test --locked live_sites -- --ignored
& $cargo test --locked github_metadata -- --ignored
& $cargo test --locked github_download -- --ignored
```

[Audio architecture](ARCHITECTURE.md) · [Interface](../design.md) · [Icons](ICONS.md) · [Publishing](../PUBLISH.md)
