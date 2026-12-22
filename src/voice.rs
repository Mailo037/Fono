// Voice effects shared by Fono and its microphone effect. Nothing in
// process() allocates. The denoiser state is created once in Chain::new().
#![allow(dead_code)]
use nnnoiseless::DenoiseState;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

pub const FRAME: usize = DenoiseState::FRAME_SIZE;
/// Lowest gate threshold in dB. The stored gate value is added to this.
pub const GATE_FLOOR: i32 = -80;
pub const GATE_RANGE: u32 = 60;
pub const PITCH_MIN: i32 = -12;
pub const PITCH_MAX: i32 = 12;
/// Bass, mid and treble in dB, down and up.
pub const TONE_RANGE: i32 = 12;

const PITCH_BUF: usize = 8192;
const PITCH_MASK: usize = PITCH_BUF - 1;
const PITCH_MIN_DELAY: f32 = 4.0;
const ECHO_BUF: usize = 65536;
const ECHO_MASK: usize = ECHO_BUF - 1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Params {
    /// Noise suppression strength 0..=100.
    pub denoise: Option<u32>,
    /// Gate threshold 0..=60, meaning -80..=-20 dB.
    pub gate: Option<u32>,
    pub highpass: bool,
    /// Compressor strength 0..=100.
    pub compress: Option<u32>,
    /// Pitch shift in semitones. Zero means bypass.
    pub pitch: i32,
    /// Echo/reverb amount 0..=100.
    pub echo: Option<u32>,
    /// Echo duration 0..=100, mapped to a short-to-long delay.
    pub echo_duration: Option<u32>,
    /// Tone controls in dB. Zero leaves the band alone.
    pub bass: i32,
    pub mid: i32,
    pub treble: i32,
    /// Overdrive 0..=100.
    pub distortion: Option<u32>,
    /// Narrow, driven sound of a two-way radio 0..=100.
    pub radio: Option<u32>,
    /// Ring modulation 0..=100.
    pub metal: Option<u32>,
}

impl Params {
    pub fn pack(self) -> [u32; 4] {
        let flags = self.denoise.is_some() as u32
            | (self.gate.is_some() as u32) << 1
            | (self.highpass as u32) << 2
            | (self.compress.is_some() as u32) << 3
            | ((self.pitch != 0) as u32) << 4
            | (self.echo.is_some() as u32) << 5
            | (self.echo_duration.is_some() as u32) << 6
            | (self.distortion.is_some() as u32) << 7
            | (self.radio.is_some() as u32) << 8
            | (self.metal.is_some() as u32) << 9
            | (self.tone() as u32) << 10;
        let db = |value: i32| (value.clamp(-TONE_RANGE, TONE_RANGE) + 128) as u32;
        let pitch = self.pitch.clamp(PITCH_MIN, PITCH_MAX);
        [
            flags,
            // Effects before version 5 never look at the upper halves.
            self.denoise.unwrap_or(0)
                | self.echo_duration.unwrap_or(50) << 8
                | self.distortion.unwrap_or(0) << 16
                | self.radio.unwrap_or(0) << 24,
            self.gate.unwrap_or(0)
                | self.echo.unwrap_or(0) << 8
                | self.metal.unwrap_or(0) << 16
                | db(self.bass) << 24,
            self.compress.unwrap_or(0)
                | ((pitch + 128) as u32) << 8
                | db(self.mid) << 16
                | db(self.treble) << 24,
        ]
    }
    pub fn unpack(w: [u32; 4]) -> Self {
        let on = |bit: u32, value: u32, max: u32| (w[0] & bit != 0).then_some(value.min(max));
        let db = |value: u32| if w[0] & 1024 != 0 {
            ((value & 0xff) as i32 - 128).clamp(-TONE_RANGE, TONE_RANGE)
        } else { 0 };
        Self {
            denoise: on(1, w[1] & 0xff, 100),
            gate: on(2, w[2] & 0xff, GATE_RANGE),
            highpass: w[0] & 4 != 0,
            compress: on(8, w[3] & 0xff, 100),
            pitch: if w[0] & 16 != 0 {
                (((w[3] >> 8) & 0xff) as i32 - 128).clamp(PITCH_MIN, PITCH_MAX)
            } else { 0 },
            echo: on(32, (w[2] >> 8) & 0xff, 100),
            echo_duration: on(64, (w[1] >> 8) & 0xff, 100),
            bass: db(w[2] >> 24),
            mid: db(w[3] >> 16),
            treble: db(w[3] >> 24),
            distortion: on(128, (w[1] >> 16) & 0xff, 100),
            radio: on(256, w[1] >> 24, 100),
            metal: on(512, (w[2] >> 16) & 0xff, 100),
        }
    }
    pub fn active(&self) -> bool {
        self.denoise.is_some() || self.gate.is_some() || self.highpass || self.compress.is_some() || self.pitch != 0 || self.echo.is_some()
            || self.tone() || self.distortion.is_some() || self.radio.is_some() || self.metal.is_some()
    }
    fn tone(&self) -> bool {
        self.bass != 0 || self.mid != 0 || self.treble != 0
    }
}

