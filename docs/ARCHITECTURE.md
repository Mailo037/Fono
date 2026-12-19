# Audio in Fono

Fono uses Rust with [GPUI 0.3](https://gpui.rs/) and draws natively on Windows through Direct3D 11. Versions are pinned in Cargo.lock.

CPAL uses WASAPI shared mode and Windows audio prioritisation. The microphone clocks the mono mixer. The mixer adds clips with linear sample-rate conversion and limits peaks with about 2 ms of look-ahead and smooth gain changes.

The two outputs correct clock drift separately. Their reserve starts at 10 ms on top of the requested block and grows step by step to at most 40 ms after buffer underruns. This is not a measurement of total latency. The app opens the monitor only when needed. Bluetooth, drivers and games add delay.

For headphone output (**Monitor**, local playback and previews), Fono opens a WASAPI shared-mode stream with `AudioCategory_GameChat`. Windows leaves this stream out of process loopback capture (for example Discord screen sharing with all sounds) without turning down other programs. Classic device-wide WASAPI loopback ("desktop audio" on the same output device) always mixes all shared-mode streams of that device.

The audio engine chooses between local preview, virtual cable and direct microphone effect. The replaceable `RoutingProvider` in `src/routing.rs` detects [VB-CABLE](https://vb-audio.com/Cable/) and [Virtual Audio Cable](https://vac.muzychenko.net/en/). [WASAPI loopback](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) reads the playback of an existing device. It cannot write samples into a physical microphone.

## Direct mix

The official installer of [Equalizer APO 1.4.2](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) sets `DisableProtectedAudioDG` to 1 system-wide. The effects remain even when the app is closed. Fono's setup requires this version to be installed already. Fono opens the Windows admin prompt only after a click on **Set up**. The interface runs without admin rights.

`Direct/configure.ps1` creates [device filters](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/) for physical inputs enabled in the Device Selector. It refuses to change main configurations that are not its own. Each rule contains the full device GUID, `Stage: capture` and a checked, unique slot. The VST library from `Direct/plugin.rs` is copied to the protected plugin folder as `FonoDirect-<Hash>.dll`. It processes only the currently selected slot.

`src/bus.rs` shares a 65,600-byte, file-backed ring buffer with the effect. It contains only clip data and control values. The microphone track never enters this buffer. A regular stop clears the clip part. After a crash, up to 16,384 clip samples can remain there. After 500 ms without new data, the effect passes the voice through unchanged. The clip path buffers 20 ms on top of the audio block. For Monitor, Fono uses the already processed input signal. If there is no response, Fono reports the missing effect.
