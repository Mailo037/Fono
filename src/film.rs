//! Short silent clips that show a setup step. They are part of the program, so
//! they also play offline. Only one picture is in memory at a time. Each clip exists
//! in German and English, because Windows and Equalizer APO show their own texts in it.
use image_webp::WebPDecoder;
use std::io::Cursor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Film {
    /// Install Equalizer APO.
    Apo,
    /// Set up the microphone in Fono and the Device Selector.
    Mic,
    /// Start the mix on the desk.
    Mix,
}

impl Film {
    #[cfg(test)]
    const ALL: [Self; 3] = [Self::Apo, Self::Mic, Self::Mix];

    fn data(self, english: bool) -> &'static [u8] {
        match (self, english) {
            (Self::Apo, false) => include_bytes!("../assets/steps/apo-de.webp"),
            (Self::Apo, true) => include_bytes!("../assets/steps/apo-en.webp"),
            (Self::Mic, false) => include_bytes!("../assets/steps/mic-de.webp"),
            (Self::Mic, true) => include_bytes!("../assets/steps/mic-en.webp"),
            (Self::Mix, false) => include_bytes!("../assets/steps/mix-de.webp"),
            (Self::Mix, true) => include_bytes!("../assets/steps/mix-en.webp"),
        }
    }

    pub fn open(self, english: bool) -> Option<Reel> {
        let decoder = WebPDecoder::new(Cursor::new(self.data(english))).ok()?;
        decoder.is_animated().then_some(Reel { decoder })
    }
}

pub struct Reel {
    decoder: WebPDecoder<Cursor<&'static [u8]>>,
}

impl Reel {
    /// Width divided by height.
    pub fn shape(&self) -> f32 {
        let (width, height) = self.decoder.dimensions();
        width as f32 / height as f32
    }

    /// The next picture in BGRA and how long it stays. After the last one it starts again.
    pub fn next(&mut self) -> Option<(image::RgbaImage, u64)> {
        let mut data = vec![0; self.decoder.output_buffer_size()?];
        let stay = match self.decoder.read_frame(&mut data) {
            Err(image_webp::DecodingError::NoMoreFrames) => {
                self.decoder.reset_animation();
                self.decoder.read_frame(&mut data).ok()?
            }
            result => result.ok()?,
        };
        let step = if self.decoder.has_alpha() { 4 } else { 3 };
        let pixels = data.chunks_exact(step).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let (width, height) = self.decoder.dimensions();
        // A broken duration must not keep the processor busy.
        Some((image::RgbaImage::from_raw(width, height, pixels)?, u64::from(stay).max(20)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_film_plays_and_starts_again() {
        for (film, english) in Film::ALL.into_iter().flat_map(|film| [(film, false), (film, true)]) {
            let mut reel = film.open(english).unwrap();
            assert!(reel.shape() > 1. && reel.shape() < 2.5, "{film:?}");
            let count = reel.decoder.num_frames();
            let (first, _) = reel.next().unwrap();
            for _ in 1..count {
                reel.next().unwrap();
            }
            assert!(reel.next().unwrap().0 == first, "{film:?}");
        }
    }
}
