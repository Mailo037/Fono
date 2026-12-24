use crate::{
    bus::{self, Mapping, Writer},
    mix::{Controls, Mixer, Pipe, Reader, pipe},
    routing::{DEFAULT_OUTPUT, Devices, Settings},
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
    _stream: private_output::PrivateStream,
    done: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
    fault: Fault,
}

impl Preview {
    pub fn start(devices: &Devices, settings: &Settings, clip: Arc<crate::clips::Clip>) -> Result<Self> {
        let (endpoint, _) = Engine::headphone_id(devices, settings)?;
        let gain = settings.clip_gain as f32 / 100.;
        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        let progress = Arc::new(AtomicU32::new(0));
        let cursor = progress.clone();
        let fault = Fault::default();
        let (stream, _) = private_output::PrivateStream::start(
            &endpoint,
            move |rate| {
                let step = clip.rate as f64 / rate as f64;
                let mut pos = 0.;
                move |samples: &mut [f32]| {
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
                }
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
    phones: Option<private_output::PrivateStream>,
    /// The device `phones` plays on.
    heard: String,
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
            if let Some(capture) = &route.capture {
                device(&capture.id, true).context(t("Kabel-Eingang fehlt.", "Cable input is missing."))?;
            }
            let queue = pipe(rate);
            let output = sink(&route.render.id, queue.clone(), rate, fault.clone())
                .context(t("Ausgang nicht verfügbar.", "Output not available."))?;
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
            heard: String::new(),
            controls,
            rate,
            monitor,
            main_fault: fault,
            monitor_fault: Fault::default(),
        })
    }

