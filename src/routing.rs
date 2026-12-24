use anyhow::{Context, Result, ensure};
use cpal::{
    DeviceType, InterfaceType,
    traits::{DeviceTrait, HostTrait},
};
use crate::theme::{Look, Theme};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What a device looks like to the user. Only picks its icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Mic,
    Webcam,
    Headset,
    Speaker,
    Display,
    Cable,
    /// Made by another program, such as Voicemod.
    Virtual,
}

#[derive(Clone, Debug)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub input: bool,
    pub kind: Kind,
}

impl Endpoint {
    pub fn short(&self) -> &str {
        for prefix in ["Mikrofon (", "Lautsprecher (", "Microphone (", "Speakers ("] {
            if let Some(name) = self
                .name
                .strip_prefix(prefix)
                .and_then(|n| n.strip_suffix(')'))
            {
                return name.strip_suffix(" Microphone").unwrap_or(name);
            }
        }
        &self.name
    }

    /// `display`: Windows reports a digital output of the graphics card.
    /// `paired`: a microphone and an output share this name. Windows calls
    /// many headsets plain speakers, so this is the better sign.
    fn classify(&self, display: bool, paired: bool) -> Kind {
        let n = self.name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
        if has(&["virtual cable", "virtual audio cable"]) {
            Kind::Cable
        } else if !self.physical() {
            Kind::Virtual
        } else if self.input && has(&["cam", "kamera"]) {
            Kind::Webcam
        } else if paired || has(&["headset", "headphone", "kopfhörer", "earphone", "earbuds"]) {
            Kind::Headset
        } else if self.input {
            Kind::Mic
        } else if display && !has(&["digital output", "spdif", "s/pdif", "optical"]) {
            Kind::Display
        } else {
            Kind::Speaker
        }
    }

    pub fn physical(&self) -> bool {
        let n = self.name.to_lowercase();
        ![
            "virtual",
            "voicemod",
            "steam streaming",
            "vb-audio",
            "stereomix",
            "stereo mix",
            "loopback",
            "voicemeeter",
        ]
        .iter()
        .any(|label| n.contains(label))
    }
}

#[derive(Clone, Debug)]
pub struct Route {
    pub label: String,
    pub render: Endpoint,
    /// The recording end other apps choose. A plain output has none.
    pub capture: Option<Endpoint>,
}

/// A provider must match both ends of a real, active pair. A WASAPI
/// render endpoint alone is never advertised as a microphone.
pub trait RoutingProvider {
    fn discover(&self, endpoints: &[Endpoint]) -> Vec<Route>;
}

pub struct WindowsCables;

impl RoutingProvider for WindowsCables {
    fn discover(&self, endpoints: &[Endpoint]) -> Vec<Route> {
        let mut routes = vec![];
        for render in endpoints.iter().filter(|d| !d.input) {
            let name = render.name.to_ascii_lowercase();
            let (label, other) = if name == "cable input (vb-audio virtual cable)" {
                (
                    "VB-CABLE".to_string(),
                    "cable output (vb-audio virtual cable)".to_string(),
                )
            } else if let Some(line) = name.strip_suffix(" (virtual audio cable)") {
                (
                    format!("VAC · {}", &render.name[..line.len()]),
                    name.clone(),
                )
            } else {
                continue;
            };
            let mut captures = endpoints
                .iter()
                .filter(|d| d.input && d.name.eq_ignore_ascii_case(&other));
            if let Some(capture) = captures.next()
                && captures.next().is_none()
                && endpoints
                    .iter()
                    .filter(|d| !d.input && d.name.eq_ignore_ascii_case(&name))
                    .count()
                    == 1
            {
                routes.push(Route {
                    label,
                    render: render.clone(),
                    capture: Some(capture.clone()),
                });
            }
        }
        routes.sort_by_key(|r| r.label != "VB-CABLE");
        routes
    }
}

/// In place of a device ID in `Settings::phones`: whatever output Windows uses.
pub const DEFAULT_OUTPUT: &str = "default";

/// The output Windows uses right now.
pub fn default_output() -> Option<String> {
    let device = cpal::default_host().default_output_device()?;
    device.id().ok().map(|id| id.to_string())
}

#[derive(Default)]
pub struct Devices {
    pub mics: Vec<Endpoint>,
    pub phones: Vec<Endpoint>,
    /// The output Windows uses. It may be one that is not offered as headphones.
    pub default_output: Option<String>,
    /// Complete cables. Only these are ever suggested.
    pub routes: Vec<Route>,
    /// Every other output. The mix plays there, but Discord cannot pick it as an input.
    pub outputs: Vec<Route>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pair {
    pub render: String,
    /// Empty for a plain output.
    pub capture: String,
}

impl Pair {
    pub fn is_cable(&self) -> bool {
        !self.capture.is_empty()
    }
}

impl Route {
    /// The name people look for in Discord, without the driver suffix.
    /// A plain output shows its own name.
    pub fn name(&self) -> &str {
        match &self.capture {
            Some(capture) => capture.name.split(" (").next().unwrap_or(&self.label),
            None => self.render.short(),
        }
    }

