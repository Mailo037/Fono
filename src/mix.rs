use crate::{
    clips::Clip,
    routing::Settings,
    voice::{Chain, Params},
};
use crossbeam_queue::ArrayQueue;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed},
};

const VOICES: usize = 32;

/// Two 1 ms blocks of lookahead. As one block plays, the next block's
/// peak is already known, so a gain ramp can finish before the loud sample.
/// The same envelope is used for both destinations.
struct Limiter {
    delay: Box<[f32]>,
    index: usize,
    current_peak: f32,
    next_peak: f32,
    gain: f32,
    slope: f32,
}

impl Limiter {
    fn new(rate: u32) -> Self {
        Self {
            delay: vec![0.; 2 * (rate as usize / 1000).max(1)].into_boxed_slice(),
            index: 0,
            current_peak: 0.,
            next_peak: 0.,
            gain: 1.,
            slope: 0.,
        }
    }

    fn feed(&mut self, input: f32) -> f32 {
        let half = self.delay.len() / 2;
        if self.index == 0 || self.index == half {
            let peak = self.current_peak.max(self.next_peak);
            let target = 0.96 / peak.max(0.96);
            // Return to unity over about 120 ms, with a slower tail.
            let end = target.min(self.gain + (1. - self.gain) * 0.008 + 0.00005);
            self.slope = (end - self.gain) / half as f32;
            self.current_peak = self.next_peak;
            self.next_peak = 0.;
        }
        self.next_peak = self.next_peak.max(input.abs());
        let out = std::mem::replace(&mut self.delay[self.index], input);
        self.index += 1;
        if self.index == self.delay.len() {
            self.index = 0;
        }
        self.gain = (self.gain + self.slope).clamp(0., 1.);
        (out * self.gain).clamp(-0.97, 0.97)
    }
}

struct Voice {
    id: usize,
    clip: Arc<Clip>,
    gain: f32,
    /// Where `gain` glides to, so a moved slider does not click.
    target: f32,
    position: f64,
}

enum Event {
    Play(Voice),
    Stop(usize),
    StopAll,
}

pub struct Controls {
    mic: AtomicU32,
    clips: AtomicU32,
    monitor: AtomicU32,
    pub muted: AtomicBool,
    pub listening: AtomicBool,
    pub peak: AtomicU32,
    voice: [AtomicU32; 4],
    active: [AtomicUsize; VOICES],
    progress: [AtomicU32; VOICES],
    /// Percent for each playing clip. The UI may change it at any time.
    volume: [AtomicU32; VOICES],
    events: ArrayQueue<Event>,
    retired: ArrayQueue<Voice>,
}

impl Controls {
    pub fn new(settings: &Settings) -> Arc<Self> {
        Arc::new(Self {
            mic: settings.mic_gain.into(),
            clips: settings.clip_gain.into(),
            monitor: settings.monitor_gain.into(),
            muted: false.into(),
            listening: false.into(),
            peak: 0.into(),
            voice: settings.voice.params().pack().map(AtomicU32::new),
            active: std::array::from_fn(|_| 0.into()),
            progress: std::array::from_fn(|_| 0.into()),
            volume: std::array::from_fn(|_| 0.into()),
            events: ArrayQueue::new(32),
            retired: ArrayQueue::new(64),
        })
    }

    pub fn levels(&self, s: &Settings) {
        self.mic.store(s.mic_gain, Relaxed);
        self.clips.store(s.clip_gain, Relaxed);
        self.monitor.store(s.monitor_gain, Relaxed);
        for (field, value) in self.voice.iter().zip(s.voice.params().pack()) {
            field.store(value, Relaxed);
        }
    }

    pub fn voice(&self) -> [u32; 4] {
        std::array::from_fn(|i| self.voice[i].load(Relaxed))
    }

    pub fn voice_gain(&self) -> u32 {
        if self.muted.load(Relaxed) {
            0
        } else {
            self.mic.load(Relaxed)
        }
    }

    /// A clip can play several times at once. The latest start counts.
    pub fn progress(&self, id: usize) -> Option<f32> {
        self.active.iter().zip(&self.progress)
            .filter(|(slot, _)| slot.load(Relaxed) == id)
            .map(|(_, progress)| f32::from_bits(progress.load(Relaxed)))
            .min_by(f32::total_cmp)
    }

    #[cfg(test)]
    pub fn playing(&self, id: usize) -> bool {
        self.active.iter().any(|slot| slot.load(Relaxed) == id)
    }

