use crate::{
    bus::{self, Mapping, Writer},
    mix::{Controls, Mixer, Pipe, Reader, pipe},
    routing::{Devices, Settings},
};
use crate::lang::t;
use anyhow::{Context, Result, bail, ensure};
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
};

type Fault = Arc<AtomicBool>;
enum Destination {
    Local,
    Cable(Pipe),
    Direct(Writer),
}

fn check_stream(fault: &Fault, error: cpal::Error) {
    use cpal::ErrorKind;
    // WASAPI continues after a capture discontinuity. A missed callback
    // must not tear down the microphone or an unrelated output.
    if !matches!(
        error.kind(),
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
    ) {
        fault.store(true, Relaxed);
    }
}

fn device(id: &str, input: bool) -> Result<Device> {
    let id = id
        .parse()
        .map_err(|_| anyhow::anyhow!("{}", t("Bitte ein Gerät auswählen.", "Please choose a device.")))?;
    let d = cpal::default_host()
        .device_by_id(&id)
        .context(t("Gerät getrennt. Liste aktualisieren.", "Device disconnected. Refresh the list."))?;
    // CPAL can open a loopback capture on a render device. Never let a saved
    // output ID be used as a physical microphone.
    ensure!(
        if input {
            d.supports_input()
        } else {
            d.supports_output()
        },
        t("Falsche Geräterichtung.", "Wrong device direction.")
    );
    Ok(d)
}

fn output(
    d: &Device,
    render: impl FnMut(&mut [f32]) + Send + 'static,
    fault: Fault,
) -> Result<Stream> {
    let cfg = d.default_output_config()?;
    let channels = cfg.channels() as usize;
    fn typed<T: SizedSample + FromSample<f32>>(
        d: &Device,
        config: StreamConfig,
        channels: usize,
        mut render: impl FnMut(&mut [f32]) + Send + 'static,
        fault: Fault,
    ) -> Result<Stream> {
        // Reuse a mono scratch buffer across callbacks. Write front L/R only
        // on surround hardware, keeping LFE and unused channels silent.
        let mut scratch = vec![0.; config.sample_rate as usize / 10];
        Ok(d.build_output_stream(
            config,
            move |data: &mut [T], _| {
                for block in data.chunks_mut(scratch.len() * channels) {
                    let mono = &mut scratch[..block.len() / channels];
                    render(mono);
                    for (value, frame) in mono.iter().zip(block.chunks_exact_mut(channels)) {
                        frame[..channels.min(2)].fill(T::from_sample(*value));
                        if channels > 2 {
                            frame[2..].fill(T::EQUILIBRIUM);
                        }
                    }
                }
            },
            move |error| check_stream(&fault, error),
            None,
        )?)
    }
    let stream = match cfg.sample_format() {
        SampleFormat::F32 => typed::<f32>(d, cfg.into(), channels, render, fault),
        SampleFormat::I16 => typed::<i16>(d, cfg.into(), channels, render, fault),
        SampleFormat::I32 => typed::<i32>(d, cfg.into(), channels, render, fault),
        _ => bail!("{}", t("Ausgabeformat nicht unterstützt. 16 oder 32 Bit wählen.", "Output format not supported. Choose 16 or 32 bit.")),
    }?;
    stream.play()?;
    Ok(stream)
}

fn sink(id: &str, pipe: Pipe, rate: u32, fault: Fault) -> Result<Stream> {
    let d = device(id, false)?;
    let mut reader = Reader::new(pipe, rate, d.default_output_config()?.sample_rate());
    output(
        &d,
        move |samples| {
            reader.prepare(samples.len());
            for v in samples {
                *v = reader.read();
            }
        },
        fault,
    )
}

