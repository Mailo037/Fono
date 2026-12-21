use anyhow::{Context, Result, ensure};
use std::{f32::consts::TAU, fs::File, io::ErrorKind, path::Path, sync::Arc};
use crate::lang::t;
use symphonia::core::{
    audio::SampleBuffer,
    errors::Error,
    io::{MediaSource, MediaSourceStream},
    probe::Hint,
};

pub const FORMATS: &[&str] = &["wav", "mp3", "ogg", "flac", "m4a", "aac"];

pub struct Clip {
    pub samples: Box<[f32]>,
    pub rate: u32,
}

impl Clip {
    pub fn progress(&self, position: f64) -> f32 {
        (position / self.samples.len().max(1) as f64).clamp(0., 1.) as f32
    }

    pub fn read(&self, pos: f64) -> Option<f32> {
        let i = pos as usize;
        let a = *self.samples.get(i)?;
        let b = self.samples.get(i + 1).copied().unwrap_or(a);
        Some(a + (b - a) * pos.fract() as f32)
    }
}

/// Decoding happens outside the WASAPI threads. Keep both compressed input
/// and decoded sample count bounded, including for files with wrong headers.
pub fn decode(path: &Path) -> Result<Arc<Clip>> {
    ensure!(
        path.is_absolute() && !path.as_os_str().to_string_lossy().starts_with(r"\\"),
        t("Bitte eine lokale Datei wählen.", "Please pick a local file.")
    );
    let file = File::open(path).context(t(
        "Datei nicht gefunden oder nicht lesbar.",
        "File not found or not readable.",
    ))?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= 64 * 1024 * 1024,
        t("Datei größer als 64 MiB oder ungültig.", "File larger than 64 MiB or invalid.")
    );
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    decode_source(Box::new(file), ext)
}

/// Same as `decode`, for a file that is already in memory.
pub fn decode_bytes(data: Vec<u8>, ext: &str) -> Result<Arc<Clip>> {
    ensure!(
        data.len() <= 64 * 1024 * 1024,
        t("Datei größer als 64 MiB oder ungültig.", "File larger than 64 MiB or invalid.")
    );
    decode_source(Box::new(std::io::Cursor::new(data)), ext)
}

fn decode_source(source: Box<dyn MediaSource>, ext: &str) -> Result<Arc<Clip>> {
    let damaged = || t("Clip beschädigt oder nicht unterstützt.", "Clip damaged or not supported.");
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if !ext.is_empty() {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .format(&hint, stream, &Default::default(), &Default::default())
        .context(t("Audioformat nicht erkannt.", "Audio format not recognised."))?
        .format;
    let track = format
        .default_track()
        .context(t("Keine Audiospur gefunden.", "No audio track found."))?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &Default::default())
        .context(t("Codec nicht unterstützt.", "Codec not supported."))?;
    let id = track.id;
    let mut samples = Vec::new();
    let mut rate = 0;
    let (mut good, mut bad) = (0, 0);
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = match decoder.decode(&packet) {
            Ok(audio) => audio,
            // Only this packet is lost. Other players skip it too.
            Err(Error::DecodeError(_)) => {
                bad += 1;
                continue;
            }
            Err(e) => return Err(e).context(damaged()),
        };
        good += 1;
        let spec = *audio.spec();
        let channels = spec.channels.count();
        ensure!(
            (1..=16).contains(&channels)
                && (8000..=192000).contains(&spec.rate)
                && (rate == 0 || rate == spec.rate),
            t("Audioformat nicht unterstützt.", "Audio format not supported.")
        );
        rate = spec.rate;
        ensure!(
            samples.len() + audio.frames() <= (rate as usize * 120).min(6_000_000),
            t("Clip zu lang. Maximal 120 s bei 48 kHz.", "Clip too long. At most 120 s at 48 kHz.")
        );
        let mut buf = SampleBuffer::<f32>::new(audio.frames() as u64, spec);
        buf.copy_interleaved_ref(audio);
        samples.extend(buf.samples().chunks_exact(channels).map(|frame| {
            let value = frame.iter().sum::<f32>() / channels as f32;
            if value.is_finite() {
                value.clamp(-1., 1.)
            } else {
                0.
            }
        }));
    }
    ensure!(bad <= good, damaged());
    ensure!(!samples.is_empty(), t("Clip ist leer.", "Clip is empty."));
    Ok(Arc::new(Clip {
        samples: samples.into_boxed_slice(),
        rate,
    }))
}