    pub fn pair(&self) -> Pair {
        Pair {
            render: self.render.id.clone(),
            capture: self.capture.as_ref().map(|c| c.id.clone()).unwrap_or_default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// No profile existed yet. Only then may Fono pick the route itself.
    #[serde(skip)]
    pub first_run: bool,
    pub show_guide: bool,
    pub mic: String,
    /// A device ID or `DEFAULT_OUTPUT`.
    pub phones: String,
    pub direct: bool,
    pub route: Option<Pair>,
    pub mic_gain: u32,
    pub monitor_gain: u32,
    pub clip_gain: u32,
    /// Individual soundboard levels, keyed by the clip identity used for shortcuts.
    pub clip_volumes: std::collections::BTreeMap<String, u32>,
    pub playback: Playback,
    pub board_tiles: bool,
    pub market_tiles: bool,
    pub auto_discord: bool,
    pub muted: bool,
    pub monitor: bool,
    pub manual_live: bool,
    pub auto_paused: bool,
    pub files: Vec<PathBuf>,
    pub hidden_cues: std::collections::BTreeSet<String>,
    pub shortcuts: std::collections::BTreeMap<String, crate::hotkeys::Shortcut>,
    pub downloads: std::collections::BTreeMap<String, PathBuf>,
    pub voice: Voice,
    /// None follows the Windows language.
    pub english: Option<bool>,
    /// Only for versions up to 0.3.1. `look` decides.
    pub light: bool,
    pub look: Look,
    /// Closing the window keeps Fono running in the notification area.
    pub background: bool,
    /// The user has been told once that closing does not quit.
    pub background_noted: bool,
    /// What every profile uses unless it has its own.
    pub defaults: Base,
    /// All profiles in the user's order, never empty. The fields above hold the
    /// profile in use. Its entry here is only brought up to date on saving.
    pub profiles: Vec<Profile>,
    /// The profile in use.
    pub profile: usize,
    /// Voices the user has saved. Every profile offers all of them.
    pub voices: Vec<SavedVoice>,
}

/// A voice the user has put together, next to the built-in presets.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SavedVoice {
    pub name: String,
    pub icon: crate::avatar::Icon,
    pub voice: Voice,
}

/// A part of the settings a profile may have for itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Group {
    Mic,
    Phones,
    Voice,
    Look,
}

/// A device with its level.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Set {
    pub device: String,
    pub level: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Base {
    pub mic: Set,
    pub phones: Set,
    pub voice: Voice,
    pub look: Look,
}

/// A profile's own values. Switched off, they wait here for the next time.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, bound(deserialize = "T: Deserialize<'de> + Default"))]
pub struct Own<T> {
    pub on: bool,
    pub value: Option<T>,
}

impl<T: Clone> Own<T> {
    fn new(value: T) -> Self {
        Self { on: true, value: Some(value) }
    }
    fn get(&self, default: &T) -> T {
        self.value.as_ref().filter(|_| self.on).unwrap_or(default).clone()
    }
    fn keep(&mut self, default: &mut T, now: T) {
        if self.on { self.value = Some(now) } else { *default = now }
    }
    fn switch(&mut self, on: bool, now: T) {
        self.on = on;
        if on {
            self.value.get_or_insert(now);
        }
    }
}

/// Everything that changes with a profile. The route and the switches for the
/// mix and Monitor stay the same.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    /// Empty for the first one, which is named in the current language.
    pub name: String,
    pub icon: crate::avatar::Icon,
    pub own_mic: Own<Set>,
    pub own_phones: Own<Set>,
    pub own_voice: Own<Voice>,
    pub own_look: Own<Look>,
    /// From before profiles could share these. `migrate` moves them.
    #[serde(skip_serializing)]
    voice: Option<Voice>,
    #[serde(skip_serializing)]
    mic_gain: Option<u32>,
    pub clip_gain: u32,
    pub clip_volumes: std::collections::BTreeMap<String, u32>,
    pub playback: Playback,
    pub files: Vec<PathBuf>,
    pub hidden_cues: std::collections::BTreeSet<String>,
    pub shortcuts: std::collections::BTreeMap<String, crate::hotkeys::Shortcut>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            icon: Default::default(),
            own_mic: Default::default(),
            own_phones: Default::default(),
            own_voice: Default::default(),
            own_look: Default::default(),
            voice: None,
            mic_gain: None,
            clip_gain: 75,
            clip_volumes: Default::default(),
            playback: Playback::default(),
            files: vec![],
            hidden_cues: Default::default(),
            shortcuts: Default::default(),
        }
    }
}

impl Profile {
    pub fn title(&self) -> &str {
        if self.name.is_empty() { crate::lang::t("Standard", "Default") } else { &self.name }
    }

    pub fn owns(&self, group: Group) -> bool {
        match group {
            Group::Mic => self.own_mic.on,
            Group::Phones => self.own_phones.on,
            Group::Voice => self.own_voice.on,
            Group::Look => self.own_look.on,
        }
    }

    fn clamp(&mut self) {
        if let Some(mic) = &mut self.own_mic.value {
            mic.level = mic.level.min(crate::bus::MAX_GAIN);
        }
        if let Some(phones) = &mut self.own_phones.value {
            phones.level = phones.level.min(100);
        }
        for voice in [&mut self.own_voice.value, &mut self.voice].into_iter().flatten() {
            voice.clamp();
        }
        self.mic_gain = self.mic_gain.map(|gain| gain.min(crate::bus::MAX_GAIN));
        self.clip_gain = self.clip_gain.min(100);
        self.clip_volumes.values_mut().for_each(|volume| *volume = (*volume).min(100));
    }
}

/// What a soundboard click does when another clip is already playing.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum Playback {
    Replace,
    Overlay,
    Stop,
}

impl Default for Playback {
    fn default() -> Self { Self::Replace }
}

impl Playback {
    /// Whether a click stops all sounds, and whether it then plays the clicked one.
    /// `busy`: any sound is playing. `again`: the clicked one is.
    pub fn click(self, busy: bool, again: bool) -> (bool, bool) {
        match self {
            Self::Replace => (busy, !again),
            // A clip may also play over itself.
            Self::Overlay => (false, true),
            Self::Stop => (busy, !busy),
        }
    }
}

/// Voice effects. Each keeps its level while switched off.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Voice {
    pub denoise: bool,
    pub denoise_level: u32,
    pub gate: bool,
    pub gate_level: u32,
    pub highpass: bool,
    pub compress: bool,
    pub compress_level: u32,
    pub pitch: i32,
    pub echo: bool,
    pub echo_level: u32,
    pub echo_duration: u32,
    /// Tone in dB. Zero is neutral, so these need no switch.
    pub bass: i32,
    pub mid: i32,
    pub treble: i32,
    pub distortion: bool,
    pub distortion_level: u32,
    pub radio: bool,
    pub radio_level: u32,
    pub metal: bool,
    pub metal_level: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            denoise: false,
            denoise_level: 100,
            gate: false,
            gate_level: 30,
            highpass: false,
            compress: false,
            compress_level: 50,
            pitch: 0,
            echo: false,
            echo_level: 50,
            echo_duration: 50,
            bass: 0,
            mid: 0,
            treble: 0,
            distortion: false,
            distortion_level: 40,
            radio: false,
            radio_level: 70,
            metal: false,
            metal_level: 50,
        }
    }
}