    pub fn busy(&self) -> bool {
        !self.events.is_empty() || self.active.iter().any(|slot| slot.load(Relaxed) != 0)
    }

    pub fn play(&self, id: usize, clip: Arc<Clip>, gain: u32) {
        self.collect();
        let gain = gain.min(100) as f32 * 0.01;
        self.events.force_push(Event::Play(Voice { id, clip, gain, target: gain, position: 0. }));
    }

    /// Changes the volume of a clip that is already playing.
    pub fn set_volume(&self, id: usize, gain: u32) {
        for (slot, volume) in self.active.iter().zip(&self.volume) {
            if slot.load(Relaxed) == id {
                volume.store(gain.min(100), Relaxed);
            }
        }
    }

    pub fn stop(&self) {
        self.events.force_push(Event::StopAll);
    }

    pub fn stop_clip(&self, id: usize) {
        self.events.force_push(Event::Stop(id));
    }

    pub fn collect(&self) {
        while self.retired.pop().is_some() {}
    }
}

pub struct Mixer {
    controls: Arc<Controls>,
    voices: [Option<Voice>; VOICES],
    rate: f64,
    next: usize,
    mic: f32,
    clips: f32,
    monitor: f32,
    peak: f32,
    limiter: Limiter,
    /// Only a real microphone gets voice effects. Clip preview has none.
    voice: Option<Box<Chain>>,
}

impl Mixer {
    pub fn new(controls: Arc<Controls>, rate: u32) -> Self {
        Self {
            controls,
            voices: std::array::from_fn(|_| None),
            rate: rate.into(),
            next: 0,
            mic: 0.,
            clips: 0.,
            monitor: 0.,
            peak: 0.,
            limiter: Limiter::new(rate),
            voice: None,
        }
    }

    pub fn with_voice(controls: Arc<Controls>, rate: u32) -> Self {
        let mut mixer = Self::new(controls, rate);
        mixer.voice = Some(Box::new(Chain::new(rate)));
        mixer
    }

    fn remove(&mut self, i: usize) {
        if let Some(voice) = self.voices[i].take() {
            self.controls.active[i].store(0, Relaxed);
            // The UI reclaims large PCM allocations outside the audio thread.
            let _ = self.controls.retired.push(voice);
        }
    }

    pub fn begin(&mut self) {
        for _ in 0..self.controls.events.capacity() {
            let Some(event) = self.controls.events.pop() else {
                break;
            };
            if let Event::Play(voice) = event {
                let i = self
                    .voices
                    .iter()
                    .position(Option::is_none)
                    .unwrap_or(self.next);
                self.next = (i + 1) % VOICES;
                self.remove(i);
                self.controls.progress[i].store(0, Relaxed);
                self.controls.volume[i].store((voice.gain * 100.).round() as u32, Relaxed);
                self.controls.active[i].store(voice.id, Relaxed);
                self.voices[i] = Some(voice);
            } else {
                for i in 0..VOICES {
                    if let Event::Stop(id) = event
                        && !self.voices[i].as_ref().is_some_and(|v| v.id == id)
                    {
                        continue;
                    }
                    self.remove(i);
                }
            }
        }
        let c = &self.controls;
        for (voice, volume) in self.voices.iter_mut().zip(&c.volume) {
            if let Some(voice) = voice {
                voice.target = volume.load(Relaxed) as f32 * 0.01;
            }
        }
        self.mic = c.voice_gain() as f32 * 0.01;
        self.clips = c.clips.load(Relaxed) as f32 * 0.01;
        self.monitor = if c.listening.load(Relaxed) {
            c.monitor.load(Relaxed) as f32 * 0.01
        } else {
            0.
        };
        self.peak = 0.;
        if let Some(chain) = &mut self.voice {
            chain.set(Params::unpack(self.controls.voice()));
        }
    }

    fn next_clip(&mut self) -> f32 {
        let mut clips = 0.0;
        // About 5 ms to most of the way.
        let glide = 1. / (0.005 * self.rate as f32);
        for i in 0..VOICES {
            if let Some(voice) = &mut self.voices[i] {
                if let Some(value) = voice.clip.read(voice.position) {
                    clips += value * voice.gain;
                    voice.gain += (voice.target - voice.gain) * glide;
                    voice.position += voice.clip.rate as f64 / self.rate;
                } else {
                    self.remove(i);
                }
            }
        }
        clips * self.clips
    }

    /// The capture stream is already mixed by Windows. Never feed it back
    /// into the effect or add the same clip twice to the monitor.
    pub fn direct_sample(&mut self, capture: f32) -> (f32, f32) {
        let capture = if capture.is_finite() { capture } else { 0. };
        self.peak = self.peak.max(capture.abs());
        let clips = self.next_clip();
        (self.limiter.feed(clips), capture * self.monitor)
    }