    /// An explicit pad click while stopped opens only the physical output.
    pub fn audition(devices: &Devices, settings: &Settings) -> Result<Self> {
        let (endpoint, heard) = Self::headphone_id(devices, settings)?;
        let controls = Controls::new(settings);
        controls.listening.store(true, Relaxed);
        let mixer_controls = controls.clone();
        let fault = Fault::default();
        let (stream, rate) = private_output::PrivateStream::start(
            &endpoint,
            move |rate| {
                let mut mixer = Mixer::new(mixer_controls, rate);
                move |samples: &mut [f32]| {
                    mixer.begin();
                    for v in samples {
                        *v = mixer.sample(0.).1;
                    }
                    mixer.finish();
                }
            },
            fault.clone(),
        )?;
        Ok(Self {
            _mic: None,
            _send: None,
            direct: None,
            phones: Some(stream),
            heard,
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

    /// The device the headphones play on, while they are open.
    pub fn heard(&self) -> Option<&str> {
        self.phones.is_some().then_some(self.heard.as_str())
    }

    /// The Windows endpoint of the headphones and their ID in the device list.
    fn headphone_id(devices: &Devices, settings: &Settings) -> Result<(String, String)> {
        let phones = devices.headphones(settings).context(if settings.phones == DEFAULT_OUTPUT {
            t("Windows-Standardausgabe nicht nutzbar. Kopfhörer auswählen.", "Windows default output not usable. Choose headphones.")
        } else {
            t("Kopfhörer auswählen.", "Choose headphones.")
        })?;
        let _ = device(&phones.id, false)?;
        let id = phones
            .id
            .parse::<cpal::DeviceId>()
            .map_err(|_| anyhow::anyhow!("{}", t("Kopfhörer auswählen.", "Choose headphones.")))?;
        Ok((id.id().to_owned(), phones.id.clone()))
    }

    pub fn set_monitor(&mut self, devices: &Devices, settings: &Settings, on: bool) -> Result<()> {
        self.controls.listening.store(false, Relaxed);
        self.phones.take();
        self.monitor_fault.store(false, Relaxed);
        if on {
            let (endpoint, heard) = Self::headphone_id(devices, settings)?;
            while self.monitor.pop().is_some() {}
            let pipe = self.monitor.clone();
            let in_rate = self.rate;
            let (stream, _) = private_output::PrivateStream::start(
                &endpoint,
                move |out_rate| {
                    let mut reader = Reader::new(pipe, in_rate, out_rate);
                    move |samples: &mut [f32]| {
                        reader.prepare(samples.len());
                        for v in samples {
                            *v = reader.read();
                        }
                    }
                },
                self.monitor_fault.clone(),
            )
            .context(t("Kopfhörer nicht verfügbar.", "Headphones not available."))?;
            self.phones = Some(stream);
            self.heard = heard;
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

/// WASAPI shared-mode output tagged as `AudioCategory_GameChat`.
/// Windows excludes `AudioCategory_GameChat` render streams from process
/// loopback capture (such as screen sharing with all system audio) without
/// triggering communications ducking on other applications.
mod private_output {
    use super::Fault;
    use crate::lang::t;
    use anyhow::{Context, Result, bail, ensure};
    use cpal::{FromSample, SizedSample};
    use std::{
        ffi::c_void,
        mem::{align_of, size_of},
        ptr,
        slice,
        sync::{Arc, atomic::Ordering::Relaxed, mpsc},
        thread,
    };
    use windows::{
        Win32::{
            Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT},
            Media::Audio::{
                AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                AUDCLNT_STREAMOPTIONS_NONE, AudioCategory_GameChat, AudioClientProperties,
                IAudioClient2, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator,
                WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
            },
            System::{
                Com::{
                    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                    CoTaskMemFree, CoUninitialize,
                },
                Threading::{
                    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
                    SetEvent, WaitForMultipleObjects,
                },
            },
        },
        core::{BOOL, GUID, HSTRING, w},
    };

    const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 3;
    const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
    const SUBTYPE_PCM: GUID = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
    const SUBTYPE_IEEE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) enum OutputFormat {
        F32,
        I16,
        I32,
    }

    struct EventHandle(HANDLE);
    unsafe impl Send for EventHandle {}
    unsafe impl Sync for EventHandle {}
    impl Drop for EventHandle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    struct CoTaskMem(*mut c_void);
    impl Drop for CoTaskMem {
        fn drop(&mut self) {
            unsafe { CoTaskMemFree(Some(self.0)) }
        }
    }

    struct Mmcss(HANDLE);
    impl Drop for Mmcss {
        fn drop(&mut self) {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(self.0);
            }
        }
    }

    pub(super) struct PrivateStream {
        stop: Arc<EventHandle>,
        worker: Option<thread::JoinHandle<()>>,
    }

    impl Drop for PrivateStream {
        fn drop(&mut self) {
            unsafe {
                let _ = SetEvent(self.stop.0);
            }
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }

    pub(super) unsafe fn parse_mix_format(ptr: *const WAVEFORMATEX) -> Result<(u32, usize, OutputFormat)> {
        let fmt = unsafe { ptr::read_unaligned(ptr) };
        let rate = fmt.nSamplesPerSec;
        let channels = fmt.nChannels as usize;
        let bits = fmt.wBitsPerSample;
        let tag = fmt.wFormatTag;
        ensure!(
            rate > 0 && channels > 0,
            t("Ausgabeformat nicht verfügbar.", "Output format not available.")
        );
        let sample = if tag == WAVE_FORMAT_IEEE_FLOAT_TAG && bits == 32 {
            OutputFormat::F32
        } else if tag == WAVE_FORMAT_PCM as u16 && bits == 16 {
            OutputFormat::I16
        } else if tag == WAVE_FORMAT_PCM as u16 && bits == 32 {
            OutputFormat::I32
        } else if tag == WAVE_FORMAT_EXTENSIBLE_TAG
            && fmt.cbSize as usize >= size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()
        {
            let ext = unsafe { ptr::read_unaligned(ptr.cast::<WAVEFORMATEXTENSIBLE>()) };
            let sub = ext.SubFormat;
            if sub == SUBTYPE_IEEE_FLOAT && bits == 32 {
                OutputFormat::F32
            } else if sub == SUBTYPE_PCM && bits == 16 {
                OutputFormat::I16
            } else if sub == SUBTYPE_PCM && bits == 32 {
                OutputFormat::I32
            } else {
                bail!(
                    "{}",
                    t(
                        "Ausgabeformat nicht unterstützt. 16 oder 32 Bit wählen.",
                        "Output format not supported. Choose 16 or 32 bit."
                    )
                );
            }
        } else {
            bail!(
                "{}",
                t(
                    "Ausgabeformat nicht unterstützt. 16 oder 32 Bit wählen.",
                    "Output format not supported. Choose 16 or 32 bit."
                )
            );
        };
        Ok((rate, channels, sample))
    }

    pub(super) fn write_typed<T: SizedSample + FromSample<f32>>(
        dst: &mut [T],
        channels: usize,
        scratch: &mut [f32],
        render: &mut impl FnMut(&mut [f32]),
    ) {
        // Reuse a mono scratch buffer across callbacks. Write front L/R only
        // on surround hardware, keeping LFE and unused channels silent.
        for block in dst.chunks_mut(scratch.len() * channels) {
            let mono = &mut scratch[..block.len() / channels];
            render(mono);
            for (value, frame) in mono.iter().zip(block.chunks_exact_mut(channels)) {
                frame[..channels.min(2)].fill(T::from_sample(*value));
                if channels > 2 {
                    frame[2..].fill(T::EQUILIBRIUM);
                }
            }
        }
    }

    impl PrivateStream {
        pub(super) fn start<F, R>(
            endpoint_id: &str,
            make_render: F,
            fault: Fault,
        ) -> Result<(Self, u32)>
        where
            F: FnOnce(u32) -> R + Send + 'static,
            R: FnMut(&mut [f32]) + 'static,
        {
            let stop = Arc::new(EventHandle(unsafe {
                CreateEventW(None, true, false, None)
                    .context("Failed to create stop event")?
            }));
            let worker_stop = stop.clone();
            let id = endpoint_id.to_owned();
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32>>(1);
            let worker = thread::Builder::new()
                .name("fono-monitor".into())
                .spawn(move || {
                    run_worker(&id, worker_stop, make_render, fault, ready_tx);
                })
                .context("Failed to spawn monitor audio thread")?;
            match ready_rx.recv() {
                Ok(Ok(rate)) => Ok((
                    Self {
                        stop,
                        worker: Some(worker),
                    },
                    rate,
                )),
                Ok(Err(err)) => {
                    let _ = worker.join();
                    Err(err)
                }
                Err(_) => {
                    let _ = worker.join();
                    bail!(
                        "{}",
                        t("Kopfhörer nicht verfügbar.", "Headphones not available.")
                    );
                }
            }
        }
    }

    fn run_worker<F, R>(
        endpoint_id: &str,
        stop: Arc<EventHandle>,
        make_render: F,
        fault: Fault,
        ready: mpsc::SyncSender<Result<u32>>,
    ) where
        F: FnOnce(u32) -> R,
        R: FnMut(&mut [f32]),
    {
        unsafe {
            if let Err(err) = CoInitializeEx(None, COINIT_MULTITHREADED).ok() {
                let _ = ready.send(Err(err.into()));
                return;
            }
            let _apartment = Apartment;
            let setup = (|| -> Result<(
                IAudioClient2,
                IAudioRenderClient,
                EventHandle,
                u32,
                u32,
                usize,
                OutputFormat,
            )> {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let device = enumerator.GetDevice(&HSTRING::from(endpoint_id))?;
                let open = |private: bool| -> Result<(IAudioClient2, u32, usize, OutputFormat)> {
                    let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
                    if private {
                        let props = AudioClientProperties {
                            cbSize: size_of::<AudioClientProperties>() as u32,
                            bIsOffload: BOOL(0),
                            eCategory: AudioCategory_GameChat,
                            Options: AUDCLNT_STREAMOPTIONS_NONE,
                        };
                        let _ = client.SetClientProperties(&props);
                    }
                    let mix_ptr = client.GetMixFormat()?;
                    let _free = CoTaskMem(mix_ptr.cast());
                    let (rate, channels, format) = parse_mix_format(mix_ptr)?;
                    client.Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                        0,
                        0,
                        mix_ptr,
                        None,
                    )?;
                    Ok((client, rate, channels, format))
                };
                // Fall back to default category only if an unusual driver rejects GameChat.
                let (client, rate, channels, format) = open(true).or_else(|_| open(false))?;
                let audio_event = EventHandle(CreateEventW(None, false, false, None)?);
                client.SetEventHandle(audio_event.0)?;
                let buffer_frames = client.GetBufferSize()?;
                let render_client: IAudioRenderClient = client.GetService()?;
                client.Start()?;
                Ok((
                    client,
                    render_client,
                    audio_event,
                    buffer_frames,
                    rate,
                    channels,
                    format,
                ))
            })();
            let (client, render_client, audio_event, buffer_frames, rate, channels, format) =
                match setup {
                    Ok(v) => v,
                    Err(err) => {
                        let _ = ready.send(Err(err));
                        return;
                    }
                };
            let mut render = make_render(rate);
            let mut scratch = vec![0.0f32; (rate as usize / 10).max(1)];
            let mut task_index = 0u32;
            let _mmcss = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task_index)
                .ok()
                .map(Mmcss);
            if ready.send(Ok(rate)).is_err() {
                let _ = client.Stop();
                return;
            }
            let handles = [stop.0, audio_event.0];
            loop {
                let wait = WaitForMultipleObjects(&handles, false, 2000);
                if wait == WAIT_OBJECT_0 {
                    break;
                }
                if wait == WAIT_FAILED {
                    fault.store(true, Relaxed);
                    break;
                }
                if wait != WAIT_TIMEOUT && wait.0 != WAIT_OBJECT_0.0 + 1 {
                    continue;
                }
                let padding = match client.GetCurrentPadding() {
                    Ok(p) => p,
                    Err(_) => {
                        fault.store(true, Relaxed);
                        break;
                    }
                };
                let available = buffer_frames.saturating_sub(padding);
                if available == 0 {
                    continue;
                }
                let ptr = match render_client.GetBuffer(available) {
                    Ok(p) => p,
                    Err(_) => {
                        fault.store(true, Relaxed);
                        break;
                    }
                };
                let total = available as usize * channels;
                match format {
                    OutputFormat::F32 => {
                        debug_assert_eq!(ptr.align_offset(align_of::<f32>()), 0);
                        let dst = slice::from_raw_parts_mut(ptr.cast::<f32>(), total);
                        write_typed(dst, channels, &mut scratch, &mut render);
                    }
                    OutputFormat::I16 => {
                        debug_assert_eq!(ptr.align_offset(align_of::<i16>()), 0);
                        let dst = slice::from_raw_parts_mut(ptr.cast::<i16>(), total);
                        write_typed(dst, channels, &mut scratch, &mut render);
                    }
                    OutputFormat::I32 => {
                        debug_assert_eq!(ptr.align_offset(align_of::<i32>()), 0);
                        let dst = slice::from_raw_parts_mut(ptr.cast::<i32>(), total);
                        write_typed(dst, channels, &mut scratch, &mut render);
                    }
                }
                if render_client.ReleaseBuffer(available, 0).is_err() {
                    fault.store(true, Relaxed);
                    break;
                }
            }
            let _ = client.Stop();
        }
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
            ensure!(!mapping.page().connected(), "Effect still active after stop");
        }
        ensure!(
            failures.is_empty() && count > 0,
            "No response: {failures:?}"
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
            "FONO_VERIFY_CLIPS=1 required."
        );
        let devices = Devices::scan(&WindowsCables)?;
        let mapping = Mapping::open(bus::PATH)?;
        ensure!(!mapping.page().connected(), "Fono Direct is already running.");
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
            engine.controls.play(1, Arc::new(Clip { samples, rate }), 100);
            sleep(Duration::from_millis(180));
            let mut good = 0;
            for _ in 0..6 {
                if another_capture_client(&mic.id)? {
                    engine.controls.stop();
                    bail!("Device is in use now.");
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
            "Not confirmed: {missing:?}"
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
    fn parse_mix_format_and_channel_mapping() {
        use private_output::{OutputFormat, parse_mix_format, write_typed};
        use windows::{
            Win32::Media::Audio::{WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE},
            core::GUID,
        };

        let make_ex = |tag: u16, channels: u16, rate: u32, bits: u16| WAVEFORMATEX {
            wFormatTag: tag,
            nChannels: channels,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * u32::from(channels) * u32::from(bits / 8),
            nBlockAlign: channels * (bits / 8),
            wBitsPerSample: bits,
            cbSize: 0,
        };

        unsafe {
            let f32_ex = make_ex(3, 2, 48000, 32);
            assert_eq!(parse_mix_format(&f32_ex).unwrap(), (48000, 2, OutputFormat::F32));

            let i16_ex = make_ex(WAVE_FORMAT_PCM as u16, 2, 44100, 16);
            assert_eq!(parse_mix_format(&i16_ex).unwrap(), (44100, 2, OutputFormat::I16));

            let i32_ex = make_ex(WAVE_FORMAT_PCM as u16, 6, 96000, 32);
            assert_eq!(parse_mix_format(&i32_ex).unwrap(), (96000, 6, OutputFormat::I32));

            let bad_bits = make_ex(WAVE_FORMAT_PCM as u16, 2, 48000, 24);
            assert!(parse_mix_format(&bad_bits).is_err());

            let zero_ch = make_ex(3, 0, 48000, 32);
            assert!(parse_mix_format(&zero_ch).is_err());

            let mut ext = WAVEFORMATEXTENSIBLE::default();
            ext.Format = make_ex(0xFFFE, 6, 48000, 32);
            ext.Format.cbSize = 22;
            ext.SubFormat = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
            assert_eq!(
                parse_mix_format(&raw const ext.Format).unwrap(),
                (48000, 6, OutputFormat::F32)
            );
            ext.Format.wBitsPerSample = 16;
            ext.SubFormat = GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
            assert_eq!(
                parse_mix_format(&raw const ext.Format).unwrap(),
                (48000, 6, OutputFormat::I16)
            );
        }

        // Surround 5.1 output: mono fills front L/R only and keeps rear/LFE silent.
        let mut surround = vec![99.0f32; 4 * 6];
        let mut scratch = vec![0.0f32; 2];
        let mut step = 0usize;
        write_typed(&mut surround, 6, &mut scratch, &mut |mono| {
            for s in mono {
                step += 1;
                *s = step as f32 * 0.25;
            }
        });
        assert_eq!(
            surround,
            vec![
                0.25, 0.25, 0., 0., 0., 0.,
                0.50, 0.50, 0., 0., 0., 0.,
                0.75, 0.75, 0., 0., 0., 0.,
                1.00, 1.00, 0., 0., 0., 0.,
            ]
        );
    }

    #[test]
    #[ignore = "requires local audio hardware. Verifies GameChat monitor stream plays cleanly"]
    fn private_monitor_renders_and_stops_cleanly() -> Result<()> {
        let mut settings = Settings::default();
        let devices = Devices::scan(&WindowsCables)?;
        devices.suggest(&mut settings);
        let (endpoint, _) = Engine::headphone_id(&devices, &settings)?;
        let fault = Fault::default();
        let callbacks = Arc::new(AtomicU32::new(0));
        let seen = callbacks.clone();
        let (stream, rate) = private_output::PrivateStream::start(
            &endpoint,
            move |_rate| {
                move |samples: &mut [f32]| {
                    samples.fill(0.0);
                    seen.fetch_add(1, Relaxed);
                }
            },
            fault.clone(),
        )?;
        assert!(rate >= 8000);
        std::thread::sleep(std::time::Duration::from_millis(160));
        assert!(callbacks.load(Relaxed) > 0, "WASAPI monitor callback did not run");
        assert!(!fault.load(Relaxed), "WASAPI monitor reported a fault");
        drop(stream);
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
            let capture = route.capture.as_ref().unwrap();
            println!("{} -> {}", route.render.name, capture.name);
            let d = device(&capture.id, true)?;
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