impl Voice {
    pub fn params(&self) -> crate::voice::Params {
        crate::voice::Params {
            denoise: self.denoise.then_some(self.denoise_level),
            gate: self.gate.then_some(self.gate_level),
            highpass: self.highpass,
            compress: self.compress.then_some(self.compress_level),
            pitch: self.pitch.clamp(crate::voice::PITCH_MIN, crate::voice::PITCH_MAX),
            echo: self.echo.then_some(self.echo_level),
            echo_duration: self.echo.then_some(self.echo_duration),
            bass: self.bass,
            mid: self.mid,
            treble: self.treble,
            distortion: self.distortion.then_some(self.distortion_level),
            radio: self.radio.then_some(self.radio_level),
            metal: self.metal.then_some(self.metal_level),
        }
    }
    pub fn any(&self) -> bool {
        self.params().active()
    }

    fn clamp(&mut self) {
        self.denoise_level = self.denoise_level.min(100);
        self.gate_level = self.gate_level.min(crate::voice::GATE_RANGE);
        self.compress_level = self.compress_level.min(100);
        self.pitch = self.pitch.clamp(crate::voice::PITCH_MIN, crate::voice::PITCH_MAX);
        self.echo_level = self.echo_level.min(100);
        self.echo_duration = self.echo_duration.min(100);
        for tone in [&mut self.bass, &mut self.mid, &mut self.treble] {
            *tone = (*tone).clamp(-crate::voice::TONE_RANGE, crate::voice::TONE_RANGE);
        }
        for level in [&mut self.distortion_level, &mut self.radio_level, &mut self.metal_level] {
            *level = (*level).min(100);
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            first_run: false,
            show_guide: false,
            mic: String::new(),
            phones: String::new(),
            direct: false,
            route: None,
            mic_gain: 100,
            monitor_gain: 35,
            clip_gain: 75,
            clip_volumes: Default::default(),
            playback: Playback::default(),
            board_tiles: true,
            market_tiles: false,
            auto_discord: false,
            muted: false,
            monitor: false,
            manual_live: false,
            auto_paused: false,
            files: vec![],
            hidden_cues: Default::default(),
            shortcuts: Default::default(),
            downloads: Default::default(),
            voice: Voice::default(),
            english: None,
            light: false,
            look: Look::default(),
            defaults: Base::default(),
            background: true,
            background_noted: false,
            profiles: vec![Profile::default()],
            profile: 0,
            voices: vec![],
        }
    }
}

const PROFILE: &str = "fono.json";
const BACKUP: &str = "fono.backup.json";

/// Where the loaded settings come from.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Origin {
    /// The profile, or a first launch.
    #[default]
    Profile,
    /// The profile was damaged. These are the last saved settings.
    Backup,
    /// The profile and its backup were damaged.
    Reset,
}

impl Settings {
    fn first_run() -> Self {
        Self { first_run: true, show_guide: true, ..Self::default() }
    }

    pub fn load() -> Result<(Self, Origin)> {
        Self::load_from(&crate::data::folder()?)
    }

    fn load_from(dir: &Path) -> Result<(Self, Origin)> {
        let path = dir.join(PROFILE);
        if !path.try_exists()? {
            return Ok((Self::first_run(), Origin::Profile));
        }
        // A file that cannot be read may only be locked. Leave it alone.
        let data = std::fs::read(&path)?;
        if let Ok(settings) = Self::parse(&data) {
            return Ok((settings, Origin::Profile));
        }
        // Keep the damaged file. The next save writes a new one.
        let damaged = (1..)
            .map(|n| dir.join(format!("fono.damaged-{n}.json")))
            .find(|path| !path.exists())
            .context("fono.damaged")?;
        std::fs::copy(&path, damaged)?;
        let backup = std::fs::read(dir.join(BACKUP)).ok().and_then(|data| Self::parse(&data).ok());
        let origin = if backup.is_some() { Origin::Backup } else { Origin::Reset };
        let settings = backup.unwrap_or_default();
        settings.save_to(dir)?;
        Ok((settings, origin))
    }

