// Opens one microphone in three Windows processing modes at once and prints
// only the loudness per 200 ms. No audio is stored. Fono must be live.
use std::{thread::sleep, time::{Duration, Instant}};
use windows::{
    Win32::{Media::Audio::*, System::Com::*},
    core::*,
};

fn open(device: &IMMDevice, category: AUDIO_STREAM_CATEGORY, raw: bool) -> Result<(IAudioClient2, IAudioCaptureClient, usize)> {
    unsafe {
        let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
        let props = AudioClientProperties {
            cbSize: size_of::<AudioClientProperties>() as u32,
            bIsOffload: false.into(),
            eCategory: category,
            Options: if raw { AUDCLNT_STREAMOPTIONS_RAW } else { AUDCLNT_STREAMOPTIONS_NONE },
        };
        client.SetClientProperties(&props)?;
        let format = client.GetMixFormat()?;
        let bits = (*format).wBitsPerSample;
        assert_eq!(bits, 32);
        let channels = (*format).nChannels as usize;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, format, None)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        Ok((client, capture, channels))
    }
}

fn main() -> Result<()> {
    let id = std::env::args().nth(1).expect("Geräte-ID");
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let device = e.GetDevice(PCWSTR(wide.as_ptr()))?;
        let modes = [
            ("Standard", AudioCategory_Other, false),
            ("Kommunikation", AudioCategory_Communications, false),
            ("Roh", AudioCategory_Other, true),
        ];
        let mut streams = Vec::new();
        for (name, cat, raw) in modes {
            match open(&device, cat, raw) {
                Ok(s) => streams.push((name, s, 0f64, 0usize)),
                Err(err) => println!("{name}: nicht offen ({err})"),
            }
        }
        let start = Instant::now();
        let mut window = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            for (_, (_, capture, channels), sum, count) in &mut streams {
                while capture.GetNextPacketSize()? > 0 {
                    let mut data = std::ptr::null_mut();
                    let (mut frames, mut flags) = (0u32, 0u32);
                    capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let samples = std::slice::from_raw_parts(data as *const f32, frames as usize * *channels);
                    for frame in samples.chunks_exact(*channels) {
                        let v = frame[0] as f64;
                        *sum += v * v;
                        *count += 1;
                    }
                    capture.ReleaseBuffer(frames)?;
                }
            }
            if window.elapsed() >= Duration::from_millis(200) {
                window = Instant::now();
                let line: Vec<String> = streams.iter_mut().map(|(name, _, sum, count)| {
                    let db = 10. * ((*sum / (*count).max(1) as f64) + 1e-12).log10();
                    (*sum, *count) = (0., 0);
                    format!("{name} {db:6.1} dB")
                }).collect();
                println!("{}", line.join(" | "));
            }
            sleep(Duration::from_millis(5));
        }
    }
    Ok(())
}