    pub fn sample(&mut self, mic: f32) -> (f32, f32) {
        let mic = if mic.is_finite() { mic } else { 0. };
        let mic = match &mut self.voice {
            Some(chain) => chain.process(mic),
            None => mic,
        } * self.mic;
        let clips = self.next_clip();
        let mix = self.limiter.feed(mic + clips);
        self.peak = self.peak.max(mix.abs());
        (mix, mix * self.monitor)
    }

    pub fn finish(&self) {
        for (i, voice) in self.voices.iter().enumerate() {
            if let Some(v) = voice {
                self.controls.progress[i].store(v.clip.progress(v.position).to_bits(), Relaxed);
            }
        }
        self.controls
            .peak
            .fetch_max((self.peak * 1000.) as u32, Relaxed);
    }
}

/// Each output has its own clock and queue. A stalled USB/Bluetooth device
/// can never block the mic or the other destination.
pub type Pipe = Arc<ArrayQueue<f32>>;
pub fn pipe(rate: u32) -> Pipe {
    Arc::new(ArrayQueue::new(rate as usize * 90 / 1000))
}

pub struct Reader {
    queue: Pipe,
    rates: (usize, usize),
    ratio: f64,
    step: f64,
    frac: f64,
    pair: Option<(f32, f32)>,
    target: usize,
    filtered_error: f64,
    last: f32,
    fade: f32,
    fade_step: f32,
    primed: bool,
    #[cfg(test)]
    pub gaps: usize,
}

impl Reader {
    pub fn new(queue: Pipe, input_rate: u32, output_rate: u32) -> Self {
        let ratio = input_rate as f64 / output_rate as f64;
        Self {
            queue,
            rates: (input_rate as usize, output_rate as usize),
            ratio,
            step: ratio,
            frac: 0.,
            pair: None,
            target: input_rate as usize / 100,
            filtered_error: 0.,
            last: 0.,
            fade: 1.,
            fade_step: 1000. / output_rate as f32,
            primed: false,
            #[cfg(test)]
            gaps: 0,
        }
    }

    pub fn prepare(&mut self, frames: usize) {
        let input_frames = (frames * self.rates.0).div_ceil(self.rates.1);
        let need = (input_frames + self.target).min(self.queue.capacity());
        let mut len = self.queue.len();
        // Never skip a block just because Windows delivered two callbacks
        // close together. Only trim an actual backlog after a stall.
        if len > need + self.rates.0 * 40 / 1000 {
            for _ in need..len {
                self.queue.pop();
            }
            len = need;
            self.pair = None;
            self.filtered_error = 0.;
        }
        if self.pair.is_none() && len >= need {
            self.frac = 0.;
            self.pair = self.queue.pop().zip(self.queue.pop());
            if self.primed {
                self.fade = 0.;
            }
            self.primed = true;
        }
        // Slowly correct independent oscillator drift instead of letting
        // small differences cause recurring buffer slips.
        let error = (len as f64 - need as f64) / self.target as f64;
        if self.pair.is_some() {
            self.filtered_error += (error - self.filtered_error) * 0.025;
        }
        self.step = self.ratio * (1. + (self.filtered_error * 0.001).clamp(-0.001, 0.001));
    }

