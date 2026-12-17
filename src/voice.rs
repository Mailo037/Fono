// Voice effects shared by Fono and its microphone effect. Nothing in
// process() allocates. The denoiser state is created once in Chain::new().
#![allow(dead_code)]
use nnnoiseless::DenoiseState;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

pub const FRAME: usize = DenoiseState::FRAME_SIZE;
/// Lowest gate threshold in dB. The stored gate value is added to this.
pub const GATE_FLOOR: i32 = -80;
pub const GATE_RANGE: u32 = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Params {
    /// Noise suppression strength 0..=100.
    pub denoise: Option<u32>,
    /// Gate threshold 0..=60, meaning -80..=-20 dB.
    pub gate: Option<u32>,
    pub highpass: bool,
    /// Compressor strength 0..=100.
    pub compress: Option<u32>,
}

impl Params {
    pub fn pack(self) -> [u32; 4] {
        let flags = self.denoise.is_some() as u32
            | (self.gate.is_some() as u32) << 1
            | (self.highpass as u32) << 2
            | (self.compress.is_some() as u32) << 3;
        [
            flags,
            self.denoise.unwrap_or(0),
            self.gate.unwrap_or(0),
            self.compress.unwrap_or(0),
        ]
    }
    pub fn unpack(w: [u32; 4]) -> Self {
        let on = |bit: u32, value: u32, max: u32| (w[0] & bit != 0).then_some(value.min(max));
        Self {
            denoise: on(1, w[1], 100),
            gate: on(2, w[2], GATE_RANGE),
            highpass: w[0] & 4 != 0,
            compress: on(8, w[3], 100),
        }
    }
    pub fn active(&self) -> bool {
        self.denoise.is_some() || self.gate.is_some() || self.highpass || self.compress.is_some()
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
        if params.highpass && !self.params.highpass {
            self.highpass.z1 = 0.;
            self.highpass.z2 = 0.;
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
        v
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
        };
        assert_eq!(Params::unpack(p.pack()), p);
        assert_eq!(Params::unpack([0; 4]), Params::default());
        assert_eq!(Params::unpack([15, 999, 999, 999]).gate, Some(GATE_RANGE));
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
}
