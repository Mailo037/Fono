// Shared by Fono and its audio effect. Only clip samples pass through this
// buffer. The microphone stays in the Windows capture graph.
#![allow(dead_code)]
use std::{
    ffi::c_void,
    fs::OpenOptions,
    io,
    mem::size_of,
    os::windows::io::AsRawHandle,
    ptr::NonNull,
    sync::atomic::{
        AtomicU32,
        Ordering::{Acquire, Relaxed, Release},
    },
};

pub const PATH: &str = r"C:\ProgramData\FonoAudio\clips-v1.dat";
const SAMPLES: usize = 16384;
pub const SIZE: usize = size_of::<Page>();
/// Written by the effect on every acknowledgement. Version 2 adds voice
/// effects, version 3 raises the microphone gain limit, version 4 adds pitch
/// and echo effects, version 5 adds tone, distortion, radio and metal.
pub const EFFECT_VERSION: u32 = 5;
/// Highest microphone gain in percent. The effect's limiter catches peaks.
pub const MAX_GAIN: u32 = 500;
#[repr(C, align(64))]
pub struct Page {
    pub slot: AtomicU32,
    pub generation: AtomicU32,
    pub rate: AtomicU32,
    pub gain: AtomicU32,
    pub cursor: AtomicU32,
    pub tick: AtomicU32,
    pub ack: AtomicU32,
    pub ack_tick: AtomicU32,
    samples: [AtomicU32; SAMPLES],
    // These fields use the former tail padding. The page size is unchanged.
    pub voice: [AtomicU32; 4],
    pub version: AtomicU32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileMappingW(
        file: *mut c_void,
        attr: *const c_void,
        protection: u32,
        hi: u32,
        lo: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(map: *mut c_void, access: u32, hi: u32, lo: u32, n: usize) -> *mut c_void;
    fn UnmapViewOfFile(base: *const c_void) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetTickCount64() -> u64;
}
pub fn now() -> u32 {
    unsafe { GetTickCount64() as u32 }
}

pub struct Mapping(NonNull<Page>);
// Fixed-size, page-aligned mapping. All shared fields are lock-free atomics,
// no pointers, lengths or machine code are exchanged between processes.
unsafe impl Send for Mapping {}
unsafe impl Sync for Mapping {}
impl Mapping {
    pub fn open(path: &str) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        if file.metadata()?.len() != SIZE as u64 {
            return Err(io::Error::other("Falsche Puffergröße"));
        }
        unsafe {
            let handle = CreateFileMappingW(
                file.as_raw_handle(),
                std::ptr::null(),
                4,
                0,
                0,
                std::ptr::null(),
            );
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let raw = MapViewOfFile(handle, 6, 0, 0, SIZE);
            let err = io::Error::last_os_error();
            CloseHandle(handle);
            Ok(Self(NonNull::new(raw.cast::<Page>()).ok_or(err)?))
        }
    }
    pub fn page(&self) -> &Page {
        unsafe { self.0.as_ref() }
    }
}
impl Drop for Mapping {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.0.as_ptr().cast());
        }
    }
}

pub fn slot(id: &str) -> Option<u32> {
    let guid = id.strip_prefix("wasapi:{0.0.1.00000000}.{")?;
    if guid.len() != 37 || !guid.ends_with('}') {
        return None;
    }
    Some(u32::from_str_radix(guid.get(0..5)?, 16).ok()? + 1)
}

pub struct Writer {
    pub map: std::sync::Arc<Mapping>,
    position: u32,
    generation: u32,
}

impl Writer {
    pub fn new(map: std::sync::Arc<Mapping>, slot: u32, rate: u32, gain: u32) -> Self {
        let p = map.page();
        p.slot.store(0, Release);
        p.version.store(0, Relaxed);
        let generation = p.generation.fetch_add(1, Relaxed).wrapping_add(1).max(1);
        p.generation.store(generation, Relaxed);
        p.rate.store(rate, Relaxed);
        p.gain.store(gain.min(MAX_GAIN), Relaxed);
        p.cursor.store(0, Relaxed);
        p.ack.store(0, Relaxed);
        p.tick.store(now(), Relaxed);
        p.slot.store(slot, Release);
        Self {
            map,
            position: 0,
            generation,
        }
    }
    pub fn add(&mut self, clip: f32) {
        self.map.page().samples[self.position as usize % SAMPLES].store(clip.to_bits(), Relaxed);
        self.position = self.position.wrapping_add(1);
    }
    pub fn publish(&self, gain: u32, voice: [u32; 4]) {
        let page = self.map.page();
        // Keep older installed DLLs (< v4) from reading pitch/echo upper bytes
        // as maxed-out denoise/gate/compress levels before the user updates.
        let ver = page.version.load(Relaxed);
        let voice = if ver != 0 && ver < 4 {
            [voice[0] & 0x0f, voice[1] & 0xff, voice[2] & 0xff, voice[3] & 0xff]
        } else {
            voice
        };
        for (field, value) in page.voice.iter().zip(voice) {
            field.store(value, Relaxed);
        }
        page.gain.store(gain.min(MAX_GAIN), Relaxed);
        page.cursor.store(self.position, Release);
        page.tick.store(now(), Release);
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        let p = self.map.page();
        if p.generation.load(Acquire) == self.generation {
            p.slot.store(0, Release);
            for sample in &p.samples {
                sample.store(0, Relaxed);
            }
        }
    }
}
impl Page {
    pub fn voice(&self) -> [u32; 4] {
        std::array::from_fn(|i| self.voice[i].load(Relaxed))
    }
    pub fn connected(&self) -> bool {
        self.slot.load(Acquire) != 0
            && self.ack.load(Acquire) == self.generation.load(Acquire)
            && now().wrapping_sub(self.ack_tick.load(Acquire)) < 1200
    }
}