    fn parse(data: &[u8]) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_slice(data)?;
        let (shared, look) = (value.get("defaults").is_some(), value.get("look").is_some());
        let mut s: Self = serde_json::from_value(value)?;
        if !look && s.light {
            s.look.theme = Theme::Paper;
        }
        s.mic_gain = s.mic_gain.min(crate::bus::MAX_GAIN);
        s.monitor_gain = s.monitor_gain.min(100);
        s.clip_gain = s.clip_gain.min(100);
        s.clip_volumes.values_mut().for_each(|volume| *volume = (*volume).min(100));
        s.voice.clamp();
        s.profiles.iter_mut().for_each(Profile::clamp);
        s.voices.iter_mut().for_each(|saved| saved.voice.clamp());
        if s.profiles.is_empty() {
            s.profiles.push(Profile::default());
        }
        s.profile = s.profile.min(s.profiles.len() - 1);
        s.defaults.mic.level = s.defaults.mic.level.min(crate::bus::MAX_GAIN);
        s.defaults.phones.level = s.defaults.phones.level.min(100);
        s.defaults.voice.clamp();
        if !shared {
            s.migrate();
        }
        Ok(s)
    }

    /// Until now, every profile had its own voice and microphone level. The first
    /// one becomes the standard, and the others keep only what differs.
    fn migrate(&mut self) {
        let now = self.base();
        self.defaults = now.clone();
        if self.profile != 0 {
            let first = &self.profiles[0];
            self.defaults.voice = first.voice.unwrap_or(now.voice);
            self.defaults.mic.level = first.mic_gain.unwrap_or(now.mic.level);
        }
        for (i, profile) in self.profiles.iter_mut().enumerate() {
            let (mut voice, mut level) = (profile.voice.take(), profile.mic_gain.take());
            if i == self.profile {
                (voice, level) = (Some(now.voice), Some(now.mic.level));
            }
            if let Some(voice) = voice.filter(|voice| *voice != self.defaults.voice) {
                profile.own_voice = Own::new(voice);
            }
            if let Some(level) = level.filter(|level| *level != self.defaults.mic.level) {
                profile.own_mic = Own::new(Set { device: now.mic.device.clone(), level });
            }
        }
    }

    fn base(&self) -> Base {
        Base {
            mic: Set { device: self.mic.clone(), level: self.mic_gain },
            phones: Set { device: self.phones.clone(), level: self.monitor_gain },
            voice: self.voice,
            look: self.look,
        }
    }

    /// Fills the fields in use from the profile and the standard.
    fn load_base(&mut self) {
        let (own, base) = (&self.profiles[self.profile], &self.defaults);
        let (mic, phones) = (own.own_mic.get(&base.mic), own.own_phones.get(&base.phones));
        self.voice = own.own_voice.get(&base.voice);
        self.look = own.own_look.get(&base.look);
        self.light = self.look.theme.light();
        (self.mic, self.mic_gain) = (mic.device, mic.level);
        (self.phones, self.monitor_gain) = (phones.device, phones.level);
    }

    /// Whether the profile in use has its own values for a group.
    pub fn owns(&self, group: Group) -> bool {
        self.profiles[self.profile].owns(group)
    }

    /// The first time, the profile starts from what is in use. Later its last
    /// own values come back.
    pub fn set_own(&mut self, group: Group, on: bool) {
        self.keep_profile();
        let now = self.base();
        let own = &mut self.profiles[self.profile];
        match group {
            Group::Mic => own.own_mic.switch(on, now.mic),
            Group::Phones => own.own_phones.switch(on, now.phones),
            Group::Voice => own.own_voice.switch(on, now.voice),
            Group::Look => own.own_look.switch(on, now.look),
        }
        self.load_base();
    }

    /// Brings the entry of the profile in use up to date.
    pub fn keep_profile(&mut self) {
        self.light = self.look.theme.light();
        let now = self.base();
        let entry = &mut self.profiles[self.profile];
        entry.own_mic.keep(&mut self.defaults.mic, now.mic);
        entry.own_phones.keep(&mut self.defaults.phones, now.phones);
        entry.own_voice.keep(&mut self.defaults.voice, now.voice);
        entry.own_look.keep(&mut self.defaults.look, now.look);
        entry.clip_gain = self.clip_gain;
        entry.clip_volumes.clone_from(&self.clip_volumes);
        entry.playback = self.playback;
        entry.files.clone_from(&self.files);
        entry.hidden_cues.clone_from(&self.hidden_cues);
        entry.shortcuts.clone_from(&self.shortcuts);
    }

    /// Changes to another profile. What was in use is kept in its own entry.
    pub fn use_profile(&mut self, index: usize) {
        if index >= self.profiles.len() {
            return;
        }
        self.keep_profile();
        self.profile = index;
        self.load_base();
        let next = self.profiles[index].clone();
        self.clip_gain = next.clip_gain;
        self.clip_volumes = next.clip_volumes;
        self.playback = next.playback;
        self.files = next.files;
        self.hidden_cues = next.hidden_cues;
        self.shortcuts = next.shortcuts;
    }

    /// Removes a profile that is not in use.
    pub fn drop_profile(&mut self, index: usize) {
        if index != self.profile && index < self.profiles.len() {
            self.profiles.remove(index);
            if index < self.profile {
                self.profile -= 1;
            }
        }
    }

    /// A deleted file is gone for every profile.
    pub fn forget_file(&mut self, path: &Path) {
        let identity = path.to_string_lossy();
        for profile in &mut self.profiles {
            profile.files.retain(|f| f != path);
            profile.shortcuts.remove(&*identity);
            profile.clip_volumes.remove(&*identity);
        }
    }

    /// A downloaded file came back under another name.
    pub fn replace_file(&mut self, old: &Path, new: &Path) {
        let (from, to) = (old.to_string_lossy(), new.to_string_lossy());
        for profile in &mut self.profiles {
            profile.files.iter_mut().filter(|f| **f == old).for_each(|f| *f = new.to_owned());
            if let Some(key) = profile.shortcuts.remove(&*from) {
                profile.shortcuts.insert(to.to_string(), key);
            }
            if let Some(volume) = profile.clip_volumes.remove(&*from) {
                profile.clip_volumes.insert(to.to_string(), volume);
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&crate::data::folder()?)
    }

    /// Writes the profile, then the backup, so one of them is always complete.
    fn save_to(&self, dir: &Path) -> Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(dir)?;
        let data = serde_json::to_vec_pretty(self)?;
        for name in [PROFILE, BACKUP] {
            let temp = dir.join(format!("{name}.tmp"));
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(&data)?;
            // Without this, a power cut can leave an empty file under the final name.
            file.sync_all()?;
            drop(file);
            std::fs::rename(temp, dir.join(name))?;
        }
        Ok(())
    }
}

/// The mix or Monitor, stopped because a device is missing.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Dropout {
    pub mix: bool,
    pub monitor: bool,
}

impl Dropout {
    pub fn any(self) -> bool {
        self.mix || self.monitor
    }

    /// The part whose chosen devices are all there. Never another device.
    pub fn ready(self, devices: &Devices, settings: &Settings) -> Self {
        Self {
            mix: self.mix && devices.validate(settings).is_ok(),
            monitor: self.monitor
                && devices.mics.iter().any(|d| d.id == settings.mic)
                && devices.headphones(settings).is_some(),
        }
    }
}

impl Devices {
    pub fn selectable_mics(&self, direct: bool) -> impl Iterator<Item = &Endpoint> {
        self.mics
            .iter()
            .filter(move |mic| !direct || mic.physical())
    }

    /// The headphones in use, if they are there.
    pub fn headphones(&self, s: &Settings) -> Option<&Endpoint> {
        let id = if s.phones == DEFAULT_OUTPUT { self.default_output.as_ref()? } else { &s.phones };
        self.phones.iter().find(|d| d.id == *id)
    }

    /// Whether Monitor and previews play on this output.
    pub fn heard_on(&self, s: &Settings, output: &str) -> bool {
        s.phones == output || self.headphones(s).is_some_and(|d| d.id == output)
    }