fn capture<T: SizedSample>(
    d: &Device,
    cfg: StreamConfig,
    controls: Arc<Controls>,
    mut send: Destination,
    monitor: Pipe,
    fault: Fault,
) -> Result<Stream>
where
    f32: FromSample<T>,
{
    let channels = cfg.channels as usize;
    let mut mixer = Mixer::with_voice(controls.clone(), cfg.sample_rate);
    let stream = d.build_input_stream(
        cfg,
        move |data: &[T], _| {
            let listen = controls.listening.load(Relaxed);
            mixer.begin();
            for frame in data.chunks_exact(channels) {
                let mic =
                    frame.iter().map(|&v| v.to_sample::<f32>()).sum::<f32>() / channels as f32;
                let local = match &mut send {
                    Destination::Local => mixer.sample(mic).1,
                    Destination::Cable(queue) => {
                        let (mix, local) = mixer.sample(mic);
                        queue.force_push(mix);
                        local
                    }
                    Destination::Direct(writer) => {
                        let (clip, local) = mixer.direct_sample(mic);
                        writer.add(clip);
                        local
                    }
                };
                if listen {
                    monitor.force_push(local);
                }
            }
            if let Destination::Direct(writer) = &send {
                writer.publish(controls.voice_gain(), controls.voice());
            }
            mixer.finish();
        },
        move |error| check_stream(&fault, error),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

// Fields drop in order. CPAL joins its worker on Stream::drop, so the
// producer is closed before the consumers, even on a window close.
/// Plays one clip on the headphones only. It never reaches the microphone.
pub struct Preview {
    _stream: Stream,
    done: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
    fault: Fault,
}

impl Preview {
    pub fn start(devices: &Devices, settings: &Settings, clip: Arc<crate::clips::Clip>) -> Result<Self> {
        let d = Engine::headphones(devices, settings)?;
        let rate = d.default_output_config()?.sample_rate();
        let step = clip.rate as f64 / rate as f64;
        let gain = settings.clip_gain as f32 / 100.;
        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        let progress = Arc::new(AtomicU32::new(0));
        let cursor = progress.clone();
        let fault = Fault::default();
        let mut pos = 0.;
        let stream = output(
            &d,
            move |samples| {
                for v in samples {
                    *v = match clip.read(pos) {
                        Some(x) => {
                            pos += step;
                            x * gain
                        }
                        None => {
                            flag.store(true, Relaxed);
                            0.
                        }
                    };
                }
                cursor.store(clip.progress(pos).to_bits(), Relaxed);
            },
            fault.clone(),
        )?;
        Ok(Self {
            _stream: stream,
            done,
            progress,
            fault,
        })
    }

    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Relaxed))
    }

    pub fn finished(&self) -> bool {
        self.done.load(Relaxed) || self.fault.load(Relaxed)
    }
}

pub struct Engine {
    _mic: Option<Stream>,
    _send: Option<Stream>,
    direct: Option<(Arc<Mapping>, std::time::Instant)>,
    phones: Option<Stream>,
    pub controls: Arc<Controls>,
    pub rate: u32,
    monitor: Pipe,
    main_fault: Fault,
    monitor_fault: Fault,
}

impl Engine {
    pub fn microphone(
        devices: &Devices,
        settings: &Settings,
        muted: bool,
        broadcast: bool,
    ) -> Result<Self> {
        ensure!(
            devices.mics.iter().any(|d| d.id == settings.mic),
            t("Mikrofon auswählen.", "Choose a microphone.")
        );
        let mic = device(&settings.mic, true)?;
        let cfg = mic
            .default_input_config()
            .context(t("Mikrofonformat nicht verfügbar.", "Microphone format not available."))?;
        let rate = cfg.sample_rate();
        let controls = Controls::new(settings);
        controls.muted.store(muted, Relaxed);
        let monitor = pipe(rate);
        let fault = Fault::default();
        let mut direct = None;
        let (output, send) = if broadcast && settings.direct {
            devices.validate(settings)?;
            let slot = bus::slot(&settings.mic).context(t("Ungültige Mikrofon-ID.", "Invalid microphone ID."))?;
            let map = Arc::new(
                Mapping::open(bus::PATH)
                    .context(t("Fono Direct fehlt. Mikrofoneffekt einrichten.", "Fono Direct is missing. Set up the microphone effect."))?,
            );
            let writer = Writer::new(map.clone(), slot, rate, controls.voice_gain());
            direct = Some((map, std::time::Instant::now()));
            (None, Destination::Direct(writer))
        } else if broadcast {
            devices.validate(settings)?;
            let route = devices.route(settings).context(t("Ausgang fehlt.", "Output is missing."))?;
            device(&route.capture.id, true).context(t("Kabel-Eingang fehlt.", "Cable input is missing."))?;
            let queue = pipe(rate);
            let output = sink(&route.render.id, queue.clone(), rate, fault.clone())
                .context(t("Virtuelles Kabel nicht verfügbar.", "Virtual cable not available."))?;
            (Some(output), Destination::Cable(queue))
        } else {
            (None, Destination::Local)
        };
        let input = match cfg.sample_format() {
            SampleFormat::F32 => capture::<f32>(
                &mic,
                cfg.into(),
                controls.clone(),
                send,
                monitor.clone(),
                fault.clone(),
            ),
            SampleFormat::I16 => capture::<i16>(
                &mic,
                cfg.into(),
                controls.clone(),
                send,
                monitor.clone(),
                fault.clone(),
            ),
            SampleFormat::I32 => capture::<i32>(
                &mic,
                cfg.into(),
                controls.clone(),
                send,
                monitor.clone(),
                fault.clone(),
            ),
            _ => bail!("{}", t("Mikrofonformat nicht unterstützt. 16 oder 32 Bit wählen.", "Microphone format not supported. Choose 16 or 32 bit.")),
        }
        .context(t("Mikrofon nicht verfügbar. Windows-Zugriff prüfen.", "Microphone not available. Check Windows access."))?;
        Ok(Self {
            _mic: Some(input),
            _send: output,
            direct,
            phones: None,
            controls,
            rate,
            monitor,
            main_fault: fault,
            monitor_fault: Fault::default(),
        })
    }