#[derive(Default)]
pub struct Reader {
    position: u32,
    phase: f64,
    step: f64,
    end: u32,
    generation: u32,
    primed: bool,
    pub gain: f32,
}
impl Reader {
    pub fn begin(&mut self, p: &Page, slot: u32, rate: f64, frames: usize) -> bool {
        if slot == 0
            || p.slot.load(Acquire) != slot
            || now().wrapping_sub(p.tick.load(Acquire)) > 500
        {
            self.primed = false;
            return false;
        }
        let generation = p.generation.load(Acquire);
        if self.generation != generation {
            self.generation = generation;
            self.primed = false;
        }
        let input = p.rate.load(Relaxed);
        if !(8000..=192000).contains(&input) || !(8000.0..=192000.0).contains(&rate) {
            return false;
        }
        self.gain = p.gain.load(Relaxed).min(MAX_GAIN) as f32 * 0.01;
        self.end = p.cursor.load(Acquire);
        self.step = input as f64 / rate;
        // The clip producer runs on the same endpoint's capture clock but
        // callbacks can be coalesced by Windows. Leave two 10 ms periods
        // in reserve for clips only. Never delay the actual microphone.
        let need =
            ((frames as f64 * self.step).ceil() as u32 + input / 50).min((SAMPLES / 2) as u32);
        if !self.primed || self.end.wrapping_sub(self.position) > need + input / 25 {
            self.position = self.end.saturating_sub(need);
            self.phase = 0.;
            self.primed = self.end >= need;
        }
        p.ack_tick.store(now(), Relaxed);
        p.version.store(EFFECT_VERSION, Relaxed);
        p.ack.store(generation, Release);
        true
    }
    pub fn next(&mut self, p: &Page) -> f32 {
        if !self.primed {
            return 0.;
        }
        let available = self.end.wrapping_sub(self.position);
        if !(2..=SAMPLES as u32).contains(&available) {
            self.primed = false;
            return 0.;
        }
        let i = self.position as usize;
        let read = |k: usize| f32::from_bits(p.samples[k % SAMPLES].load(Relaxed));
        let a = read(i);
        let sample = a + (read(i + 1) - a) * self.phase as f32;
        self.phase += self.step;
        let stride = self.phase as u32;
        self.position = self.position.wrapping_add(stride);
        self.phase -= stride as f64;
        if sample.is_finite() {
            sample.clamp(-1., 1.)
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_jitter_slot_switch_and_stale_writer() {
        assert_eq!(SIZE, 65600);
        let path =
            std::env::temp_dir().join(format!("fono-direct-test-{}.dat", std::process::id()));
        std::fs::File::create_new(&path)
            .unwrap()
            .set_len(SIZE as u64)
            .unwrap();
        let map = std::sync::Arc::new(Mapping::open(path.to_str().unwrap()).unwrap());
        let p = map.page();
        let mut writer = Writer::new(map.clone(), 1, 48000, 100);
        let mut reader = Reader::default();
        for i in 0..250 {
            let samples = match i % 10 {
                5 => 0,
                6 => 960,
                _ => 480,
            };
            for _ in 0..samples {
                writer.add(0.125);
            }
            writer.publish(100, [5, 1, 2, 3]);
            assert!(reader.begin(p, 1, 48000., 480));
            assert_eq!(p.voice(), [5, 1, 2, 3]);
            assert_eq!(p.version.load(Relaxed), EFFECT_VERSION);
            for _ in 0..480 {
                assert_eq!(reader.next(p), if i < 2 { 0. } else { 0.125 });
            }
        }
        assert!(p.connected());
        // Version 4 knows pitch and echo and skips the rest by itself.
        for (version, words) in [(3, [15, 0x44, 0x44, 0x44]), (4, [0xffff, 0x11223344, 0x11223344, 0x11223344])] {
            p.version.store(version, Relaxed);
            writer.publish(100, [0xffff, 0x11223344, 0x11223344, 0x11223344]);
            assert_eq!(p.voice(), words);
        }
        p.tick.store(now().wrapping_sub(501), Release);
        assert!(!reader.begin(p, 1, 48000., 480));
        drop(writer);
        assert!(!p.connected());
        assert!(p.samples.iter().all(|v| v.load(Relaxed) == 0));
        let next = Writer::new(map.clone(), 2, 44100, 0);
        assert!(!reader.begin(p, 1, 48000., 480));
        assert!(!p.connected());
        assert!(reader.begin(p, 2, 48000., 480));
        assert_eq!(reader.gain, 0.);
        next.publish(900, [0; 4]);
        assert!(reader.begin(p, 2, 48000., 480));
        assert_eq!(reader.gain, 5.);
        drop(next);
        drop(map);
        std::fs::remove_file(path).unwrap();
    }
}