    pub fn scan(provider: &dyn RoutingProvider) -> Result<Self> {
        let host = cpal::default_host();
        let found: Vec<_> = host
            .devices()?
            .filter_map(|d| {
                let desc = d.description().ok()?;
                let display = desc.device_type() == DeviceType::Unknown
                    && matches!(
                        desc.interface_type(),
                        InterfaceType::BuiltIn | InterfaceType::Hdmi | InterfaceType::DisplayPort
                    );
                let endpoint = Endpoint {
                    id: d.id().ok()?.to_string(),
                    name: desc.name().to_owned(),
                    input: d.supports_input(),
                    kind: Kind::Speaker,
                };
                Some((endpoint, display))
            })
            .collect();
        let endpoints: Vec<_> = found
            .iter()
            .map(|(d, display)| {
                let paired = found.iter().any(|(o, _)| o.input != d.input && o.short() == d.short());
                Endpoint { kind: d.classify(*display, paired), ..d.clone() }
            })
            .collect();
        let routes = provider.discover(&endpoints);
        let default_output = default_output();
        let available = |input: bool, id: Option<String>| {
            let mut devices: Vec<_> = endpoints
                .iter()
                .filter(|d| {
                    d.input == input
                        && (d.physical()
                            || (input
                                && !routes.iter().any(|r| r.capture.as_ref().is_some_and(|c| c.id == d.id))
                                && !["stereo mix", "stereomix", "loopback"]
                                    .iter()
                                    .any(|n| d.name.to_lowercase().contains(n))))
                })
                .cloned()
                .collect();
            devices.sort_by_key(|d| (!d.physical(), Some(&d.id) != id.as_ref(), d.name.clone()));
            devices
        };
        let mut outputs: Vec<_> = endpoints
            .iter()
            .filter(|d| !d.input && !routes.iter().any(|r| r.render.id == d.id))
            .map(|d| Route { label: d.short().to_owned(), render: d.clone(), capture: None })
            .collect();
        outputs.sort_by_key(|r| (!r.render.physical(), r.label.clone()));
        Ok(Self {
            outputs,
            mics: available(true, host.default_input_device().and_then(|d| d.id().ok()).map(|id| id.to_string())),
            phones: available(false, default_output.clone()),
            default_output,
            routes,
        })
    }

    pub fn suggest(&self, s: &mut Settings) {
        if s.mic.is_empty()
            && let Some(d) = self.mics.iter().find(|d| d.physical())
        {
            s.mic.clone_from(&d.id);
        }
        if s.phones.is_empty()
            && let Some(d) = self.phones.first()
        {
            s.phones.clone_from(&d.id);
        }
        if s.route.is_none() {
            s.route = self.routes.first().map(Route::pair);
        }
        // A new user with an installed cable needs no further setup.
        // Everyone else starts with the direct mix.
        if std::mem::take(&mut s.first_run) {
            s.direct = self.routes.is_empty();
            s.auto_discord = !s.direct;
        }
    }

    pub fn route(&self, s: &Settings) -> Option<&Route> {
        self.routes
            .iter()
            .chain(&self.outputs)
            .find(|r| Some(&r.pair()) == s.route.as_ref())
    }

