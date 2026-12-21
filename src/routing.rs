use anyhow::{Context, Result, ensure};
use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub input: bool,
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
    pub capture: Endpoint,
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
                    capture: capture.clone(),
                });
            }
        }
        routes.sort_by_key(|r| r.label != "VB-CABLE");
        routes
    }
}

#[derive(Default)]
pub struct Devices {
    pub mics: Vec<Endpoint>,
    pub phones: Vec<Endpoint>,
    pub routes: Vec<Route>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pair {
    pub render: String,
    pub capture: String,
}

impl Route {
    /// The name people look for in Discord, without the driver suffix.
    pub fn capture_name(&self) -> &str {
        self.capture.name.split(" (").next().unwrap_or(&self.label)
    }

    pub fn pair(&self) -> Pair {
        Pair {
            render: self.render.id.clone(),
            capture: self.capture.id.clone(),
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
    /// Light theme instead of the default dark one.
    pub light: bool,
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
        }
    }
    pub fn any(&self) -> bool {
        self.params().active()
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
        }
    }
}

impl Settings {
    fn path() -> Result<PathBuf> {
        Ok(crate::data::folder()?.join("fono.json"))
    }

    fn first_run() -> Self {
        Self { first_run: true, show_guide: true, ..Self::default() }
    }

    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.try_exists()? {
            return Ok(Self::first_run());
        }
        let mut s: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        s.mic_gain = s.mic_gain.min(crate::bus::MAX_GAIN);
        s.monitor_gain = s.monitor_gain.min(100);
        s.clip_gain = s.clip_gain.min(100);
        s.clip_volumes.values_mut().for_each(|volume| *volume = (*volume).min(100));
        s.voice.denoise_level = s.voice.denoise_level.min(100);
        s.voice.gate_level = s.voice.gate_level.min(crate::voice::GATE_RANGE);
        s.voice.compress_level = s.voice.compress_level.min(100);
        s.voice.pitch = s.voice.pitch.clamp(crate::voice::PITCH_MIN, crate::voice::PITCH_MAX);
        s.voice.echo_level = s.voice.echo_level.min(100);
        s.voice.echo_duration = s.voice.echo_duration.min(100);
        Ok(s)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        std::fs::create_dir_all(crate::data::folder()?)?;
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temp, path)?;
        Ok(())
    }
}

impl Devices {
    pub fn selectable_mics(&self, direct: bool) -> impl Iterator<Item = &Endpoint> {
        self.mics
            .iter()
            .filter(move |mic| !direct || mic.physical())
    }

    pub fn scan(provider: &dyn RoutingProvider) -> Result<Self> {
        let host = cpal::default_host();
        let endpoints: Vec<_> = host
            .devices()?
            .filter_map(|d| {
                let desc = d.description().ok()?;
                Some(Endpoint {
                    id: d.id().ok()?.to_string(),
                    name: desc.name().to_owned(),
                    input: d.supports_input(),
                })
            })
            .collect();
        let routes = provider.discover(&endpoints);
        let available = |input: bool, default: Option<cpal::Device>| {
            let id = default.and_then(|d| d.id().ok()).map(|id| id.to_string());
            let mut devices: Vec<_> = endpoints
                .iter()
                .filter(|d| {
                    d.input == input
                        && (d.physical()
                            || (input
                                && !routes.iter().any(|r| r.capture.id == d.id)
                                && !["stereo mix", "stereomix", "loopback"]
                                    .iter()
                                    .any(|n| d.name.to_lowercase().contains(n))))
                })
                .cloned()
                .collect();
            devices.sort_by_key(|d| (!d.physical(), Some(&d.id) != id.as_ref(), d.name.clone()));
            devices
        };
        Ok(Self {
            mics: available(true, host.default_input_device()),
            phones: available(false, host.default_output_device()),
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
            .context(crate::lang::t("Virtuelles Kabel fehlt. Beide Endpunkte prüfen.", "Virtual cable missing. Check both endpoints."))?;
        ensure!(
            s.mic != route.capture.id && s.phones != route.render.id,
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
        assert!(routes[0].capture.input && !routes[0].render.input);
        assert!(!routes[0].capture.physical());
        list.push(list[3].clone());
        assert_eq!(WindowsCables.discover(&list).len(), 1);
    }
    #[test]
    fn persisted_pair_never_falls_back_to_another_cable() {
        let mut d = Devices {
            mics: vec![endpoint("Mic", true)],
            phones: vec![],
            routes: WindowsCables.discover(&[
                endpoint("Line 1 (Virtual Audio Cable)", true),
                endpoint("Line 1 (Virtual Audio Cable)", false),
            ]),
        };
        let mut s = Settings::default();
        d.suggest(&mut s);
        let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert!(d.validate(&s).is_ok());
        s.phones = d.routes[0].render.id.clone();
        assert!(d.validate(&s).is_err());
        s.phones.clear();
        d.routes[0].capture.id.push('x');
        d.suggest(&mut s);
        assert!(d.validate(&s).is_err());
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