    /// An explicit pad click while stopped opens only the physical output.
    pub fn audition(devices: &Devices, settings: &Settings) -> Result<Self> {
        let d = Self::headphones(devices, settings)?;
        let rate = d.default_output_config()?.sample_rate();
        let controls = Controls::new(settings);
        controls.listening.store(true, Relaxed);
        let mut mixer = Mixer::new(controls.clone(), rate);
        let fault = Fault::default();
        let stream = output(
            &d,
            move |samples| {
                mixer.begin();
                for v in samples {
                    *v = mixer.sample(0.).1;
                }
                mixer.finish();
            },
            fault.clone(),
        )?;
        Ok(Self {
            _mic: None,
            _send: None,
            direct: None,
            phones: Some(stream),
            controls,
            rate,
            monitor: pipe(rate),
            main_fault: fault,
            monitor_fault: Fault::default(),
        })
    }

    pub fn is_live(&self) -> bool {
        self._send.is_some() || self.direct.is_some()
    }

    pub fn connecting(&self) -> bool {
        self.direct
            .as_ref()
            .is_some_and(|(m, _)| !m.page().connected())
    }

    pub fn effect_missing(&self) -> bool {
        self.direct
            .as_ref()
            .is_some_and(|(m, start)| start.elapsed().as_secs() >= 3 && !m.page().connected())
    }
    /// The installed effect answers, but predates voice effects.
    pub fn effect_outdated(&self) -> bool {
        self.direct.as_ref().is_some_and(|(m, _)| {
            let p = m.page();
            p.connected() && p.version.load(Relaxed) != bus::EFFECT_VERSION
        })
    }
    pub fn previewing_clip(&self) -> bool {
        self._mic.is_none()
    }

    fn headphones(devices: &Devices, settings: &Settings) -> Result<Device> {
        ensure!(
            devices.phones.iter().any(|d| d.id == settings.phones),
            t("Kopfhörer auswählen.", "Choose headphones.")
        );
        device(&settings.phones, false)
    }

    pub fn set_monitor(&mut self, devices: &Devices, settings: &Settings, on: bool) -> Result<()> {
        self.controls.listening.store(false, Relaxed);
        self.phones.take();
        self.monitor_fault.store(false, Relaxed);
        if on {
            Self::headphones(devices, settings)?;
            while self.monitor.pop().is_some() {}
            self.phones = Some(
                sink(
                    &settings.phones,
                    self.monitor.clone(),
                    self.rate,
                    self.monitor_fault.clone(),
                )
                .context(t("Kopfhörer nicht verfügbar.", "Headphones not available."))?,
            );
            self.controls.listening.store(true, Relaxed);
        }
        Ok(())
    }