    pub fn validate(&self, s: &Settings) -> Result<()> {
        ensure!(
            self.mics.iter().any(|d| d.id == s.mic),
            crate::lang::t("Mikrofon fehlt. Bitte neu auswählen.", "Microphone missing. Please choose again.")
        );
        if s.direct {
            let selected = crate::bus::slot(&s.mic).context(crate::lang::t("Ungültige Mikrofon-ID.", "Invalid microphone ID."))?;
            ensure!(
                self.mics.iter().any(|d| d.id == s.mic && d.physical()),
                crate::lang::t("Direktmix benötigt ein physisches Mikrofon.", "Direct mix needs a physical microphone.")
            );
            ensure!(
                self.mics
                    .iter()
                    .filter(|d| crate::bus::slot(&d.id) == Some(selected))
                    .count()
                    == 1,
                crate::lang::t("Mikrofon-ID nicht eindeutig.", "Microphone ID not unique.")
            );
            return Ok(());
        }
        let route = self
            .route(s)
            .context(if s.route.as_ref().is_none_or(Pair::is_cable) {
                crate::lang::t("Virtuelles Kabel fehlt. Beide Endpunkte prüfen.", "Virtual cable missing. Check both endpoints.")
            } else {
                crate::lang::t("Ausgang fehlt. Bitte neu auswählen.", "Output missing. Please choose again.")
            })?;
        // Both ends of a virtual device share the driver name and may be looped.
        let looped = self.mics.iter().any(|m| {
            m.id == s.mic && !m.physical() && m.short() == route.render.short()
        });
        ensure!(
            !looped
                && route.capture.as_ref().is_none_or(|c| s.mic != c.id)
                && !self.heard_on(s, &route.render.id),
            crate::lang::t("Rückkopplung verhindert. Geräte prüfen.", "Feedback prevented. Check the devices.")
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_click_stops_or_plays() {
        for mode in [Playback::Replace, Playback::Overlay, Playback::Stop] {
            assert_eq!(mode.click(false, false), (false, true));
        }
        assert_eq!(Playback::Replace.click(true, false), (true, true));
        assert_eq!(Playback::Replace.click(true, true), (true, false));
        assert_eq!(Playback::Overlay.click(true, false), (false, true));
        assert_eq!(Playback::Overlay.click(true, true), (false, true));
        assert_eq!(Playback::Stop.click(true, false), (true, false));
        assert_eq!(Playback::Stop.click(true, true), (true, false));
    }
    fn endpoint(name: &str, input: bool) -> Endpoint {
        Endpoint {
            name: name.into(),
            id: format!("{name}-{input}"),
            input,
            kind: Kind::Speaker,
        }
    }
    #[test]
    fn profiles_keep_their_own_board_and_voice() {
        // An old file becomes the first profile.
        let mut s = Settings::parse(br#"{"files":["a.wav"],"mic_gain":150,"mic":"usb","voice":{"pitch":3}}"#).unwrap();
        assert_eq!((s.profiles.len(), s.profile), (1, 0));
        let key = crate::hotkeys::Shortcut::parse("f8", Default::default()).unwrap();
        s.shortcuts.insert("a.wav".into(), key);

        let icon = crate::avatar::Icon::Symbol("game".into());
        s.profiles.push(Profile { name: "Gaming".into(), icon: icon.clone(), ..Default::default() });
        s.use_profile(1);
        assert!(s.files.is_empty() && s.shortcuts.is_empty());
        // Without own values it uses the standard.
        assert_eq!((s.mic_gain, s.mic.as_str(), s.voice.pitch), (150, "usb", 3));
        s.set_own(Group::Voice, true);
        assert_eq!(s.voice.pitch, 3);
        s.files = vec!["b.wav".into(), "a.wav".into()];
        s.voice.echo = true;
        s.voices.push(SavedVoice { name: "Cave".into(), voice: s.voice, ..Default::default() });
        s.keep_profile();

        let mut s = Settings::parse(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s.profiles[s.profile].title(), "Gaming");
        assert_eq!((&s.profiles[1].icon, &s.profiles[0].icon), (&icon, &Default::default()));
        assert_eq!(s.files.len(), 2);
        s.use_profile(0);
        assert_eq!((s.files.clone(), s.mic_gain, s.voice.pitch), (vec!["a.wav".into()], 150, 3));
        assert_eq!(s.shortcuts["a.wav"], key);
        s.use_profile(9);
        assert_eq!(s.profile, 0);
        // Saved voices belong to no profile.
        assert!(s.voices.len() == 1 && s.voices[0].voice.echo && !s.voice.echo);

        s.replace_file(Path::new("b.wav"), Path::new("c.wav"));
        s.forget_file(Path::new("a.wav"));
        assert_eq!(s.profiles[1].files, [PathBuf::from("c.wav")]);

        // The profile in use stays the same when an earlier one goes.
        s.use_profile(1);
        s.drop_profile(1);
        assert_eq!(s.profiles.len(), 2);
        s.drop_profile(0);
        assert_eq!((s.profiles.len(), s.profile, s.profiles[0].title()), (1, 0, "Gaming"));
        assert!(s.voice.echo);
    }

    #[test]
    fn profiles_share_the_standard_until_they_differ() {
        // Written before profiles could share: the second one is in use.
        let old = br#"{"mic":"usb","mic_gain":120,"phones":"ears","light":true,"voice":{"pitch":-9},"profile":1,
            "profiles":[{"voice":{"pitch":2},"mic_gain":100},{"voice":{"pitch":0},"mic_gain":100},{"voice":{"pitch":2},"mic_gain":100}]}"#;
        let mut s = Settings::parse(old).unwrap();
        let state = |s: &Settings| (s.voice.pitch, s.mic_gain, s.mic.clone());
        assert_eq!(state(&s), (-9, 120, "usb".into()));
        assert_eq!(s.look.theme, Theme::Paper);
        assert!(s.owns(Group::Voice) && s.owns(Group::Mic) && !s.owns(Group::Look));
        assert!(!s.profiles[2].owns(Group::Voice) && !s.profiles[2].owns(Group::Mic));
        s.use_profile(0);
        assert_eq!(state(&s), (2, 100, "usb".into()));

        // The standard changes for everyone without own values.
        s.voice.pitch = 5;
        s.look.theme = Theme::Forest;
        s.use_profile(2);
        assert_eq!((s.voice.pitch, s.look.theme), (5, Theme::Forest));
        s.use_profile(1);
        assert_eq!((s.voice.pitch, s.look.theme), (-9, Theme::Forest));

        // Own colours and devices stay with their profile.
        s.set_own(Group::Look, true);
        s.look.theme = Theme::Snow;
        s.mic = "headset".into();
        s.keep_profile();
        let mut s = Settings::parse(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(s.light && s.look.theme == Theme::Snow);
        s.use_profile(0);
        assert_eq!((state(&s), s.look.theme), ((5, 100, "usb".into()), Theme::Forest));

        // Switching own values off keeps them for later.
        s.use_profile(1);
        s.set_own(Group::Voice, false);
        assert_eq!(s.voice.pitch, 5);
        s.set_own(Group::Voice, true);
        assert_eq!((s.voice.pitch, s.mic.as_str()), (-9, "headset"));
    }

    #[test]
    fn damaged_profile_entries_are_repaired() {
        let s = Settings::parse(br#"{"profiles":[],"profile":7}"#).unwrap();
        assert_eq!((s.profiles.len(), s.profile), (1, 0));
        let s = Settings::parse(br#"{"profiles":[{"own_mic":{"on":true,"value":{"level":9999}},"own_voice":{"value":{"pitch":99,"bass":-99,"radio_level":999}}}],"defaults":{"phones":{"level":900}},"profile":3,"voices":[{"voice":{"mid":50}}]}"#).unwrap();
        assert_eq!((s.profile, s.profiles[0].own_mic.value.as_ref().unwrap().level, s.defaults.phones.level), (0, crate::bus::MAX_GAIN, 100));
        assert_eq!(s.voices[0].voice.mid, crate::voice::TONE_RANGE);
        let v = s.profiles[0].own_voice.value.unwrap();
        assert_eq!((v.pitch, v.bass, v.radio_level), (crate::voice::PITCH_MAX, -crate::voice::TONE_RANGE, 100));
    }

    #[test]
    fn device_kinds() {
        for (name, input, display, paired, kind) in [
            ("Mikrofon (Speedlink Volity Microphone)", true, false, false, Kind::Mic),
            ("Mikrofon (Logitech StreamCam)", true, false, false, Kind::Webcam),
            ("Lautsprecher (G06-BT)", false, false, true, Kind::Headset),
            ("Mikrofon (G06-BT)", true, false, true, Kind::Headset),
            ("273ELH (NVIDIA High Definition Audio)", false, true, false, Kind::Display),
            ("Realtek Digital Output (Realtek(R) Audio)", false, true, false, Kind::Speaker),
            ("Lautsprecher (Realtek(R) Audio)", false, false, false, Kind::Speaker),
            ("CABLE In 16 Ch (VB-Audio Virtual Cable)", false, false, false, Kind::Cable),
            ("Line 1 (Virtual Audio Cable)", true, false, true, Kind::Cable),
            ("Line (Voicemod Virtual Audio Device (WDM))", false, false, false, Kind::Virtual),
            ("Mikrofon (Steam Streaming Microphone)", true, false, true, Kind::Virtual),
        ] {
            assert_eq!(endpoint(name, input).classify(display, paired), kind, "{name}");
        }
    }
    #[test]
    fn only_full_matching_pairs() {
        let mut list = vec![
            endpoint("Line 1 (Virtual Audio Cable)", false),
            endpoint("Line 2 (Virtual Audio Cable)", true),
            endpoint("CABLE In 16 Ch (VB-Audio Virtual Cable)", false),
            endpoint("CABLE Output (VB-Audio Virtual Cable)", true),
            endpoint("Line (Voicemod Virtual Audio Device (WDM))", false),
        ];
        assert!(WindowsCables.discover(&list).is_empty());
        list.push(endpoint("Line 1 (Virtual Audio Cable)", true));
        list.push(endpoint("CABLE Input (VB-Audio Virtual Cable)", false));
        let routes = WindowsCables.discover(&list);
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].label, "VB-CABLE");
        assert!(routes[0].capture.as_ref().unwrap().input && !routes[0].render.input);
        assert!(!routes[0].capture.as_ref().unwrap().physical());
        list.push(list[3].clone());
        assert_eq!(WindowsCables.discover(&list).len(), 1);
    }
    #[test]
    fn persisted_pair_never_falls_back_to_another_cable() {
        let mut d = Devices {
            mics: vec![endpoint("Mic", true)],
            routes: WindowsCables.discover(&[
                endpoint("Line 1 (Virtual Audio Cable)", true),
                endpoint("Line 1 (Virtual Audio Cable)", false),
            ]),
            ..Default::default()
        };
        let mut s = Settings::default();
        d.suggest(&mut s);
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(d.validate(&s).is_ok());
        s.phones = d.routes[0].render.id.clone();
        assert!(d.validate(&s).is_err());
        s.phones.clear();
        d.routes[0].capture.as_mut().unwrap().id.push('x');
        d.suggest(&mut s);
        assert!(d.validate(&s).is_err());
    }

    #[test]
    fn plain_outputs_are_chosen_only_by_hand() {
        let output = |name: &str| {
            let render = endpoint(name, false);
            Route { label: render.short().into(), render, capture: None }
        };
        let d = Devices {
            mics: vec![endpoint("Mic", true), endpoint("Mikrofon (Steam Streaming Microphone)", true)],
            phones: vec![endpoint("USB", false)],
            outputs: vec![output("USB"), output("Monitor"), output("Lautsprecher (Steam Streaming Microphone)")],
            ..Default::default()
        };
        let mut s = Settings::first_run();
        d.suggest(&mut s);
        assert!(s.direct && s.route.is_none());

        s.direct = false;
        s.route = Some(d.outputs[1].pair());
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(!s.route.as_ref().unwrap().is_cable());
        assert_eq!(d.route(&s).unwrap().name(), "Monitor");
        assert!(d.validate(&s).is_ok());
        // Never onto the headphones that play Monitor and previews.
        s.route = Some(d.outputs[0].pair());
        assert!(d.validate(&s).is_err());
        // Never back into the microphone of the same virtual device.
        s.route = Some(d.outputs[2].pair());
        assert!(d.validate(&s).is_ok());
        s.mic = d.mics[1].id.clone();
        assert!(d.validate(&s).is_err());
    }

    #[test]
    fn default_output_follows_windows() {
        let (usb, screen) = (endpoint("USB", false), endpoint("Monitor", false));
        let mut d = Devices {
            mics: vec![endpoint("Mic", true)],
            phones: vec![usb.clone(), screen.clone()],
            outputs: vec![Route { label: "Monitor".into(), render: screen.clone(), capture: None }],
            default_output: Some(usb.id.clone()),
            ..Default::default()
        };
        let mut s = Settings { phones: DEFAULT_OUTPUT.into(), route: Some(d.outputs[0].pair()), ..Default::default() };
        d.suggest(&mut s);
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.phones, DEFAULT_OUTPUT);
        let both = Dropout { mix: true, monitor: true };
        assert_eq!(d.headphones(&s).unwrap().id, usb.id);
        assert_eq!(both.ready(&d, &s), both);

        // Windows changes to the output that already plays the mix.
        d.default_output = Some(screen.id.clone());
        assert_eq!(d.headphones(&s).unwrap().id, screen.id);
        assert!(d.heard_on(&s, &screen.id) && !d.heard_on(&s, &usb.id));
        assert!(d.validate(&s).is_err());
        // A chosen device stays.
        s.phones = usb.id.clone();
        assert_eq!(d.headphones(&s).unwrap().id, usb.id);
        assert!(d.validate(&s).is_ok());

        // Never into a cable, even if Windows plays there.
        s.phones = DEFAULT_OUTPUT.into();
        for output in [None, Some("CABLE Input".to_string())] {
            d.default_output = output;
            assert!(d.headphones(&s).is_none());
            assert_eq!(both.ready(&d, &s), Dropout { mix: true, monitor: false });
        }
    }

    #[test]
    fn first_run_prefers_an_installed_cable_once() {
        let cable = Devices {
            routes: WindowsCables.discover(&[
                endpoint("Line 1 (Virtual Audio Cable)", true),
                endpoint("Line 1 (Virtual Audio Cable)", false),
                endpoint("CABLE Output (VB-Audio Virtual Cable)", true),
                endpoint("CABLE Input (VB-Audio Virtual Cable)", false),
            ]),
            ..Default::default()
        };
        let mut s = Settings::first_run();
        cable.suggest(&mut s);
        assert!(!s.direct && s.auto_discord && !s.manual_live);
        assert_eq!(cable.route(&s).unwrap().label, "VB-CABLE");

        // Later scans and existing profiles keep the user's choice.
        s.direct = true;
        s.auto_discord = false;
        cable.suggest(&mut s);
        assert!(s.direct && !s.auto_discord);
        let mut saved: Settings = serde_json::from_str(r#"{"direct":true,"show_guide":true}"#).unwrap();
        cable.suggest(&mut saved);
        assert!(saved.direct && !saved.auto_discord);

        let mut s = Settings::first_run();
        Devices::default().suggest(&mut s);
        assert!(s.direct && !s.auto_discord);
    }

    #[test]
    fn guide_only_opens_for_unfinished_new_profiles() {
        let mut settings = Settings::first_run();
        for pending in [true, false] {
            settings.show_guide = pending;
            let saved = serde_json::to_vec(&settings).unwrap();
            assert_eq!(serde_json::from_slice::<Settings>(&saved).unwrap().show_guide, pending);
        }
        assert!(Settings::first_run().show_guide);
        assert!(!serde_json::from_str::<Settings>("{}").unwrap().show_guide);
    }

    #[test]
    fn dropout_waits_for_exactly_the_chosen_devices() {
        let cable = [
            endpoint("Line 1 (Virtual Audio Cable)", true),
            endpoint("Line 1 (Virtual Audio Cable)", false),
        ];
        let mut d = Devices {
            mics: vec![endpoint("Mic", true)],
            phones: vec![endpoint("USB", false)],
            routes: WindowsCables.discover(&cable),
            ..Default::default()
        };
        let mut s = Settings::default();
        d.suggest(&mut s);
        let both = Dropout { mix: true, monitor: true };
        assert_eq!(both.ready(&d, &s), both);
        let mix = Dropout { mix: true, monitor: false };
        assert_eq!(mix.ready(&d, &s), mix);

        // Other headphones do not replace the missing ones.
        d.phones = vec![endpoint("Speakers", false)];
        assert_eq!(both.ready(&d, &s), mix);
        // Without the cable only Monitor can continue.
        d.phones = vec![endpoint("USB", false)];
        d.routes.clear();
        assert_eq!(both.ready(&d, &s), Dropout { mix: false, monitor: true });
        // Nothing works without the microphone.
        d.routes = WindowsCables.discover(&cable);
        d.mics = vec![endpoint("Webcam", true)];
        assert!(!both.ready(&d, &s).any());
    }

    #[test]
    fn damaged_profile_falls_back_to_the_backup_and_is_kept() {
        let dir = std::env::current_dir().unwrap().join("target")
            .join(format!("profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let load = || Settings::load_from(&dir).unwrap();
        let (first, origin) = load();
        assert!(first.first_run && origin == Origin::Profile);

        let saved = Settings { clip_gain: 42, files: vec!["a.wav".into()], ..Default::default() };
        saved.save_to(&dir).unwrap();
        assert_eq!((load().0.clip_gain, load().1), (42, Origin::Profile));

        // A power cut can leave zeros behind.
        std::fs::write(dir.join(PROFILE), [0; 64]).unwrap();
        let (settings, origin) = load();
        assert_eq!((settings.clip_gain, origin), (42, Origin::Backup));
        assert_eq!(settings.files, saved.files);
        assert_eq!(std::fs::read(dir.join("fono.damaged-1.json")).unwrap(), [0; 64]);
        assert_eq!(load().1, Origin::Profile);

        for name in [PROFILE, BACKUP] {
            std::fs::write(dir.join(name), "{").unwrap();
        }
        let (settings, origin) = load();
        assert!(origin == Origin::Reset && !settings.first_run && settings.files.is_empty());
        assert_eq!(std::fs::read(dir.join("fono.damaged-2.json")).unwrap(), b"{");
        assert_eq!(load().1, Origin::Profile);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preserves_controls_and_accepts_old_profiles() {
        let legacy: Settings =
            serde_json::from_str(r#"{"mic":"speedlink","mic_gain":150}"#).unwrap();
        assert!(!legacy.monitor && !legacy.manual_live && !legacy.direct);
        assert!(legacy.board_tiles && !legacy.market_tiles);
        assert_eq!(legacy.playback, Playback::Replace);
        assert!(legacy.shortcuts.is_empty() && legacy.downloads.is_empty());
        let key = crate::hotkeys::Shortcut::parse("f8", Default::default()).unwrap();
        let settings = Settings {
            shortcuts: [("a.wav".into(), key)].into(),
            downloads: [("example".into(), PathBuf::from("a.wav"))].into(),
            muted: true,
            monitor: true,
            manual_live: true,
            auto_discord: true,
            direct: true,
            phones: "usb".into(),
            board_tiles: false,
            market_tiles: true,
            clip_gain: 47,
            monitor_gain: 21,
            files: vec![PathBuf::from("a.wav")],
            ..legacy
        };
        let s: Settings = serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert!(!s.board_tiles && s.market_tiles);
        assert!(s.muted && s.monitor && s.manual_live && s.auto_discord && s.direct);
        assert_eq!((s.mic.as_str(), s.phones.as_str()), ("speedlink", "usb"));
        assert_eq!((s.mic_gain, s.monitor_gain, s.clip_gain), (150, 21, 47));
        assert_eq!(s.files, settings.files);
        assert_eq!(s.shortcuts, settings.shortcuts);
        assert_eq!(s.downloads, settings.downloads);
    }

    #[test]
    fn direct_tracks_only_a_unique_physical_mic_without_cables() {
        let mut a = endpoint("Speedlink", true);
        a.id = "wasapi:{0.0.1.00000000}.{12345d48-0000-4000-8000-000000000001}".into();
        let mut b = endpoint("USB Audio", true);
        b.id = a.id.replace("12345", "67890");
        let mut d = Devices {
            mics: vec![a.clone(), b.clone()],
            ..Default::default()
        };
        let mut s = Settings {
            direct: true,
            mic: a.id.clone(),
            ..Default::default()
        };
        d.validate(&s).unwrap();
        s.mic = b.id.clone();
        d.validate(&s).unwrap();
        assert_ne!(crate::bus::slot(&a.id), crate::bus::slot(&s.mic));
        d.mics[0].id = b.id.replace("d48", "d47");
        assert!(d.validate(&s).is_err());
        d.mics.remove(0);
        d.mics[0].name = "Virtual Audio Cable".into();
        assert!(d.validate(&s).is_err());
        assert_eq!(d.selectable_mics(true).count(), 0);
        assert_eq!(d.selectable_mics(false).count(), 1);
    }
}