    pub fn read(&mut self) -> f32 {
        let Some((mut a, mut b)) = self.pair else {
            self.fade = (self.fade - self.fade_step).max(0.);
            return self.last * self.fade;
        };
        let result = a + (b - a) * self.frac as f32;
        self.fade = (self.fade + self.fade_step).min(1.);
        self.last = result;
        self.frac += self.step;
        while self.frac >= 1. {
            self.frac -= 1.;
            a = b;
            let Some(c) = self.queue.pop() else {
                self.pair = None;
                // Add one 10 ms period only when a real underrun occurs.
                // Each endpoint adapts independently, capped at 40 ms.
                self.target = (self.target + self.rates.0 / 100).min(self.rates.0 / 25);
                self.filtered_error = 0.;
                #[cfg(test)]
                {
                    self.gaps += 1;
                }
                return result * self.fade;
            };
            b = c;
        }
        self.pair = Some((a, b));
        result * self.fade
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (Arc<Controls>, Mixer) {
        let c = Controls::new(&Settings {
            clip_gain: 100,
            monitor_gain: 25,
            ..Default::default()
        });
        let m = Mixer::new(c.clone(), 48000);
        (c, m)
    }
    fn clip(x: f32) -> Arc<Clip> {
        Arc::new(Clip {
            samples: vec![x; 1024].into_boxed_slice(),
            rate: 48000,
        })
    }

    fn advance(mixer: &mut Mixer, value: f32) {
        for _ in 0..96 {
            mixer.sample(value);
        }
    }

    #[test]
    fn progress_tracks_each_clip_at_its_own_rate() {
        let (c, mut m) = setup();
        c.play(1, clip(0.25), 100);
        c.play(2, Arc::new(Clip { samples: vec![0.; 1024].into(), rate: 24000 }), 100);
        m.begin();
        for _ in 0..512 {
            m.sample(0.);
        }
        m.finish();
        assert_eq!(c.progress(1), Some(0.5));
        assert_eq!(c.progress(2), Some(0.25));
        c.stop_clip(2);
        m.begin();
        assert_eq!(c.progress(2), None);
        for _ in 0..513 {
            m.direct_sample(0.);
        }
        m.finish();
        assert_eq!(c.progress(1), None);
        c.play(1, clip(0.25), 100);
        m.begin();
        assert_eq!(c.progress(1), Some(0.));
    }

    #[test]
    fn direct_bus_contains_only_clips_and_monitor_uses_capture_once() {
        let (c, mut m) = setup();
        c.play(1, clip(0.25), 100);
        m.begin();
        for _ in 0..96 {
            assert_eq!(m.direct_sample(0.75), (0., 0.));
        }
        assert_eq!(m.direct_sample(0.75), (0.25, 0.));
        c.listening.store(true, Relaxed);
        m.begin();
        assert_eq!(m.direct_sample(0.75), (0.25, 0.1875));
        m.finish();
        assert_eq!(c.peak.load(Relaxed), 750);
        c.muted.store(true, Relaxed);
        c.listening.store(false, Relaxed);
        m.begin();
        assert_eq!(c.voice_gain(), 0);
        assert_eq!(m.direct_sample(0.25), (0.25, 0.));
    }

    #[test]
    fn monitor_off_does_not_change_live_mix() {
        let (c, mut mixer) = setup();
        c.play(1, clip(0.25), 100);
        mixer.begin();
        advance(&mut mixer, 0.5);
        assert_eq!(mixer.sample(0.5), (0.75, 0.));
        c.listening.store(true, Relaxed);
        mixer.begin();
        assert_eq!(mixer.sample(0.5), (0.75, 0.1875));
        c.listening.store(false, Relaxed);
        mixer.begin();
        assert_eq!(mixer.sample(0.5), (0.75, 0.));
    }

    #[test]
    fn removing_one_clip_preserves_other_and_cancels_pending_play() {
        let (c, mut mixer) = setup();
        c.play(1, clip(0.5), 100);
        c.play(2, clip(0.25), 100);
        c.stop_clip(1);
        mixer.begin();
        assert!(!c.playing(1));
        assert!(c.playing(2));
        c.stop_clip(1);
        mixer.begin();
        assert!(c.playing(2));
    }

    #[test]
    fn clip_overlap_mute_stop_and_meter() {
        let (c, mut mixer) = setup();
        c.play(1, clip(0.5), 100);
        c.play(2, clip(0.25), 100);
        mixer.begin();
        advance(&mut mixer, 0.125);
        assert_eq!(mixer.sample(0.125).0, 0.875);
        mixer.finish();
        assert_eq!(c.peak.load(Relaxed), 875);
        c.muted.store(true, Relaxed);
        mixer.begin();
        advance(&mut mixer, -0.9);
        assert_eq!(mixer.sample(-0.9).0, 0.75);
        c.stop_clip(1);
        mixer.begin();
        advance(&mut mixer, 0.);
        assert_eq!(mixer.sample(0.).0, 0.25);
        c.stop();
        mixer.begin();
        advance(&mut mixer, 0.9);
        assert_eq!(mixer.sample(0.9).0, 0.);
        assert!(!c.busy());
    }

    #[test]
    fn volume_changes_while_a_clip_plays() {
        let (c, mut m) = setup();
        let long = |x: f32| Arc::new(Clip { samples: vec![x; 48000].into_boxed_slice(), rate: 48000 });
        c.play(1, long(0.5), 100);
        c.play(2, long(0.25), 40);
        m.begin();
        advance(&mut m, 0.);
        assert!((m.sample(0.).0 - 0.6).abs() < 1e-4);
        c.set_volume(1, 20);
        m.begin();
        let (mut last, mut jump) = (m.sample(0.).0, 0f32);
        for _ in 0..4800 {
            let now = m.sample(0.).0;
            jump = jump.max((now - last).abs());
            last = now;
        }
        // Only the first clip got quieter, and without a click.
        assert!((last - 0.2).abs() < 1e-3, "{last}");
        assert!(jump < 0.01, "{jump}");
        // Every start keeps its own volume, also in a slot used before.
        c.stop();
        c.play(3, long(0.5), 100);
        m.begin();
        for _ in 0..4800 {
            last = m.sample(0.).0;
        }
        assert!((last - 0.5).abs() < 1e-3, "{last}");
    }

    #[test]
    fn same_clip_plays_over_itself() {
        let (c, mut m) = setup();
        c.play(1, clip(0.25), 100);
        m.begin();
        for _ in 0..512 {
            m.sample(0.);
        }
        c.play(1, clip(0.25), 100);
        c.play(1, clip(0.25), 100);
        m.begin();
        advance(&mut m, 0.);
        assert_eq!(m.sample(0.).0, 0.75);
        m.finish();
        assert!(c.progress(1).unwrap() < 0.25);
        for _ in 0..512 {
            m.sample(0.);
        }
        assert_eq!(m.sample(0.).0, 0.5);
        c.stop_clip(1);
        m.begin();
        assert!(!c.busy());
    }

    #[test]
    fn reads_rate_converted_clip_and_returns_to_mic() {
        let (c, mut mixer) = setup();
        c.play(
            1,
            Arc::new(Clip {
                samples: Box::new([0., 0.5]),
                rate: 24000,
            }),
            100,
        );
        mixer.begin();
        for i in 0..96 {
            mixer.sample(if i == 4 { 0.25 } else { 0. });
        }
        assert_eq!(
            [0., 0.25, 0.5, 0.5, 0.25],
            std::array::from_fn(|_| mixer.sample(0.).0)
        );
        assert!(!c.busy());
    }

    #[test]
    fn limiter_preserves_quiet_audio_and_loud_wave_shape() {
        let mut limiter = Limiter::new(48000);
        for _ in 0..96 {
            assert_eq!(limiter.feed(0.125), 0.);
        }
        for _ in 0..96 {
            assert_eq!(limiter.feed(0.), 0.125);
        }
        // A 150 % mic plus a clip can exceed full scale. Check that the
        // peak and half-peak stay proportional instead of both hitting 1.
        for i in 0..4800 {
            let x = [2.4, 1.2, -2.4, -1.2][i % 4];
            let v = limiter.feed(x);
            assert!(v.abs() <= 0.961);
            if i >= 96 {
                assert!((v - x * 0.4).abs() < 0.001);
            }
        }
        for _ in 0..48000 {
            limiter.feed(0.1);
        }
        assert!((limiter.feed(0.1) - 0.1).abs() < 0.001);
    }

    #[test]
    fn jitter_and_clock_drift_do_not_cause_periodic_silence() {
        for skew in [-1, 1] {
            let q = pipe(48000);
            let mut reader = Reader::new(q.clone(), 48000, 48000);
            for block in 0..1000 {
                let frames = match block % 11 {
                    4 => 0,
                    5 => 960,
                    _ => 480,
                };
                let drift = if block % 17 == 0 { skew } else { 0 };
                for _ in 0..frames + drift {
                    q.force_push(0.25);
                }
                reader.prepare(480);
                for _ in 0..480 {
                    let v = reader.read();
                    if block > 120 {
                        assert!((v - 0.25).abs() < 0.001);
                    }
                }
            }
            assert!(reader.gaps <= 1);
        }
    }

    #[test]
    fn clock_conversion_bounded_latency_and_recovery() {
        let q = pipe(48000);
        let mut reader = Reader::new(q.clone(), 48000, 44100);
        reader.prepare(441);
        assert_eq!(reader.read(), 0.);
        for _ in 0..10000 {
            q.force_push(0.375);
        }
        assert_eq!(q.len(), 4320);
        reader.prepare(441);
        assert!(q.len() <= 960);
        for _ in 0..441 {
            assert_eq!(reader.read(), 0.375);
        }
        for _ in 0..550 {
            reader.read();
        }
        assert_eq!(reader.read(), 0.);
        assert_eq!(reader.target, 960);
        for _ in 0..1440 {
            q.force_push(0.5);
        }
        reader.prepare(441);
        assert!(reader.read() < 0.05);
        for _ in 0..48 {
            reader.read();
        }
        assert_eq!(reader.read(), 0.5);
    }
}