pub fn gate_db(level: u32) -> i32 {
    GATE_FLOOR + level.min(GATE_RANGE) as i32
}

#[derive(Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// Butterworth high-pass, RBJ cookbook.
    fn highpass(rate: f32, freq: f32) -> Self {
        let (s, c) = (TAU * freq / rate).sin_cos();
        let alpha = s * FRAC_1_SQRT_2;
        let a0 = 1. + alpha;
        Self {
            b0: (1. + c) / 2. / a0,
            b1: -(1. + c) / a0,
            b2: (1. + c) / 2. / a0,
            a1: -2. * c / a0,
            a2: (1. - alpha) / a0,
            z1: 0.,
            z2: 0.,
        }
    }
    /// Butterworth low-pass, RBJ cookbook.
    fn lowpass(rate: f32, freq: f32) -> Self {
        let (s, c) = (TAU * freq.min(rate * 0.45) / rate).sin_cos();
        let alpha = s * FRAC_1_SQRT_2;
        Self::normalized([(1. - c) / 2., 1. - c, (1. - c) / 2.], [1. + alpha, -2. * c, 1. - alpha])
    }
    /// Bell around one frequency, about two octaves wide.
    fn bell(rate: f32, freq: f32, db: f32) -> Self {
        let a = 10f32.powf(db / 40.);
        let (s, c) = (TAU * freq / rate).sin_cos();
        let alpha = s * FRAC_1_SQRT_2;
        Self::normalized([1. + alpha * a, -2. * c, 1. - alpha * a], [1. + alpha / a, -2. * c, 1. - alpha / a])
    }
    /// Everything below (`side` = 1) or above (`side` = -1) one frequency.
    fn shelf(rate: f32, freq: f32, db: f32, side: f32) -> Self {
        let a = 10f32.powf(db / 40.);
        let (s, c) = (TAU * freq.min(rate * 0.45) / rate).sin_cos();
        let c = c * side;
        let slope = 2. * a.sqrt() * s * FRAC_1_SQRT_2;
        let (up, down) = (a + 1., a - 1.);
        Self::normalized(
            [a * (up - down * c + slope), side * 2. * a * (down - up * c), a * (up - down * c - slope)],
            [up + down * c + slope, side * -2. * (down + up * c), up + down * c - slope],
        )
    }
    fn normalized(b: [f32; 3], a: [f32; 3]) -> Self {
        Self { b0: b[0] / a[0], b1: b[1] / a[0], b2: b[2] / a[0], a1: a[1] / a[0], a2: a[2] / a[0], z1: 0., z2: 0. }
    }
    /// New coefficients for running audio. The history stays, so nothing clicks.
    fn retune(&mut self, next: Self) {
        *self = Self { z1: self.z1, z2: self.z2, ..next };
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

fn smoothing(rate: f32, seconds: f32) -> f32 {
    1. - (-1. / (seconds * rate)).exp()
}

#[inline]
fn read_hermite(buf: &[f32], pos: f32) -> f32 {
    let mask = buf.len() - 1;
    let i = pos.floor() as isize;
    let t = pos - i as f32;
    let y0 = buf[(i - 1) as usize & mask];
    let y1 = buf[i as usize & mask];
    let y2 = buf[(i + 1) as usize & mask];
    let y3 = buf[(i + 2) as usize & mask];
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

pub struct Chain {
    params: Params,
    rate: f32,
    usable: bool,
    highpass: Biquad,
    denoise: Box<DenoiseState<'static>>,
    input: [f32; FRAME],
    // RNNoise returns the frame before the one it was given. Keep the
    // matching dry frame for a partial mix without comb filtering.
    previous: [f32; FRAME],
    dry: [f32; FRAME],
    output: [f32; FRAME],
    scratch: [f32; FRAME],
    position: usize,
    gate_env: f32,
    gate_gain: f32,
    gate_hold: u32,
    comp_power: f32,
    comp_db: f32,
    env_decay: f32,
    gate_open: f32,
    gate_close: f32,
    hold: u32,
    rms: f32,
    attack: f32,
    release: f32,
    pitch_buffer: Box<[f32]>,
    pitch_write: usize,
    pitch_phase: f32,
    pitch_base: [f32; 2],
    echo_buffer: Box<[f32]>,
    echo_index: usize,
    echo_delay: f32,
    tone: [Biquad; 3],
    radio: [Biquad; 4],
    metal_phase: f32,
}

impl Chain {
    pub fn new(rate: u32) -> Self {
        let mut chain = Self {
            params: Params::default(),
            rate: 48000.,
            usable: true,
            highpass: Biquad::default(),
            denoise: DenoiseState::new(),
            input: [0.; FRAME],
            previous: [0.; FRAME],
            dry: [0.; FRAME],
            output: [0.; FRAME],
            scratch: [0.; FRAME],
            position: 0,
            gate_env: 0.,
            gate_gain: 1.,
            gate_hold: 0,
            comp_power: 0.,
            comp_db: 0.,
            env_decay: 0.,
            gate_open: 0.,
            gate_close: 0.,
            hold: 0,
            rms: 0.,
            attack: 0.,
            release: 0.,
            pitch_buffer: vec![0.; PITCH_BUF].into_boxed_slice(),
            pitch_write: 0,
            pitch_phase: 0.,
            pitch_base: [PITCH_MIN_DELAY; 2],
            echo_buffer: vec![0.; ECHO_BUF].into_boxed_slice(),
            echo_index: 0,
            echo_delay: 0.,
            tone: Default::default(),
            radio: Default::default(),
            metal_phase: 0.,
        };
        chain.set_rate(rate as f32);
        chain
    }

    pub fn set_rate(&mut self, rate: f32) {
        if !(8000.0..=384000.0).contains(&rate) || rate == self.rate && self.hold != 0 {
            return;
        }
        self.rate = rate;
        // RNNoise is trained on 48 kHz. 44.1 kHz stays close enough.
        self.usable = (44100.0..=48000.0).contains(&rate);
        self.highpass = Biquad::highpass(rate, 90.);
        self.env_decay = (-1. / (0.04 * rate)).exp();
        self.gate_open = smoothing(rate, 0.002);
        self.gate_close = smoothing(rate, 0.1);
        self.hold = (0.25 * rate) as u32;
        self.rms = smoothing(rate, 0.015);
        self.attack = smoothing(rate, 0.004);
        self.release = smoothing(rate, 0.25);
        self.tune_tone(self.params);
        self.tune_radio(self.params.radio.unwrap_or(0));
    }

    fn tune_tone(&mut self, p: Params) {
        self.tone[0].retune(Biquad::shelf(self.rate, 220., p.bass as f32, 1.));
        self.tone[1].retune(Biquad::bell(self.rate, 1100., p.mid as f32));
        self.tone[2].retune(Biquad::shelf(self.rate, 3800., p.treble as f32, -1.));
    }

    /// More radio means a narrower band, from almost open to a walkie-talkie.
    fn tune_radio(&mut self, amount: u32) {
        let a = amount as f32 * 0.01;
        let (low, high) = (80. * 7f32.powf(a), 12000. * 0.2f32.powf(a));
        for (i, band) in self.radio.iter_mut().enumerate() {
            band.retune(if i < 2 { Biquad::highpass(self.rate, low) } else { Biquad::lowpass(self.rate, high) });
        }
    }

    pub fn params(&self) -> Params {
        self.params
    }

    pub fn set(&mut self, params: Params) {
        if params.denoise.is_some() && self.params.denoise.is_none() {
            self.position = 0;
            self.input = [0.; FRAME];
            self.previous = [0.; FRAME];
            self.dry = [0.; FRAME];
            self.output = [0.; FRAME];
        }
        if params.gate.is_some() && self.params.gate.is_none() {
            self.gate_gain = 1.;
            self.gate_hold = self.hold;
        }
        if params.compress.is_some() && self.params.compress.is_none() {
            self.comp_db = 0.;
        }
        if params.pitch != 0 && self.params.pitch == 0 {
            self.pitch_buffer.fill(0.);
            self.pitch_write = 0;
            self.pitch_phase = 0.;
            self.pitch_base = [PITCH_MIN_DELAY; 2];
        }
        if params.echo.is_none() && self.params.echo.is_some() {
            self.echo_buffer.fill(0.);
            self.echo_index = 0;
            self.echo_delay = 0.;
        }
        if params.highpass && !self.params.highpass {
            self.highpass.z1 = 0.;
            self.highpass.z2 = 0.;
        }
        // Runs once per audio block, so only a change may cost anything.
        if (params.bass, params.mid, params.treble) != (self.params.bass, self.params.mid, self.params.treble) {
            if !self.params.tone() {
                self.tone = Default::default();
            }
            self.tune_tone(params);
        }
        if params.radio != self.params.radio && let Some(amount) = params.radio {
            if self.params.radio.is_none() {
                self.radio = Default::default();
            }
            self.tune_radio(amount);
        }
        self.params = params;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let p = self.params;
        if !p.active() {
            return x;
        }
        let mut v = if x.is_finite() { x } else { 0. };
        if p.highpass {
            v = self.highpass.run(v);
        }
        if let Some(amount) = p.denoise.filter(|_| self.usable) {
            self.input[self.position] = v;
            let wet = amount as f32 * 0.01;
            v = self.output[self.position] * wet + self.dry[self.position] * (1. - wet);
            self.position += 1;
            if self.position == FRAME {
                self.position = 0;
                self.dry = self.previous;
                self.previous = self.input;
                for (s, x) in self.scratch.iter_mut().zip(&self.input) {
                    *s = (x * 32768.).clamp(-32768., 32767.);
                }
                self.denoise.process_frame(&mut self.output, &self.scratch);
                for o in &mut self.output {
                    *o = if o.is_finite() { *o / 32768. } else { 0. };
                }
            }
        }
        if let Some(level) = p.gate {
            let threshold = 10f32.powf(gate_db(level) as f32 / 20.);
            self.gate_env = v.abs().max(self.gate_env * self.env_decay);
            if self.gate_env > threshold {
                self.gate_hold = self.hold;
            } else {
                self.gate_hold = self.gate_hold.saturating_sub(1);
            }
            let (target, speed) = if self.gate_hold > 0 {
                (1., self.gate_open)
            } else {
                (0., self.gate_close)
            };
            self.gate_gain += (target - self.gate_gain) * speed;
            v *= self.gate_gain;
        }
        if let Some(amount) = p.compress {
            let a = amount as f32 * 0.01;
            self.comp_power += (v * v - self.comp_power) * self.rms;
            let level = 10. * (self.comp_power + 1e-12).log10();
            let threshold = -14. - 16. * a;
            let slope = 1. - 1. / (1.5 + 4.5 * a);
            // Lift quiet speech, but never pump up silence or room noise.
            let target = if level < -55. {
                0.
            } else {
                -threshold * slope * 0.45 - (level - threshold).max(0.) * slope
            };
            let speed = if target < self.comp_db {
                self.attack
            } else {
                self.release
            };
            self.comp_db += (target - self.comp_db) * speed;
            v *= 10f32.powf(self.comp_db / 20.);
        }
        if p.pitch != 0 {
            // Dual-tap Hann-windowed delay-line pitch shifter with phase-aligned
            // grain wraps so read heads never overtake the write pointer or click.
            let window = (0.040 * self.rate).clamp(256.0, 3072.0);
            let ratio = 2f32.powf(p.pitch as f32 / 12.);
            let delta = (1.0 - ratio) / window;
            let write = self.pitch_write;
            self.pitch_buffer[write] = v;

            let prev_a = self.pitch_phase;
            let prev_b = (prev_a + 0.5).rem_euclid(1.0);
            let next_a_raw = prev_a + delta;
            let next_a = next_a_raw.rem_euclid(1.0);
            let next_b_raw = prev_b + delta;
            let next_b = next_b_raw.rem_euclid(1.0);

            if next_a_raw < 0.0 || next_a_raw >= 1.0 {
                let ref_delay = self.pitch_base[1] + next_b * window;
                self.pitch_base[0] = self.align_pitch_base(ref_delay, next_a * window);
            }
            if next_b_raw < 0.0 || next_b_raw >= 1.0 {
                let ref_delay = self.pitch_base[0] + next_a * window;
                self.pitch_base[1] = self.align_pitch_base(ref_delay, next_b * window);
            }
            self.pitch_phase = next_a;

            let delay_a = self.pitch_base[0] + next_a * window;
            let delay_b = self.pitch_base[1] + next_b * window;
            let w_a = 0.5 - 0.5 * (TAU * next_a).cos();
            let w_b = 1.0 - w_a;
            let s_a = read_hermite(&self.pitch_buffer, write as f32 - delay_a);
            let s_b = read_hermite(&self.pitch_buffer, write as f32 - delay_b);
            v = s_a * w_a + s_b * w_b;
            self.pitch_write = (write + 1) & PITCH_MASK;
        }
        if let Some(amount) = p.metal {
            let wet = amount as f32 * 0.01;
            self.metal_phase = (self.metal_phase + 70. / self.rate).fract();
            v *= 1. - wet + 1.4 * wet * (TAU * self.metal_phase).sin();
        }
        if let Some(amount) = p.distortion {
            let a = amount as f32 * 0.01;
            let drive = 1. + 24. * a * a;
            // Speech at a normal level comes out about as loud as it went in.
            let level = 0.35 / (0.35 * drive).tanh();
            let wet = (a * 4.).min(1.);
            v = v * (1. - wet) + (v * drive).tanh() * level * wet;
        }
        if let Some(amount) = p.radio {
            let a = amount as f32 * 0.01;
            for band in &mut self.radio {
                v = band.run(v);
            }
            let drive = 1. + 3. * a;
            v = v * (1. - a) + (v * drive).tanh() * 0.7 * a;
        }
        if p.tone() {
            for band in &mut self.tone {
                v = band.run(v);
            }
        }
        if let Some(amount) = p.echo {
            let duration = p.echo_duration.unwrap_or(50) as f32 * 0.01;
            let target_delay = ((0.08 + duration * 0.72) * self.rate)
                .clamp(1.0, (ECHO_BUF - 2) as f32);
            if self.echo_delay <= 0. {
                self.echo_delay = target_delay;
            } else {
                self.echo_delay += (target_delay - self.echo_delay) * 0.002;
            }
            let pos = self.echo_index as f32 - self.echo_delay;
            let i = pos.floor() as isize;
            let frac = pos - i as f32;
            let a = self.echo_buffer[i as usize & ECHO_MASK];
            let b = self.echo_buffer[(i + 1) as usize & ECHO_MASK];
            let delayed = a + (b - a) * frac;
            let level = amount as f32 * 0.01;
            self.echo_buffer[self.echo_index] = v + delayed * (0.28 * level);
            v += delayed * (0.55 * level);
            self.echo_index = (self.echo_index + 1) & ECHO_MASK;
        }
        v
    }

    fn align_pitch_base(&self, ref_delay: f32, target_offset: f32) -> f32 {
        let max_lag = ((0.012 * self.rate) as isize).clamp(32, 1024);
        let ref_start = self.pitch_write as isize - ref_delay.round() as isize;
        let cand_start = self.pitch_write as isize - (PITCH_MIN_DELAY + target_offset).round() as isize;
        let mut best_lag = 0isize;
        let mut best_score = f32::NEG_INFINITY;
        let mut lag = 0isize;
        while lag <= max_lag {
            let mut dot = 0.0f32;
            let mut energy = 1e-12f32;
            let mut k = 0isize;
            while k < 64 {
                let a = self.pitch_buffer[(ref_start - k) as usize & PITCH_MASK];
                let b = self.pitch_buffer[(cand_start - lag - k) as usize & PITCH_MASK];
                dot += a * b;
                energy += b * b;
                k += 2;
            }
            let score = dot / energy.sqrt();
            if score > best_score {
                best_score = score;
                best_lag = lag;
            }
            lag += 4;
        }
        PITCH_MIN_DELAY + best_lag as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_roundtrip_and_bypass() {
        let p = Params {
            denoise: Some(70),
            gate: Some(25),
            highpass: true,
            compress: None,
            pitch: 0,
            ..Default::default()
        };
        assert_eq!(Params::unpack(p.pack()), p);
        assert_eq!(Params::unpack([0; 4]), Params::default());
        assert_eq!(Params::unpack([15, 999, 999, 999]).gate, Some(GATE_RANGE));
        let pitched = Params { pitch: -7, ..Default::default() };
        assert_eq!(Params::unpack(pitched.pack()), pitched);
        let echoed = Params { gate: Some(12), echo: Some(80), compress: Some(35), ..Default::default() };
        assert_eq!(Params::unpack(echoed.pack()), echoed);
        let full = Params {
            denoise: Some(100), gate: Some(60), highpass: true, compress: Some(100), pitch: 12,
            echo: Some(100), echo_duration: Some(100), bass: -12, mid: 5, treble: 12,
            distortion: Some(100), radio: Some(99), metal: Some(1),
        };
        assert_eq!(Params::unpack(full.pack()), full);
        // What an effect of version 4 reads from the same words.
        let w = full.pack();
        assert_eq!([w[1] & 0xff, w[1] >> 8 & 0xff, w[2] & 0xff, w[2] >> 8 & 0xff, w[3] & 0xff, w[3] >> 8 & 0xff],
            [100, 100, 60, 100, 100, 140]);
        let mut c = Chain::new(48000);
        for x in [0.5, -0.25, 0.125] {
            assert_eq!(c.process(x), x);
        }
    }

    #[test]
    fn gate_closes_on_quiet_noise_and_opens_on_voice() {
        let mut c = Chain::new(48000);
        c.set(Params {
            gate: Some(30), // -50 dB
            ..Default::default()
        });
        let mut last = 0.;
        for i in 0..48000 {
            last = c.process(0.0005 * if i % 2 == 0 { 1. } else { -1. });
        }
        assert!(last.abs() < 1e-5);
        for i in 0..4800 {
            last = c.process(0.2 * (i as f32 * 0.05).sin());
        }
        assert!(c.gate_gain > 0.99);
        assert!(last.abs() > 0.);
    }

    #[test]
    fn highpass_removes_hum() {
        let mut c = Chain::new(48000);
        c.set(Params {
            highpass: true,
            ..Default::default()
        });
        let mut peak = 0f32;
        for i in 0..96000 {
            let y = c.process((TAU * 30. * i as f32 / 48000.).sin());
            if i > 48000 {
                peak = peak.max(y.abs());
            }
        }
        assert!(peak < 0.15, "{peak}");
    }

    /// Loudness of a sine after the effects, in dB against the input.
    fn response(params: Params, freq: f32, level: f32) -> f32 {
        let mut c = Chain::new(48000);
        c.set(params);
        let (mut input, mut output) = (0f32, 0f32);
        for i in 0..48000 {
            let x = level * (TAU * freq * i as f32 / 48000.).sin();
            let y = c.process(x);
            assert!(y.is_finite() && y.abs() < 8.);
            if i > 24000 {
                input += x * x;
                output += y * y;
            }
        }
        10. * (output / input).log10()
    }

    #[test]
    fn tone_controls_move_only_their_band() {
        for db in [-12, 12] {
            let near = |params, freq, expected: f32, slack: f32| {
                let got = response(params, freq, 0.1);
                assert!((got - expected).abs() < slack, "{params:?} at {freq} Hz: {got} dB");
            };
            let bass = Params { bass: db, ..Default::default() };
            near(bass, 50., db as f32, 1.);
            near(bass, 4000., 0., 0.5);
            let mid = Params { mid: db, ..Default::default() };
            near(mid, 1100., db as f32, 0.5);
            near(mid, 50., 0., 0.5);
            let treble = Params { treble: db, ..Default::default() };
            near(treble, 14000., db as f32, 1.);
            near(treble, 200., 0., 0.5);
        }
    }

    #[test]
    fn radio_narrows_and_distortion_keeps_the_level() {
        let radio = Params { radio: Some(100), ..Default::default() };
        assert!(response(radio, 1200., 0.1) > -3.);
        assert!(response(radio, 100., 0.1) < -30.);
        assert!(response(radio, 10000., 0.1) < -20.);
        for amount in [0, 10, 50, 100] {
            let drive = Params { distortion: Some(amount), ..Default::default() };
            let got = response(drive, 300., 0.35);
            assert!(got.abs() < 4., "{amount}: {got} dB");
        }
        let mut c = Chain::new(48000);
        c.set(Params { metal: Some(100), ..Default::default() });
        let peak = (0..48000).map(|_| c.process(0.5).abs()).fold(0., f32::max);
        assert!((0.6..0.75).contains(&peak), "{peak}");
    }

    #[test]
    fn moving_a_tone_control_does_not_click() {
        let mut c = Chain::new(48000);
        let (mut last, mut jump) = (0f32, 0f32);
        for i in 0..48000 {
            if i % 480 == 0 {
                let db = (i / 480 % 25) - 12;
                c.set(Params { bass: db, mid: 1, treble: -db, ..Default::default() });
            }
            let y = c.process(0.1 * (TAU * 200. * i as f32 / 48000.).sin());
            // Returning from +12 to -12 dB at once is a jump no pointer makes.
            if i > 480 && i % 12000 > 960 {
                jump = jump.max((y - last).abs());
            }
            last = y;
        }
        assert!(jump < 0.06, "{jump}");
    }

    #[test]
    fn compressor_lowers_loud_and_keeps_silence() {
        let mut c = Chain::new(48000);
        c.set(Params {
            compress: Some(100),
            ..Default::default()
        });
        let mut peak = 0f32;
        for i in 0..48000 {
            let y = c.process(0.9 * (i as f32 * 0.07).sin());
            if i > 24000 {
                peak = peak.max(y.abs());
            }
        }
        assert!(peak < 0.6, "{peak}");
        for _ in 0..48000 {
            c.process(0.);
        }
        assert!(c.comp_db.abs() < 0.5);
    }

    #[test]
    fn denoiser_is_finite_and_quiets_hiss() {
        let mut c = Chain::new(48000);
        c.set(Params {
            denoise: Some(100),
            ..Default::default()
        });
        let mut seed = 1u32;
        let (mut input, mut output) = (0f32, 0f32);
        for i in 0..96000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = ((seed >> 9) as f32 / (1 << 23) as f32 - 0.5) * 0.05;
            let y = c.process(x);
            assert!(y.is_finite());
            if i > 48000 {
                input += x * x;
                output += y * y;
            }
        }
        assert!(output < input * 0.5, "{output} vs {input}");
    }

    #[test]
    fn pitch_shift_is_continuous_and_shifts_frequency() {
        let rate = 48000f32;
        for semitones in [-5, 5, 12] {
            let mut c = Chain::new(rate as u32);
            c.set(Params {
                pitch: semitones,
                ..Default::default()
            });
            let freq = 220f32;
            let expected_ratio = 2f32.powf(semitones as f32 / 12.);
            let max_step = 0.5 * (TAU * freq * expected_ratio / rate) * 2.5;
            let mut prev = 0f32;
            let mut crossings = 0usize;
            let mut max_jump = 0f32;
            for i in 0..48000 {
                let x = 0.5 * (TAU * freq * i as f32 / rate).sin();
                let y = c.process(x);
                assert!(y.is_finite());
                if i > 4800 {
                    max_jump = max_jump.max((y - prev).abs());
                    if prev <= 0. && y > 0. {
                        crossings += 1;
                    }
                }
                prev = y;
            }
            let measured = crossings as f32 / 0.9;
            let expected = freq * expected_ratio;
            assert!(
                max_jump < max_step,
                "pitch {semitones}: click/jump {max_jump} > {max_step}"
            );
            assert!(
                (measured - expected).abs() < expected * 0.1,
                "pitch {semitones}: measured {measured} Hz vs expected {expected} Hz"
            );
        }
    }

    #[test]
    fn echo_repeats_at_long_duration() {
        let mut c = Chain::new(48000);
        c.set(Params {
            echo: Some(100),
            echo_duration: Some(100),
            ..Default::default()
        });
        let mut delayed_peak = 0f32;
        for i in 0..48000 {
            let x = if i == 100 { 0.8 } else { 0. };
            let y = c.process(x);
            // 0.80 s = 38400 samples -> impulse at 100 repeats at 38500.
            if (38480..=38520).contains(&i) {
                delayed_peak = delayed_peak.max(y.abs());
            }
        }
        assert!(delayed_peak > 0.3, "expected long echo repeat, got {delayed_peak}");
    }
}