    pub fn failed(&self) -> bool {
        self.main_fault.load(Relaxed)
    }
    pub fn monitor_failed(&self) -> bool {
        self.monitor_fault.load(Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::WindowsCables;
    #[test]
    fn discontinuity_is_not_a_disconnect() {
        let fault = Fault::default();
        check_stream(&fault, cpal::ErrorKind::Xrun.into());
        check_stream(&fault, cpal::ErrorKind::RealtimeDenied.into());
        assert!(!fault.load(Relaxed));
        check_stream(&fault, cpal::ErrorKind::DeviceNotAvailable.into());
        assert!(fault.load(Relaxed));
    }
    #[test]
    #[ignore = "Requires installed Fono Direct on the local microphones. No clip or recording."]
    fn physical_capture_acknowledges_only_selected_mic() -> Result<()> {
        use std::{thread::sleep, time::Duration};
        let devices = Devices::scan(&WindowsCables)?;
        let mapping = Mapping::open(bus::PATH)?;
        ensure!(
            !mapping.page().connected(),
            "Fono Direct ist bereits aktiv."
        );
        let mut failures = vec![];
        let mut count = 0;
        for mic in devices.mics.iter().filter(|m| m.physical()) {
            let s = Settings {
                mic: mic.id.clone(),
                direct: true,
                monitor_gain: 0,
                ..Settings::default()
            };
            let mut engine = match Engine::microphone(&devices, &s, false, true) {
                Ok(e) => e,
                Err(e) => {
                    eprintln!("{}: {e:?}", mic.name);
                    failures.push(&mic.name);
                    continue;
                }
            };
            for _ in 0..50 {
                sleep(Duration::from_millis(50));
                if !engine.connecting() {
                    break;
                }
            }
            let connected = !engine.connecting() && !engine.failed();
            println!("{}: {} Hz, ACK={connected}", mic.name, engine.rate);
            if connected {
                count += 1;
                let mut monitor = s.clone();
                devices.suggest(&mut monitor);
                if !monitor.phones.is_empty() {
                    for on in [true, false] {
                        engine.set_monitor(&devices, &monitor, on)?;
                        sleep(Duration::from_millis(200));
                        assert_eq!(engine.phones.is_some(), on);
                        assert!(engine.is_live() && !engine.connecting());
                    }
                }
            } else {
                failures.push(&mic.name);
            }
            drop(engine);
            sleep(Duration::from_millis(80));
            ensure!(!mapping.page().connected(), "Effekt nach Stopp noch aktiv");
        }
        ensure!(
            failures.is_empty() && count > 0,
            "Ohne Rückmeldung: {failures:?}"
        );
        Ok(())
    }
    #[test]
    #[ignore = "Explicit local test only. Sends a short synthetic signal on idle, configured microphones."]
    fn direct_clip_on_independent_capture_stream() -> Result<()> {
        use crate::{clips::Clip, discord::another_capture_client};
        use std::{f32::consts::TAU, sync::atomic::AtomicU32, thread::sleep, time::Duration};
        ensure!(
            std::env::var("FONO_VERIFY_CLIPS").as_deref() == Ok("1"),
            "FONO_VERIFY_CLIPS=1 erforderlich."
        );
        let devices = Devices::scan(&WindowsCables)?;
        let mapping = Mapping::open(bus::PATH)?;
        ensure!(!mapping.page().connected(), "Fono Direct läuft bereits.");
        let mut verified = 0;
        let mut missing = Vec::new();
        for mic in devices.selectable_mics(true) {
            if another_capture_client(&mic.id)? {
                println!("{}: belegt, übersprungen", mic.short());
                continue;
            }
            let s = Settings {
                direct: true,
                mic: mic.id.clone(),
                clip_gain: 100,
                ..Default::default()
            };
            let engine = Engine::microphone(&devices, &s, false, true)?;
            for _ in 0..40 {
                sleep(Duration::from_millis(50));
                if !engine.connecting() {
                    break;
                }
            }
            if engine.connecting() {
                println!("{}: keine Rückmeldung", mic.short());
                missing.push(mic.short());
                continue;
            }
            let d = device(&mic.id, true)?;
            let cfg = d.default_input_config()?;
            ensure!(
                cfg.sample_format() == SampleFormat::F32,
                "WASAPI float required"
            );
            let channels = usize::from(cfg.channels());
            let rate = cfg.sample_rate();
            let omega = TAU * 1100. / rate as f32;
            let magnitude = Arc::new(AtomicU32::new(0));
            let result = magnitude.clone();
            let fault = Fault::default();
            let failed = fault.clone();
            let (mut sin, mut cos, mut index) = (0f32, 0f32, 0u32);
            // Discard input immediately. Only the magnitude at 1100 Hz for
            // the current 50 ms window is ever passed to the test thread.
            let probe = d.build_input_stream(
                cfg.into(),
                move |data: &[f32], _| {
                    for frame in data.chunks_exact(channels) {
                        let (a, b) = (omega * index as f32).sin_cos();
                        sin += a * frame[0];
                        cos += b * frame[0];
                        index += 1;
                        if index == rate / 20 {
                            result.store((2. * sin.hypot(cos) / index as f32).to_bits(), Relaxed);
                            (sin, cos, index) = (0., 0., 0);
                        }
                    }
                },
                move |e| check_stream(&failed, e),
                None,
            )?;
            probe.play()?;
            sleep(Duration::from_millis(300));
            let before = f32::from_bits(magnitude.load(Relaxed));
            if another_capture_client(&mic.id)? {
                println!("{}: anderer Client, übersprungen", mic.short());
                continue;
            }
            let samples = (0..rate / 2)
                .map(|i| {
                    let edge = i.min(rate / 2 - 1 - i).min(rate / 100) as f32 / (rate / 100) as f32;
                    (omega * i as f32).sin() * 0.008 * edge
                })
                .collect::<Vec<_>>()
                .into_boxed_slice();
            engine.controls.play(1, Arc::new(Clip { samples, rate }));
            sleep(Duration::from_millis(180));
            let mut good = 0;
            for _ in 0..6 {
                if another_capture_client(&mic.id)? {
                    engine.controls.stop();
                    bail!("Gerät jetzt belegt.");
                }
                if f32::from_bits(magnitude.load(Relaxed)) > 0.0015f32.max(before * 2.) {
                    good += 1;
                }
                sleep(Duration::from_millis(50));
            }
            sleep(Duration::from_millis(240));
            let faded = f32::from_bits(magnitude.load(Relaxed)) < 0.0015f32.max(before * 2.);
            let passed = good >= 5 && faded && !fault.load(Relaxed) && !engine.failed();
            println!(
                "{}: {good}/6, nach Ende abgeklungen={faded}, OK={passed}",
                mic.short()
            );
            if passed {
                verified += 1;
            } else {
                missing.push(mic.short());
            }
            drop(probe);
            drop(engine);
        }
        ensure!(
            verified > 0 && missing.is_empty(),
            "Nicht bestätigt: {missing:?}"
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires local audio hardware. Muted microphone, silent outputs"]
    fn independent_monitor_lifecycle() -> Result<()> {
        let mut settings = Settings::default();
        let devices = Devices::scan(&WindowsCables)?;
        devices.suggest(&mut settings);
        settings.monitor_gain = 0;
        settings.mic_gain = 0;
        settings.clip_gain = 0;
        for live in [false, true] {
            let mut engine = Engine::microphone(&devices, &settings, true, live)?;
            assert!(!engine.previewing_clip());
            assert_eq!(engine.is_live(), live);
            for enabled in [true, false, true, false] {
                engine.set_monitor(&devices, &settings, enabled)?;
                std::thread::sleep(std::time::Duration::from_millis(160));
                assert_eq!(engine.phones.is_some(), enabled);
                assert_eq!(engine.is_live(), live);
                assert!(!engine.failed() && !engine.monitor_failed());
                assert_eq!(engine.controls.peak.load(Relaxed), 0);
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires local Windows cable endpoints. Opens silent render streams only"]
    fn check_local_cables() -> Result<()> {
        let items = Devices::scan(&WindowsCables)?;
        for d in items.mics.iter().chain(&items.phones) {
            let dev = device(&d.id, d.input)?;
            let config = if d.input {
                dev.default_input_config()
            } else {
                dev.default_output_config()
            };
            println!("{} {:?}", d.name, config);
        }
        ensure!(!items.routes.is_empty(), "Kein Paar gefunden.");
        for route in items.routes {
            println!("{} -> {}", route.render.name, route.capture.name);
            let d = device(&route.capture.id, true)?;
            println!("Capture {:?}", d.default_input_config()?);
            for _ in 0..2 {
                let fault = Fault::default();
                let stream = sink(&route.render.id, pipe(48000), 48000, fault.clone())?;
                std::thread::sleep(std::time::Duration::from_millis(150));
                ensure!(!fault.load(Relaxed), "WASAPI-Fehler");
                drop(stream);
            }
        }
        Ok(())
    }
}