// Six short original cues.
pub fn cues() -> Vec<((&'static str, &'static str), Arc<Clip>)> {
    let mut noise = 73u32;
    [
        (("Ping", "Ping"), 0.82),
        (("Doppelklick", "Double click"), 0.46),
        (("Aufwind", "Rise"), 1.24),
        (("Level up", "Level up"), 0.96),
        (("Bassdrop", "Bass drop"), 1.4),
        (("Echo", "Echo"), 1.62),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, length))| {
        let rate = 44100;
        let samples = (0..(rate as f32 * length) as usize)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let tone = |start: f32, hz: f32, decay: f32| {
                    let x = (t - start).max(0.);
                    (TAU * hz * x).sin() * (x * 220.).min(1.) * (-x * decay).exp()
                };
                noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
                let fuzz = (noise as f32 / u32::MAX as f32) * 2. - 1.;
                let v = match index {
                    0 => tone(0., 988., 6.) + 0.3 * tone(0., 1978., 10.),
                    1 => {
                        tone(0., 460., 39.)
                            + tone(0.2, 620., 27.)
                            + fuzz * 0.4 * ((-t * 75.).exp() + (-(t - 0.2).abs() * 90.).exp())
                    }
                    2 => {
                        (TAU * (175. * t + 348. * t * t)).sin()
                            * (t * 3.).min(1.)
                            * (length - t)
                            * 0.7
                    }
                    3 => {
                        tone(0., 523., 13.)
                            + tone(0.12, 659., 13.)
                            + tone(0.24, 784., 13.)
                            + tone(0.36, 1047., 7.)
                    }
                    4 => (TAU * (46. * t + 21. * (1. - (-t * 9.).exp()))).sin() * (-t * 2.7).exp(),
                    _ => (0..5)
                        .map(|k| tone(k as f32 * 0.265, 660., 9.) * 0.72f32.powi(k))
                        .sum(),
                };
                v * 0.42 * ((length - t) * 35.).clamp(0., 1.)
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        (name, Arc::new(Clip { samples, rate }))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skips_a_damaged_spot_in_an_mp3() {
        let data = include_bytes!("../assets/test/tone.mp3");
        let whole = decode_bytes(data.to_vec(), "mp3").unwrap();
        // Scan for damage the decoder reports. Losing it must not lose the clip.
        let mut skipped = 0;
        for start in (data.len() / 3..data.len() / 2).step_by(7) {
            let mut broken = data.to_vec();
            broken[start..start + 60].iter_mut().enumerate()
                .for_each(|(i, b)| *b = (i * 151 + start) as u8);
            let clip = decode_bytes(broken, "mp3").unwrap();
            assert!(clip.samples.len() * 10 > whole.samples.len() * 7);
            skipped += (clip.samples.len() < whole.samples.len()) as u32;
        }
        assert!(skipped > 0);
    }

    #[test]
    fn imports_stereo_wave_as_mono_and_rejects_bad_file() {
        let file = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("test-{}.wav", std::process::id()));
        let mut wav = b"RIFF\x28\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xbb\0\0\0\xee\x02\0\x04\0\x10\0data\x04\0\0\0".to_vec();
        wav.extend([0, 64, 0, 0]);
        std::fs::write(&file, wav).unwrap();
        let clip = decode(&file).unwrap();
        assert_eq!(clip.rate, 48000);
        assert_eq!(&*clip.samples, &[0.25]);
        std::fs::write(&file, b"broken").unwrap();
        assert!(decode(&file).is_err());
        std::fs::remove_file(file).unwrap();
    }
}
