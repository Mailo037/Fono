# Fono – Agent guide

Fono is a Windows app for microphone, monitoring, voice effects and soundboard. Answer in the language of the person asking. Use the labels shown in their interface (English or German). If someone wants help with setup, start with the next fitting step in Fono.

## Which guide fits?

| Request | Start here |
| --- | --- |
| What can Fono do? | [Product and download](README.md) |
| First setup, Discord | [Step-by-step setup](SETUP.md) |
| No sound, something is missing | [Troubleshooting](docs/TROUBLESHOOTING.md) |
| Clips, shortcuts, volume, effects | [Usage](docs/USAGE.md) |
| Install a new version | [Update help](docs/UPDATES.md) |
| Source code, build, tests | [Development](docs/DEVELOPMENT.md) and [audio architecture](docs/ARCHITECTURE.md) |
| Publish a version for others | [Release process](PUBLISH.md) |

## Helping users

1. **Clarify the goal.** Listen locally, send to Discord or install an update? Use screenshots and error messages already shown. If needed, ask specifically for the status shown at the top and the audio route under **Settings (gear) → About Fono**. The originally released 0.1.0 may not have this page yet.
2. **Narrow it down locally.** Turn the headphones down. With the mix stopped, test a soundboard clip, then the voice with **Monitor**. If that already fails, first check the affected device, level and mute.
3. **Check the target app.** For "I hear the clip, Discord doesn't", first tell soundboard and Market apart. Market previews stay local. **Headphones only** means no mix is being sent. If the mix is running, use the table below.
4. **Confirm the result.** In the target app's microphone test, outside a call, check voice and soundboard clip separately. **Live · Direct** only confirms the effect's response. A local level does not confirm that Discord receives anything.
5. **Follow up precisely.** Name the display you expect and, if it fails, ask for exactly the missing result. Say what you checked yourself and what is still open.

| Observation | Next check |
| --- | --- |
| **Set up** stays visible | Is Equalizer APO installed separately? Is the physical microphone enabled in the Device Selector under capture devices? Before installation, point out the system-wide change to Protected AudioDG in [SETUP.md](SETUP.md). |
| **Live · Direct**, only voice in Discord | Choose the same microphone in both apps. Turn off **Bypass System Audio Input Processing** in Discord. Turn on Windows audio enhancements. Raw mode bypasses Equalizer APO. |
| Virtual cable | Choose the same recording device in Fono and Discord, for VB-CABLE **CABLE Output**. Both cable ends must be active. Discord auto only applies here. On first launch Fono picks an installed cable itself, otherwise **Same as mic**. After that only the user decides. |
| Voice or clip cuts out | Check the noise gate and Discord's noise suppression one at a time. Test again after each step. |
| Update missing | Tell the app update under **Settings → About Fono** apart from **Update** for the microphone effect. Check the path of the running EXE. The preview does not install app updates. |

## Protect user data and running audio

- Installation in `%LOCALAPPDATA%\Programs\Fono`, profile in `%LOCALAPPDATA%\Fono\fono.json`, downloads in `%LOCALAPPDATA%\Fono\Clips`. Preview and installed app share the profile. **Never overwrite `fono.json`.** No private data in the repository.
- Status, version and error text are usually enough for a diagnosis. If needed, check `%TEMP%\fono-setup.log` locally for the last relevant error. Remove user names, paths, device IDs and clip names before sharing.
- No admin rights outside the intended setup through **Set up**. Start Fono itself without elevated rights. Do not replace anyone else's Equalizer APO configurations.
- A restart interrupts a running mix. **Stop mix** can make the original microphone audible again. To mute safely, use the device or the target app. End active calls before a signal test.
- Updating an installation is not the same as publishing a release. A support request is not an order to create a tag or release.

## Working on the code

- Rust 2024, GPUI 0.3 and CPAL/WASAPI. State is in `src/ui.rs`, the view in `src/ui/view.rs`. Build the interface according to [design.md](design.md), with values from `src/theme.rs` and icons from `src/icons.rs`.
- Keep visible text short, in German and English, with `t("Deutsch", "English")` from `src/lang.rs`. Write documentation, [CHANGELOG.md](CHANGELOG.md), release notes, commit messages, and the messages of scripts and workflows in English. The setup clips in `assets/steps` exist in both languages, see the [development guide](docs/DEVELOPMENT.md). Keep README.md to what Fono does; how-to content goes in the guides above.
- `src/market.rs` loads data from uwupad.me and Myinstants. Previews only through `engine::Preview` on the headphones, never into the microphone.
- `src/mix.rs` mixes, `src/engine.rs` manages streams, `src/routing.rs` devices and settings. `src/hotkeys.rs` registers Windows shortcuts, `src/update.rs` checks releases.
- `Direct/` contains the separate Cargo project for the microphone effect and the setup scripts. After changes to `src/bus.rs`, `src/voice.rs` or `Direct/plugin.rs`, tell the user to click **Update** once in Fono and confirm the Windows prompt.
- **Never build or test on the user's computers.** No `build.ps1`, no `cargo build`, `check`, `test` or `run`. GitHub does it: a push to `main` starts [Windows CI](.github/workflows/ci.yml), and [Prepare Windows installer](.github/workflows/installer.yml) builds an app to try. The commands are in the [development guide](docs/DEVELOPMENT.md#build-and-test-on-github). Test only what is needed, once.
- Work directly on `main`, without branches. Pull before you start. Commit and push only when the user asks.
- PC0373 is for small changes, one project at a time. Large work and tests with real sound belong on the main computer, PC0372.
- On GitHub, `build.ps1 -Test` checks app and effect, `build.ps1 -Installer` builds the setup in `dist` and the effect in `target/package/Direct/FonoDirect.dll`. Optional tests for the Market, microphone modes, updates and test tone are in the [development guide](docs/DEVELOPMENT.md).
