# Publish Fono for Windows

This guide is for people who release a version. Users can read [Setup](SETUP.md) and [Updates](docs/UPDATES.md). The steps follow the [installer workflow](.github/workflows/installer.yml).

## 1. Prepare the version

- Choose a new stable version `X.Y.Z`. Update `version` in [Cargo.toml](Cargo.toml) and the entry for the `fono` package in [Cargo.lock](Cargo.lock). Check that there are no unintended dependency changes.
- Write down the visible changes, known limits and any steps needed after the update in [CHANGELOG.md](CHANGELOG.md), in English. Use the same text for the release notes. If `src/bus.rs`, `src/voice.rs` or `Direct/plugin.rs` changed, mention **Update** for the microphone effect.
- Close Fono and run `.\build.ps1 -Test`. For a local trial run with Inno Setup 6, use `.\build.ps1 -Installer -Test`. The files end up in `dist\`. See [Development](docs/DEVELOPMENT.md).
- Build the Stream-Deck plugin with `.\build.ps1 -Plugin`. This creates `dist\Fono-X.Y.Z.streamDeckPlugin` alongside the installer.
- Check the intended commit on `main` and the result of [Windows CI](.github/workflows/ci.yml). Do not include user profiles, audio files, logs or private screenshots in the release.

## 2. Build the package

Open [Actions → Prepare Windows installer](https://github.com/Mailo037/Fono/actions/workflows/installer.yml) and choose **Run workflow**.

| Input | Value |
| --- | --- |
| Branch | `main` |
| `version` | exactly as in Cargo.toml, without `v` |
| `draft` off | Only the `fono-windows` artifact, available for seven days |
| `draft` on | Also an unpublished release draft with tag `vX.Y.Z` and generated notes |

Wait until Windows CI is green for the commit. The workflow stops otherwise, because it does not repeat the tests. It builds on Windows. It also includes the Stream-Deck plugin in the artifact and draft release. It publishes nothing automatically. If you start a new run with a draft after a trial run, check the files of **that** run before releasing.

## 3. Check exactly the release package

Download both files from the draft or the unpacked artifact into the same folder. Run the check there with PowerShell 7. Replace the example version.

```powershell
$version = '0.2.0'
$name = "Fono-$version-Setup-x64.exe"
$hash = (Get-FileHash -LiteralPath $name -Algorithm SHA256).Hash.ToLowerInvariant()
$expected = (Get-Content -LiteralPath "$name.sha256" -Raw).Trim()
if ($expected -cne "$hash  $name") { throw 'Checksum or file name does not match.' }
if ((Get-Item -LiteralPath $name).Length -gt 128MB) { throw 'Installer too large.' }
```

- Test a fresh install and an upgrade in a separate Windows test profile. Check launch, the version under **Settings → About Fono**, local clip playback, and existing settings and shortcuts after the upgrade.
- Compare the draft's tag, file name, app version and target commit. Check the generated notes and add the steps for users. If something differs, stop the release and fix the package.

## 4. Release and verify

Open the checked draft under [Releases](https://github.com/Mailo037/Fono/releases). Once approved, publish it as the stable, latest release. The updater uses GitHub's `releases/latest` and expects `vX.Y.Z` and `Fono-X.Y.Z-Setup-x64.exe` with a `sha256:…` digest provided by GitHub.

1. Check [the latest release](https://github.com/Mailo037/Fono/releases/latest) and both downloads. Compare the installer's digest with the local checksum.
2. With an older installed version that has the updater, check **Settings → About Fono → Check for updates → Install and restart**. Then check the version and profile. The originally released version 0.1.0 needs the manual download.
3. The `github_download` [network test](docs/DEVELOPMENT.md#network-and-publishing) also checks the public installer in memory. It does not run it.
