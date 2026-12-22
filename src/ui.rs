use crate::{
    clips::{self, Clip},
    control::Command as ControlCommand,
    engine::{Engine, Preview},
    hotkeys::{Hotkeys, Shortcut},
    icons::{Glyph, app_icon, icon},
    lang::t,
    market::{self, Sound, Source},
    routing::{Devices, Dropout, Origin, Playback, Settings, WindowsCables},
    theme::*,
};
use gpui::{prelude::*, *};
use std::{
    cell::Cell,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::Duration,
};

mod view;

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Mic,
    Phones,
    Cable,
}

#[derive(Clone, Copy)]
enum Gain {
    Mic,
    Monitor,
    Board,
    Denoise,
    Gate,
    Compress,
    Pitch,
    Echo,
    Clip(usize),
    EchoDuration,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Board,
    Market,
}

#[derive(Default)]
struct Feed {
    sounds: Vec<Sound>,
    page: usize,
    loading: bool,
    exhausted: bool,
    failed: bool,
}

impl Feed {
    fn append(&mut self, list: Vec<Sound>) {
        let before = self.sounds.len();
        self.exhausted = list.len() < market::PAGE;
        for sound in list {
            if !self.sounds.iter().any(|x| x.audio == sound.audio) {
                self.sounds.push(sound);
            }
        }
        self.exhausted |= self.sounds.len() == before;
        self.page += 1;
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Filters {
    source: Option<Source>,
    title: bool,
    hide_added: bool,
    alphabetical: bool,
}

const SOURCES: [Source; 2] = [Source::Uwupad, Source::Myinstants];

#[derive(Default)]
struct Market {
    query: String,
    feeds: [Feed; 2],
    filters: Filters,
    request: usize,
    edit: usize,
    pending: bool,
    /// The sound being loaded or played, and its player once it runs.
    preview: Option<(String, Option<Preview>)>,
    saving: Vec<String>,
    scroll: ScrollHandle,
}

fn search_words(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Market {
    fn active_feeds(&self) -> impl Iterator<Item = (Source, &Feed)> {
        SOURCES.into_iter().zip(&self.feeds)
            .filter(|(source, _)| self.filters.source.is_none_or(|selected| selected == *source))
    }

    fn results(&self, settings: &Settings) -> Vec<&Sound> {
        let query = search_words(&self.query);
        let mut hits = Vec::new();
        for (_, feed) in self.active_feeds() {
            for (index, sound) in feed.sounds.iter().enumerate() {
                if self.filters.hide_added && on_board(settings, sound) {
                    continue;
                }
                let title = search_words(&sound.title);
                let rank = if query.is_empty() || title == query {
                    0
                } else if title.starts_with(&query) {
                    1
                } else if title.contains(&query) {
                    2
                } else if query.split_whitespace().all(|word| title.contains(word)) {
                    3
                } else if self.filters.title {
                    continue;
                } else {
                    4
                };
                hits.push((rank, index, title, sound));
            }
        }
        if self.filters.alphabetical {
            hits.sort_by(|a, b| a.2.cmp(&b.2));
        } else {
            // Keep each site's original order within a rank and alternate sources.
            hits.sort_by_key(|hit| (hit.0, hit.1));
        }
        hits.into_iter().map(|hit| hit.3).collect()
    }
}

fn on_board(settings: &Settings, sound: &Sound) -> bool {
    settings.downloads.get(&sound.audio).is_some_and(|path| settings.files.contains(path))
}

/// How a pointer move maps to a level.
#[derive(Clone, Copy)]
enum Axis {
    /// Left to right across a slider.
    Across,
    /// Bottom to top along a fader.
    Up,
    /// Up and down over a knob, starting from its current level.
    Turn(f32),
}

struct Drag {
    gain: Gain,
    axis: Axis,
    /// Left or top edge, or the pointer height where a knob turn started.
    start: f32,
    /// Length of the track, or the distance for a full knob turn.
    width: f32,
}

struct Pad {
    id: usize,
    name: String,
    /// German and English name of a built-in cue.
    names: Option<(&'static str, &'static str)>,
    file: Option<PathBuf>,
    pcm: Option<Arc<Clip>>,
}

impl Pad {
    fn load(settings: &Settings) -> Vec<Self> {
        let mut pads: Vec<_> = settings
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| Pad::from_file(i + 1, f))
            .collect();
        let mut next = pads.len() + 1;
        Self::add_cues(&mut pads, &mut next, settings);
        pads
    }

    fn add_cues(pads: &mut Vec<Self>, next: &mut usize, settings: &Settings) {
        for (names, clip) in clips::cues() {
            if pads.iter().any(|pad| pad.names == Some(names)) {
                continue;
            }
            let pad = Pad {
                id: *next,
                name: names.0.into(),
                names: Some(names),
                file: None,
                pcm: Some(clip),
            };
            if !settings.hidden_cues.contains(&pad.identity()) {
                pads.push(pad);
                *next += 1;
            }
        }
    }

    fn from_file(id: usize, file: &std::path::Path) -> Self {
        Self {
            id,
            name: file
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
            names: None,
            file: Some(file.to_owned()),
            pcm: None,
        }
    }

    fn identity(&self) -> String {
        match &self.file {
            Some(path) => path.to_string_lossy().into_owned(),
            None => format!("cue:{}", self.name),
        }
    }

    fn deck_key(&self) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(self.identity().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }

    fn deletable(&self) -> bool {
        market::folder().is_ok_and(|folder| self.deletable_in(&folder))
    }

    fn deletable_in(&self, folder: &std::path::Path) -> bool {
        self.file.as_ref().is_some_and(|path| {
            path.parent() == Some(folder)
                && path.extension().and_then(|e| e.to_str())
                    .is_some_and(|ext| clips::FORMATS.contains(&ext.to_ascii_lowercase().as_str()))
                && path.is_file()
        })
    }

    fn title(&self) -> &str {
        match self.names {
            Some((de, en)) => t(de, en),
            None => &self.name,
        }
    }
}

/// A part of the desk.
#[derive(Clone, Copy, PartialEq)]
enum Strip {
    Mic,
    Clips,
    Monitor,
    Output,
}

/// What a right-click menu belongs to.
#[derive(Clone)]
enum Target {
    Pad(usize),
    Sound(Sound),
    Strip(Strip),
    Knob { gain: Option<Gain>, on: bool, flip: fn(&mut crate::routing::Voice) },
}

/// A right-click menu at the pointer.
struct Popup {
    at: Point<Pixels>,
    target: Target,
}

#[derive(Clone, Copy, PartialEq)]
enum ClipAction {
    Options,
    Record(Option<Shortcut>),
    Remove,
    Delete,
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Filters(Filters),
    Help,
    Headphones,
    Microphone,
    Discord,
    Info,
    Playback,
}

impl Panel {
    fn is_guide(self) -> bool {
        matches!(self, Self::Headphones | Self::Microphone | Self::Discord)
    }
}

enum UpdateStatus {
    Idle,
    Checking,
    NoUpdate,
    Available(String),
    Failed,
}

pub struct Studio {
    update_status: UpdateStatus,
    panel: Option<Panel>,
    test_ping: Option<Preview>,
    test_monitor: bool,
    update: Option<crate::update::Update>,
    editor: Option<(usize, ClipAction)>,
    hotkeys: Hotkeys,
    bindings: std::collections::HashMap<usize, Shortcut>,
    focus: FocusHandle,
    settings: Settings,
    /// Settings captured before the first preset is applied, for the reset button.
    voice_before_preset: Option<crate::routing::Voice>,
    profile_readable: bool,
    devices: Devices,
    engine: Option<Engine>,
    monitor: bool,
    muted: bool,
    meter: f32,
    menu: Option<Choice>,
    message: Option<String>,
    drag: Option<Drag>,
    pads: Vec<Pad>,
    next_id: usize,
    importing: bool,
    loading: Option<usize>,
    scroll: ScrollHandle,
    auto: crate::discord::AutoMix,
    /// What a missing device interrupted. It comes back with the device.
    waiting: Dropout,
    /// Only the latest wait may reopen devices.
    wait: usize,
    setup_needed: bool,
    setting_up: bool,
    visible: bool,
    tab: Tab,
    market: Market,
    /// Soundboard tiles per row, from the window width.
    columns: usize,
    /// The window is too narrow for the voice rack next to the desk.
    rack_below: bool,
    popup: Option<Popup>,
}

impl Studio {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let profile = Settings::load();
        let profile_readable = profile.is_ok();
        let (mut settings, origin) = profile.unwrap_or_default();
        crate::lang::set_english(settings.english.unwrap_or_else(crate::lang::system_english));
        let mut message = match origin {
            _ if !profile_readable => Some(t("Einstellungen unlesbar. Geräte prüfen.", "Settings unreadable. Check the devices.")),
            Origin::Profile => None,
            Origin::Backup => Some(t("Einstellungen waren beschädigt. Sicherung geladen.", "Settings were damaged. Backup loaded.")),
            Origin::Reset => Some(t("Einstellungen waren beschädigt und sind zurückgesetzt. Die alte Datei bleibt erhalten.", "Settings were damaged and have been reset. The old file is kept.")),
        }.map(String::from);
        set_light(settings.light);
        let devices = Devices::scan(&WindowsCables).unwrap_or_else(|e| {
            message = Some(e.to_string());
            Devices::default()
        });
        let (control_tx, control_rx) = async_channel::bounded(32);
        crate::control::start(control_tx);
        cx.spawn(async move |this, cx| {
            while let Ok(command) = control_rx.recv().await {
                if this.update(cx, |s, cx| s.handle_control(command, cx)).is_err() {
                    break;
                }
            }
        }).detach();
        devices.suggest(&mut settings);
        let pads = Pad::load(&settings);
        let next_id = pads.len() + 1;
        let muted = settings.muted;
        cx.observe_window_visibility(window, |s, visibility, _, cx| {
            s.visible = visibility.is_visible();
            if s.visible {
                cx.notify();
            }
        })
        .detach();
        Self::watch_discord(cx);
        let (hotkeys, events) = Hotkeys::start();
        cx.spawn(async move |this, cx| {
            while let Ok(key) = events.recv().await {
                if this.update(cx, |s, cx| {
                    if let Some((id, ClipAction::Record(_))) = s.editor {
                        s.open_clip(id, ClipAction::Record(Some(key)), cx);
                        cx.notify();
                    } else if s.editor.is_none()
                        && let Some((&id, _)) = s.bindings.iter().find(|(_, k)| **k == key)
                    {
                        s.trigger(id, cx);
                    }
                }).is_err() { break; }
            }
        }).detach();
        let mut studio = Self {
            panel: settings.show_guide.then_some(Panel::Headphones),
            test_ping: None,
            test_monitor: false,
            update_status: UpdateStatus::Idle,
            update: None,
            hotkeys,
            bindings: Default::default(),
            editor: None,
            focus,
            settings,
            voice_before_preset: None,
            profile_readable,
            devices,
            engine: None,
            monitor: false,
            muted,
            meter: 0.,
            menu: None,
            message,
            drag: None,
            pads,
            next_id,
            importing: false,
            loading: None,
            scroll: ScrollHandle::new(),
            auto: Default::default(),
            waiting: Dropout::default(),
            wait: 0,
            setup_needed: false,
            setting_up: false,
            visible: window.is_visible(),
            tab: Tab::Board,
            market: Market::default(),
            columns: 4,
            rack_below: false,
            popup: None,
        };
        for pad in &studio.pads {
            if let Some(&key) = studio.settings.shortcuts.get(&pad.identity()) {
                if studio.hotkeys.set(key, true) {
                    studio.bindings.insert(pad.id, key);
                } else {
                    studio.message = Some(format!("{} · {}", pad.title(),
                        t("Kürzel ist belegt oder ungültig.", "Shortcut unavailable or invalid.")));
                }
            }
        }
        // Development aid: open a panel at start, e.g. FONO_PANEL=filters.
        #[cfg(debug_assertions)]
        if let Ok(name) = std::env::var("FONO_PANEL") {
            studio.panel = match name.as_str() {
                "help" => Some(Panel::Help),
                "info" => Some(Panel::Info),
                "playback" => Some(Panel::Playback),
                "filters" => Some(Panel::Filters(Filters::default())),
                "guide" => Some(Panel::Headphones),
                "discord" => Some(Panel::Discord),
                _ => studio.panel,
            };
            match name.as_str() {
                "mic" => studio.menu = Some(Choice::Mic),
                "clip" => studio.editor = studio.pads.first().map(|pad| (pad.id, ClipAction::Options)),
                "popup" => studio.popup = studio.pads.first().map(|pad| Popup {
                    at: point(px(500.), px(200.)),
                    target: Target::Pad(pad.id),
                }),
                _ => {}
            }
        }
        if studio.settings.auto_paused {
            studio.auto.manual(false);
        }
        if studio.settings.manual_live || studio.settings.monitor {
            // Opening devices clears the message. Damaged settings matter more.
            let note = studio.message.clone().filter(|_| origin != Origin::Profile);
            studio.restore(cx);
            studio.message = note.or(studio.message);
        }
        if crate::update::installed() {
            if std::env::var_os("FONO_UPDATE_FAILED").is_some() {
                studio.message = Some(t("Update fehlgeschlagen. Bitte erneut versuchen.", "Update failed. Please try again.").into());
            }
            cx.spawn(async move |this, cx| {
                loop {
                    if this.update(cx, |s, cx| s.check_updates(cx)).is_err() { break; }
                    cx.background_executor().timer(Duration::from_secs(12 * 60 * 60)).await;
                }
            }).detach();
        }
        studio
    }

    fn handle_control(&mut self, command: ControlCommand, cx: &mut Context<Self>) {
        match command {
            ControlCommand::List { reply } => {
                let clips: Vec<_> = self.pads.iter().map(|pad| serde_json::json!({
                    "id": pad.id, "key": pad.deck_key(), "name": pad.title()
                })).collect();
                let _ = reply.send(serde_json::Value::Array(clips).to_string());
                return;
            }
            ControlCommand::State { reply } => {
                let playing: serde_json::Map<_, _> = self.engine.as_ref().map(|engine| {
                    self.pads.iter().filter_map(|pad| {
                        engine.controls.progress(pad.id).map(|p| (pad.deck_key(), p.into()))
                    }).collect()
                }).unwrap_or_default();
                let busy = self.engine.as_ref().is_some_and(|e| e.controls.busy());
                let _ = reply.send(serde_json::json!({
                    "mix": self.live(), "muted": self.muted, "monitor": self.monitor,
                    "busy": busy, "playing": playing
                }).to_string());
                return;
            }
            ControlCommand::ToggleMix => self.set_mix(!self.live(), cx),
            ControlCommand::SetMix { on } => self.set_mix(on, cx),
            ControlCommand::ToggleMute => self.set_mute(!self.muted),
            ControlCommand::SetMute { on } => self.set_mute(on),
            ControlCommand::ToggleMonitor => self.set_monitor(!self.monitor, cx),
            ControlCommand::SetMonitor { on } => self.set_monitor(on, cx),
            ControlCommand::StopClips => self.stop_clips(),
            ControlCommand::PlayClip { id } => self.trigger(id, cx),
            ControlCommand::PlayKey { key } => {
                if let Some(pad) = self.pads.iter().find(|p| p.deck_key() == key) {
                    self.trigger(pad.id, cx);
                }
            }
        }
        cx.notify();
    }

    fn set_mix(&mut self, on: bool, cx: &mut Context<Self>) {
        let waiting = std::mem::take(&mut self.waiting.mix);
        if !waiting && self.live() == on && self.settings.manual_live == on { return; }
        self.auto.manual(on);
        if self.live() != on { self.start(on, cx); }
        // Starting by hand tries at once. If the device is still gone, keep waiting for it.
        self.waiting.mix = on && waiting && !self.live() && !self.setup_needed;
        self.settings.manual_live = self.live() || self.waiting.mix;
        self.settings.auto_paused = !self.settings.direct && self.settings.auto_discord && self.auto.paused();
        self.save();
    }

    fn set_mute(&mut self, on: bool) {
        if self.muted == on { return; }
        self.muted = on;
        self.settings.muted = on;
        if let Some(engine) = &self.engine {
            engine.controls.muted.store(on, Relaxed);
        }
        self.save();
    }

    fn set_monitor(&mut self, on: bool, cx: &mut Context<Self>) {
        let waiting = std::mem::take(&mut self.waiting.monitor);
        if !waiting && self.monitor == on && self.settings.monitor == on { return; }
        self.message = None;
        if self.monitor != on {
            self.monitor = on;
            if self.live() { self.apply_monitor(); } else { self.start(false, cx); }
        }
        self.waiting.monitor = on && waiting && !self.monitor;
        self.settings.monitor = self.monitor || self.waiting.monitor;
        self.save();
    }

    fn stop_test(&mut self) {
        self.test_ping = None;
        if std::mem::take(&mut self.test_monitor) && self.monitor {
            self.monitor = false;
            if self.live() {
                self.apply_monitor();
            } else {
                self.stop();
            }
        }
    }

    fn guiding(&self) -> bool {
        self.panel.is_some_and(Panel::is_guide)
    }

    fn close_panel(&mut self) {
        self.stop_test();
        if self.guiding() && self.settings.show_guide {
            self.settings.show_guide = false;
            self.save();
        }
        self.panel = None;
    }

    fn test_output(&mut self) {
        self.test_ping = None;
        self.message = None;
        let ping = self.pads.iter().find(|p| p.names == Some(("Ping", "Ping")))
            .and_then(|p| p.pcm.clone())
            .unwrap_or_else(|| clips::cues().remove(0).1);
        match Preview::start(&self.devices, &self.settings, ping) {
            Ok(player) => self.test_ping = Some(player),
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update_status, UpdateStatus::Checking) {
            return;
        }
        self.update_status = UpdateStatus::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async { crate::update::check() }).await;
            this.update(cx, |s, cx| {
                s.update_status = match result {
                    Ok(Some(update)) => {
                        let version = update.version.to_string();
                        if crate::update::installed() {
                            s.update = Some(update);
                        }
                        UpdateStatus::Available(version)
                    }
                    Ok(None) => {
                        s.update = None;
                        UpdateStatus::NoUpdate
                    }
                    Err(_) => UpdateStatus::Failed,
                };
                cx.notify();
            }).ok();
        }).detach();
    }

    fn install_update(&mut self, cx: &mut Context<Self>) {
        if self.setting_up || self.importing || !self.market.saving.is_empty() {
            self.message = Some(t("Bitte warte, bis der Vorgang fertig ist.", "Wait for the current task to finish.").into());
        } else if let Some(update) = &self.update {
            if update.install().is_ok() {
                cx.quit();
                return;
            }
            self.message = Some(t("Update konnte nicht gestartet werden.", "Could not start the update.").into());
        }
        cx.notify();
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        self.monitor = self.settings.monitor;
        self.start(self.settings.manual_live, cx);
        // USB and Bluetooth can become available a few seconds after logon.
        self.keep_waiting(Dropout {
            mix: self.settings.manual_live,
            monitor: self.settings.monitor,
        }, cx);
    }

    /// Brings the mix and Monitor back once their devices are there again.
    /// Never substitutes another device or overrides a stop by the user.
    fn wait_for_devices(&mut self, waiting: Dropout, cx: &mut Context<Self>) {
        self.waiting = waiting;
        self.wait += 1;
        if !waiting.any() {
            return;
        }
        let wait = self.wait;
        cx.spawn(async move |this, cx| {
            // A device that is there but does not open is busy or blocked.
            let mut attempts = 5;
            let mut delay = 1;
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(delay))
                    .await;
                delay = 2;
                let devices = cx
                    .background_spawn(async { Devices::scan(&WindowsCables) })
                    .await;
                let Ok(true) = this.update(cx, |s, cx| {
                    if s.wait != wait {
                        return false;
                    }
                    s.waiting.mix &= !s.live();
                    s.waiting.monitor &= !s.monitor;
                    // Discord auto owns this mix and starts a new one itself.
                    if !s.settings.manual_live && !s.auto.active() {
                        s.waiting.mix = false;
                    }
                    if let Ok(devices) = &devices
                        && !s.guiding()
                        && s.menu.is_none()
                        && s.reconnect(devices, cx)
                    {
                        attempts -= 1;
                        if attempts == 0 {
                            s.waiting = Dropout::default();
                        }
                        cx.notify();
                    }
                    s.waiting.any()
                }) else {
                    break;
                };
            }
        })
        .detach();
    }

    /// Waits on for whatever a new choice did not bring back.
    fn keep_waiting(&mut self, waiting: Dropout, cx: &mut Context<Self>) {
        self.wait_for_devices(Dropout {
            mix: waiting.mix && !self.live() && !self.setup_needed,
            monitor: waiting.monitor && !self.monitor,
        }, cx);
    }

    /// Reopens what is ready. Returns false if every awaited device is still missing.
    fn reconnect(&mut self, devices: &Devices, cx: &mut Context<Self>) -> bool {
        let ready = self.waiting.ready(devices, &self.settings);
        if !ready.any() {
            return false;
        }
        self.monitor |= ready.monitor;
        if ready.mix {
            self.start(true, cx);
        } else if self.live() {
            self.refresh();
            self.apply_monitor();
        } else {
            self.start(false, cx);
        }
        self.waiting.mix &= !self.live() && !self.setup_needed;
        self.waiting.monitor &= !self.monitor;
        true
    }

    fn watch_discord(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(pair) = this.update(cx, |s, _| {
                    s.settings.route.clone().filter(|_| {
                        !s.settings.direct
                            && s.settings.auto_discord
                            && !s.settings.manual_live
                            && !s.guiding()
                    })
                }) else {
                    break;
                };
                if let Some(pair) = pair {
                    let endpoint = pair.capture.clone();
                    let using = cx
                        .background_spawn(async move { crate::discord::using_cable(&endpoint) })
                        .await;
                    if this
                        .update(cx, |s, cx| {
                            if s.settings.direct
                                || s.guiding()
                                || !s.settings.auto_discord
                                || s.settings.manual_live
                                || s.settings.route.as_ref() != Some(&pair)
                            {
                                return;
                            }
                            let live = s.live();
                            if let Some(enabled) = s.auto.update(using, live) {
                                s.start(enabled, cx);
                                if enabled && !s.live() {
                                    s.auto.manual(false);
                                }
                                cx.notify();
                            }
                            if s.settings.auto_paused != s.auto.paused() {
                                s.settings.auto_paused = s.auto.paused();
                                s.save();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
            }
        })
        .detach();
    }

    fn toggle_discord(&mut self, cx: &mut Context<Self>) {
        self.settings.auto_discord = !self.settings.auto_discord;
        if self.auto.active() && self.live() {
            self.start(false, cx);
        }
        self.auto = Default::default();
        self.settings.auto_paused = false;
        self.save();
        cx.notify();
    }

    fn live(&self) -> bool {
        self.engine.as_ref().is_some_and(Engine::is_live)
    }

    // Only the explicit setup button can request Windows elevation.
    // Opening Fono, restoring the profile and switching devices never do.
    fn setup_direct(&mut self, cx: &mut Context<Self>) {
        if self.setting_up || !self.settings.direct {
            return;
        }
        self.setting_up = true;
        self.message = Some(
            if self.engine.as_ref().is_some_and(Engine::effect_outdated) {
                t("Windows-Abfrage bestätigen. Danach läuft der neue Effekt.", "Confirm the Windows prompt. Then the new effect runs.")
            } else {
                t("Nur gewünschte Aufnahmegeräte anhaken und mit OK bestätigen.", "Tick only the recording devices you want and press OK.")
            }
            .into(),
        );
        cx.notify();
        let mic = self.settings.mic.clone();
        cx.spawn(async move |this, cx| {
            let selected = mic.clone();
            let status = cx
                .background_spawn(async move {
                    use std::os::windows::process::CommandExt;
                    let script = std::env::current_exe()
                        .ok()?
                        .with_file_name("Direct")
                        .join("setup.ps1");
                    let shell = PathBuf::from(std::env::var_os("SystemRoot")?)
                        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
                    std::process::Command::new(shell)
                        .args(["-NoProfile", "-NonInteractive", "-File"])
                        .arg(script)
                        .arg("-Microphone")
                        .arg(selected)
                        // A PowerShell 7 parent leaves its module path behind.
                        // Windows PowerShell 5.1 then misses Get-FileHash.
                        .env_remove("PSModulePath")
                        .creation_flags(0x08000000) // CREATE_NO_WINDOW
                        .status()
                        .ok()?
                        .code()
                })
                .await;
            this.update(cx, |s, cx| {
                s.setting_up = false;
                if s.settings.direct && s.settings.mic == mic {
                    if status == Some(0) {
                        s.settings.manual_live = true;
                        s.monitor = s.settings.monitor;
                        s.start(true, cx);
                        s.save();
                    } else {
                        s.message = Some(
                            match status {
                                Some(10) => t("Equalizer APO fehlt.", "Equalizer APO is missing."),
                                Some(11) => t("Dateiprüfung fehlgeschlagen. Einrichtung gestoppt.", "File check failed. Setup stopped."),
                                Some(12) => t("Windows-Bestätigung abgebrochen.", "Windows prompt cancelled."),
                                Some(14) => t("Mikrofon in Equalizer APO auswählen.", "Select the microphone in Equalizer APO."),
                                _ => t("Einrichtung fehlgeschlagen. Anleitung im Fono-Ordner öffnen.", "Setup failed. Open the guide in the Fono folder."),
                            }
                            .into(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self) {
        if !self.profile_readable || self.settings.save().is_err() {
            self.message = Some(t("Einstellungen konnten nicht gespeichert werden.", "Could not save the settings.").into());
        }
    }

    fn stop(&mut self) {
        self.loading = None;
        self.engine.take();
        self.meter = 0.;
    }

    fn refresh(&mut self) {
        match Devices::scan(&WindowsCables) {
            Ok(devices) => {
                self.devices = devices;
                self.devices.suggest(&mut self.settings);
                self.message = None;
            }
            Err(e) => self.message = Some(e.to_string()),
        }
    }

    fn start(&mut self, broadcast: bool, cx: &mut Context<Self>) {
        self.stop();
        if broadcast || !self.settings.direct {
            self.setup_needed = false;
        }
        if !broadcast && !self.monitor {
            return;
        }
        self.refresh();
        if self.message.is_some() {
            self.monitor = false;
            return;
        }
        match Engine::microphone(&self.devices, &self.settings, self.muted, broadcast) {
            Ok(e) => {
                self.engine = Some(e);
                if self.monitor {
                    self.apply_monitor();
                }
                self.watch(cx);
            }
            Err(e) => {
                if broadcast
                    && self.settings.direct
                    && self.devices.validate(&self.settings).is_ok()
                    && crate::bus::Mapping::open(crate::bus::PATH).is_err()
                {
                    self.setup_needed = true;
                }
                if broadcast && self.monitor {
                    self.start(false, cx);
                } else {
                    self.monitor = false;
                }
                self.message = Some(e.to_string());
            }
        }
    }

    fn apply_monitor(&mut self) {
        if let Some(engine) = self.engine.as_mut()
            && let Err(e) = engine.set_monitor(&self.devices, &self.settings, self.monitor)
        {
            self.monitor = false;
            if !self.live() {
                self.stop();
            }
            self.message = Some(e.to_string());
        }
    }

    fn choose(&mut self, which: Choice, index: usize, cx: &mut Context<Self>) {
        self.menu = None;
        self.message = None;
        // A new choice also replaces the device Fono is waiting for.
        let waiting = std::mem::take(&mut self.waiting);
        let mut live = self.live() || waiting.mix;
        self.monitor |= waiting.monitor;
        match which {
            Choice::Mic => {
                let Some(mic) = self
                    .devices
                    .selectable_mics(self.settings.direct)
                    .nth(index)
                else {
                    return;
                };
                self.settings.mic.clone_from(&mic.id);
                live |= self.settings.direct && self.settings.manual_live;
            }
            Choice::Phones => self
                .settings
                .phones
                .clone_from(&self.devices.phones[index].id),
            Choice::Cable => {
                let direct = index == 0;
                let switched = self.settings.direct && !direct;
                let guiding = self.guiding();
                if direct {
                    // The guide only picks the route. The mix starts later.
                    live = !guiding;
                } else {
                    let next = self.devices.routes[index - 1].pair();
                    if self.settings.direct
                        || (self.settings.route.as_ref() != Some(&next) && self.auto.active())
                    {
                        live = false;
                    }
                    self.settings.route = Some(next);
                }
                self.settings.direct = direct;
                self.settings.auto_discord |= switched;
                self.settings.manual_live = live;
                self.settings.auto_paused = false;
                self.auto = Default::default();
                self.start(live, cx);
                self.keep_waiting(Dropout { mix: waiting.mix && live, ..waiting }, cx);
                if switched && !guiding && self.message.is_none() {
                    self.message = Some(format!("{} {}",
                        t("Der Mix startet, sobald Discord diesen Eingang nutzt:", "The mix starts once Discord uses this input:"),
                        self.devices.routes[index - 1].capture_name()));
                }
                self.save();
                cx.notify();
                return;
            }
        }
        if !live && !self.monitor {
            self.stop();
        } else if which == Choice::Phones && !waiting.any() {
            self.apply_monitor();
        } else if which == Choice::Mic || live || waiting.any() {
            self.start(live, cx);
            self.keep_waiting(waiting, cx);
        }
        self.save();
        cx.notify();
    }

    fn watch(&self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine.as_ref() else {
            return;
        };
        let watched = Arc::downgrade(&engine.controls);
        cx.spawn(async move |this, cx| {
            let mut last_busy = false;
            let mut last_connecting = true;
            let mut tick = 80;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(tick))
                    .await;
                let Ok(true) = this.update(cx, |studio, cx| {
                    let Some(engine) = &studio.engine else {
                        return false;
                    };
                    if !watched.ptr_eq(&Arc::downgrade(&engine.controls)) {
                        return false;
                    }
                    let busy = engine.controls.busy();
                    tick = if busy && studio.visible && studio.tab == Tab::Board {
                        33
                    } else if studio.visible || engine.previewing_clip() {
                        80
                    } else {
                        400
                    };
                    engine.controls.collect();
                    let peak = engine.controls.peak.swap(0, Relaxed) as f32 / 1000.;
                    let peak = if peak > 0. {
                        (1. + peak.log10() / 3.).max(0.)
                    } else {
                        0.
                    };
                    let previous = studio.meter;
                    studio.meter = peak.max(studio.meter - 0.09 * tick as f32 / 80.);
                    let connecting = engine.connecting();
                    if engine.failed() {
                        let waiting = Dropout {
                            mix: studio.live() || studio.waiting.mix,
                            monitor: studio.monitor && !studio.test_monitor || studio.waiting.monitor,
                        };
                        studio.stop();
                        studio.monitor = false;
                        studio.test_monitor = false;
                        studio.wait_for_devices(waiting, cx);
                        studio.message = Some(if waiting.any() {
                            t("Gerät getrennt. Fono macht weiter, sobald es wieder da ist.", "Device disconnected. Fono continues once it is back.")
                        } else {
                            t("Gerät getrennt.", "Device disconnected.")
                        }.into());
                    } else if engine.effect_missing() {
                        studio.start(false, cx);
                        studio.setup_needed = true;
                        studio.message = Some(t("Kein Mikrofoneffekt. Equalizer APO prüfen.", "No microphone effect. Check Equalizer APO.").into());
                        cx.notify();
                        return false;
                    } else if engine.monitor_failed() {
                        let waiting = Dropout {
                            monitor: !studio.test_monitor || studio.waiting.monitor,
                            ..studio.waiting
                        };
                        studio.monitor = false;
                        studio.test_monitor = false;
                        if studio.live() {
                            studio.apply_monitor();
                        } else {
                            studio.stop();
                        }
                        studio.wait_for_devices(waiting, cx);
                        studio.message = Some(if waiting.monitor {
                            t("Kopfhörer getrennt. Mithören geht weiter, sobald sie wieder da sind.", "Headphones disconnected. Monitor continues once they are back.")
                        } else {
                            t("Kopfhörer getrennt.", "Headphones disconnected.")
                        }.into());
                    } else if engine.previewing_clip() && !busy {
                        studio.stop();
                    } else if !studio.visible
                        || (!busy
                            && !last_busy
                            && last_connecting == connecting
                            && (previous * 18.).ceil() == (studio.meter * 18.).ceil())
                    {
                        return true;
                    }
                    last_busy = busy;
                    last_connecting = connecting;
                    cx.notify();
                    studio.engine.is_some()
                }) else {
                    break;
                };
            }
        })
        .detach();
    }

    fn adjust(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        let (x, y) = (f32::from(position.x), f32::from(position.y));
        let factor = match drag.axis {
            Axis::Across => (x - drag.start) / drag.width,
            Axis::Up => 1. - (y - drag.start) / drag.width,
            Axis::Turn(from) => from + (drag.start - y) / drag.width,
        }
        .clamp(0., 1.);
        if matches!(drag.gain, Gain::Pitch) {
            self.settings.voice.pitch = (crate::voice::PITCH_MIN as f32
                + factor * (crate::voice::PITCH_MAX - crate::voice::PITCH_MIN) as f32).round() as i32;
            self.apply_levels();
            cx.notify();
            return;
        }
        if let Gain::Clip(id) = drag.gain {
            let Some(pad) = self.pads.iter().find(|pad| pad.id == id) else { return };
            let volume = (factor * 100.).round() as u32;
            self.settings.clip_volumes.insert(pad.identity(), volume);
            cx.notify();
            return;
        }
        let voice = &mut self.settings.voice;
        let (level, max) = match drag.gain {
            Gain::Mic => (&mut self.settings.mic_gain, crate::bus::MAX_GAIN as f32),
            Gain::Monitor => (&mut self.settings.monitor_gain, 100.),
            Gain::Board => (&mut self.settings.clip_gain, 100.),
            Gain::Denoise => (&mut voice.denoise_level, 100.),
            Gain::Gate => (&mut voice.gate_level, crate::voice::GATE_RANGE as f32),
            Gain::Compress => (&mut voice.compress_level, 100.),
            Gain::Pitch => unreachable!(),
            Gain::Echo => (&mut voice.echo_level, 100.),
            Gain::Clip(_) => unreachable!(),
            Gain::EchoDuration => (&mut voice.echo_duration, 100.),
        };
        *level = (factor * max).round() as u32;
        self.apply_levels();
        cx.notify();
    }

    fn apply_levels(&self) {
        if let Some(engine) = &self.engine {
            engine.controls.levels(&self.settings);
        }
    }

    fn open_popup(&mut self, at: Point<Pixels>, target: Target, cx: &mut Context<Self>) {
        self.menu = None;
        self.message = None;
        self.popup = Some(Popup { at, target });
        cx.notify();
    }

    /// Puts a level back to the value of a new profile.
    fn reset_level(&mut self, gain: Gain, cx: &mut Context<Self>) {
        let fresh = Settings::default();
        let voice = fresh.voice;
        let current = &mut self.settings.voice;
        match gain {
            Gain::Mic => self.settings.mic_gain = fresh.mic_gain,
            Gain::Monitor => self.settings.monitor_gain = fresh.monitor_gain,
            Gain::Board => self.settings.clip_gain = fresh.clip_gain,
            Gain::Denoise => current.denoise_level = voice.denoise_level,
            Gain::Gate => current.gate_level = voice.gate_level,
            Gain::Compress => current.compress_level = voice.compress_level,
            Gain::Pitch => current.pitch = voice.pitch,
            Gain::Echo => current.echo_level = voice.echo_level,
            Gain::EchoDuration => current.echo_duration = voice.echo_duration,
            Gain::Clip(id) => {
                if let Some(pad) = self.pads.iter().find(|pad| pad.id == id) {
                    self.settings.clip_volumes.remove(&pad.identity());
                }
            }
        }
        self.apply_levels();
        self.save();
        cx.notify();
    }

    fn toggle_effect(&mut self, flip: fn(&mut crate::routing::Voice), cx: &mut Context<Self>) {
        flip(&mut self.settings.voice);
        self.apply_levels();
        self.save();
        cx.notify();
    }

    fn voice_preset(&mut self, pitch: i32, denoise: bool, gate: bool, compress: bool, cx: &mut Context<Self>) {
        if self.voice_before_preset.is_none() {
            self.voice_before_preset = Some(self.settings.voice);
        }
        {
            let v = &mut self.settings.voice;
            v.pitch = pitch;
            v.denoise = denoise;
            v.gate = gate;
            v.compress = compress;
        }
        self.apply_levels();
        self.save();
        cx.notify();
    }

    fn reset_voice_preset(&mut self, cx: &mut Context<Self>) {
        if let Some(voice) = self.voice_before_preset.take() {
            self.settings.voice = voice;
            self.apply_levels();
            self.save();
            cx.notify();
        }
    }

    fn end_drag(&mut self) {
        if self.drag.take().is_some() {
            self.save();
        }
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        if self.importing {
            return;
        }
        self.message = None;
        self.importing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let files = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title(t("Lokale Clips auswählen", "Choose local clips"))
                        .add_filter(t("Audiodateien", "Audio files"), clips::FORMATS)
                        .pick_files()
                        .unwrap_or_default()
                })
                .await;
            this.update(cx, |s, cx| {
                s.importing = false;
                s.add_files(files, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Adds local audio files from the file dialog, a drop or the clipboard.
    fn add_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (audio, other): (Vec<_>, Vec<_>) = files.into_iter().partition(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| clips::FORMATS.contains(&e.to_ascii_lowercase().as_str()))
        });
        if !other.is_empty() {
            self.message = Some(
                t(
                    "Nur Audiodateien: WAV, MP3, OGG, FLAC, M4A, AAC.",
                    "Audio files only: WAV, MP3, OGG, FLAC, M4A, AAC.",
                )
                .into(),
            );
            cx.notify();
        }
        if audio.is_empty() {
            return;
        }
        self.importing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            for path in audio {
                if this
                    .update(cx, |s, _| s.settings.files.contains(&path))
                    .unwrap_or(true)
                {
                    continue;
                }
                let load_path = path.clone();
                let result = cx
                    .background_spawn(async move { clips::decode(&load_path) })
                    .await;
                if this
                    .update(cx, |s, cx| {
                        match result {
                            Err(e) => {
                                s.message = Some(format!(
                                    "{} · {e}",
                                    path.file_name().unwrap_or_default().to_string_lossy()
                                ))
                            }
                            Ok(clip) => s.add_pad(path, clip),
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            this.update(cx, |s, cx| {
                s.importing = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add_pad(&mut self, path: PathBuf, clip: Arc<Clip>) {
        if self.settings.files.contains(&path) {
            return;
        }
        self.pads.insert(0, Pad::from_file(self.next_id, &path));
        self.cache(self.next_id, clip);
        self.next_id += 1;
        self.settings.files.insert(0, path);
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.save();
    }

    /// Ctrl+V: files from Explorer, a sound link, or text for the search.
    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let mut files = vec![];
        for entry in item.entries() {
            if let ClipboardEntry::ExternalPaths(paths) = entry {
                files.extend(paths.paths().iter().cloned());
            }
        }
        if !files.is_empty() {
            self.add_files(files, cx);
            return;
        }
        let Some(text) = item.text() else {
            return;
        };
        if market::is_link(&text) {
            self.add_link(text, cx);
        } else if self.tab == Tab::Market {
            let room = 80usize.saturating_sub(self.market.query.chars().count());
            self.market.query.extend(text.chars().filter(|c| !c.is_control()).take(room));
            self.typed(cx);
        }
    }

    fn add_link(&mut self, link: String, cx: &mut Context<Self>) {
        self.message = Some(t("Link wird geladen …", "Loading link …").into());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { market::resolve(&link) })
                .await;
            this.update(cx, |s, cx| {
                s.message = None;
                match result {
                    Ok(sound) => s.add_sound(sound, cx),
                    Err(e) => s.message = Some(e.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Downloads a sound into the Clips folder and puts it on the board.
    fn add_sound(&mut self, sound: Sound, cx: &mut Context<Self>) {
        if let Some(path) = self.settings.downloads.get(&sound.audio).cloned()
            && path.is_file()
        {
            if self.settings.files.contains(&path) {
                self.tab = Tab::Board;
                self.market.preview = None;
                if let Some(index) = self.pads.iter().position(|p| p.file.as_ref() == Some(&path)) {
                    self.scroll.scroll_to_item(index / if self.settings.board_tiles { self.columns } else { 1 });
                }
                cx.notify();
                return;
            } else {
                self.tab = Tab::Board;
                self.market.preview = None;
                self.add_files(vec![path], cx);
                return;
            }
        }
        if self.market.saving.contains(&sound.audio) {
            return;
        }
        self.market.saving.push(sound.audio.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let source = sound.clone();
            let result = cx
                .background_spawn(async move { market::download(&source) })
                .await;
            this.update(cx, |s, cx| {
                s.market.saving.retain(|a| *a != sound.audio);
                match result {
                    Ok((path, clip)) => {
                        if let Some(old) = s.settings.downloads.insert(sound.audio.clone(), path.clone())
                            && let Some(pad) = s.pads.iter_mut().find(|p| p.file.as_ref() == Some(&old))
                        {
                            let id = pad.id;
                            let key = s.settings.shortcuts.remove(&pad.identity());
                            *pad = Pad::from_file(id, &path);
                            if let Some(key) = key {
                                s.settings.shortcuts.insert(pad.identity(), key);
                            }
                            s.settings.files.iter_mut().filter(|f| **f == old)
                                .for_each(|f| *f = path.clone());
                            s.cache(id, clip);
                            s.save();
                            cx.notify();
                            return;
                        }
                        s.add_pad(path, clip);
                        if s.tab != Tab::Market {
                            s.message = Some(format!(
                                "{} · {}",
                                sound.title,
                                t("zum Soundboard hinzugefügt.", "added to the soundboard.")
                            ));
                        }
                    }
                    Err(e) => s.message = Some(format!("{} · {e}", sound.title)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_market(&mut self, cx: &mut Context<Self>) {
        self.tab = Tab::Market;
        if self.market.request == 0 {
            self.search(true, cx);
        }
        cx.notify();
    }

    fn apply_filters(&mut self, filters: Filters, cx: &mut Context<Self>) {
        self.panel = None;
        let old = self.market.filters;
        self.market.filters = filters;
        if old.source != filters.source {
            self.search(true, cx);
        } else if old != filters {
            self.market.preview = None;
            self.market.scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }

    /// Loads the first page again (`reset`) or the next one.
    fn search(&mut self, reset: bool, cx: &mut Context<Self>) {
        self.load_feeds(reset, false, cx);
    }

    fn retry_search(&mut self, cx: &mut Context<Self>) {
        self.load_feeds(false, true, cx);
    }

    fn load_feeds(&mut self, reset: bool, retry: bool, cx: &mut Context<Self>) {
        let m = &mut self.market;
        m.edit += 1;
        m.pending = false;
        if reset {
            m.request += 1;
            m.feeds = Default::default();
            m.preview = None;
            m.scroll.set_offset(point(px(0.), px(0.)));
        }
        let request = m.request;
        for (i, source) in SOURCES.into_iter().enumerate() {
            let feed = &mut m.feeds[i];
            if m.filters.source.is_some_and(|selected| selected != source)
                || feed.loading || feed.exhausted || feed.failed != retry
            {
                continue;
            }
            feed.loading = true;
            feed.failed = false;
            let page = feed.page;
            let query = m.query.split_whitespace().collect::<Vec<_>>().join(" ");
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_spawn(async move { market::browse(source, &query, page) })
                    .await;
                this.update(cx, |s, cx| {
                    let m = &mut s.market;
                    if m.request != request {
                        return;
                    }
                    let feed = &mut m.feeds[i];
                    feed.loading = false;
                    match result {
                        Ok(list) => feed.append(list),
                        Err(_) => feed.failed = true,
                    }
                    cx.notify();
                }).ok();
            }).detach();
        }
        cx.notify();
    }

    /// Searches shortly after the last key press.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.market.request += 1;
        self.market.pending = true;
        self.market.edit += 1;
        let edit = self.market.edit;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            this.update(cx, |s, cx| {
                if s.market.edit == edit {
                    s.search(true, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn previewing(&self, audio: &str) -> bool {
        self.market.preview.as_ref().is_some_and(|(a, _)| a == audio)
    }

    /// Plays a sound on the headphones only. A second click stops it.
    fn preview(&mut self, sound: Sound, cx: &mut Context<Self>) {
        let same = self.previewing(&sound.audio);
        self.market.preview = None;
        if same {
            cx.notify();
            return;
        }
        let audio = sound.audio.clone();
        self.market.preview = Some((audio.clone(), None));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let clip = cx
                .background_spawn(async move { market::preview(&sound) })
                .await;
            let started = this.update(cx, |s, cx| {
                if !s.previewing(&audio) {
                    return false;
                }
                let player = clip.and_then(|clip| Preview::start(&s.devices, &s.settings, clip));
                cx.notify();
                match player {
                    Ok(p) => {
                        s.market.preview = Some((audio.clone(), Some(p)));
                        true
                    }
                    Err(e) => {
                        s.market.preview = None;
                        s.message = Some(e.to_string());
                        false
                    }
                }
            });
            if !matches!(started, Ok(true)) {
                return;
            }
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let Ok(going) = this.update(cx, |s, cx| match &s.market.preview {
                    Some((a, Some(p))) if *a == audio => {
                        if p.finished() {
                            s.market.preview = None;
                            cx.notify();
                            false
                        } else {
                            if s.visible {
                                cx.notify();
                            }
                            true
                        }
                    }
                    _ => false,
                }) else {
                    break;
                };
                if !going {
                    break;
                }
            }
        })
        .detach();
    }

    fn paste_link(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        if market::is_link(&text) {
            self.add_link(text, cx);
        } else {
            self.message = Some(
                t(
                    "Erst einen Link von uwupad.me oder myinstants.com kopieren.",
                    "Copy a link from uwupad.me or myinstants.com first.",
                )
                .into(),
            );
            cx.notify();
        }
    }

    fn set_english(&mut self, english: bool, cx: &mut Context<Self>) {
        crate::lang::set_english(english);
        self.settings.english = Some(english);
        self.message = None;
        self.save();
        cx.notify();
    }

    fn set_light(&mut self, light: bool, cx: &mut Context<Self>) {
        set_light(light);
        self.settings.light = light;
        self.save();
        cx.notify();
    }

    fn set_playback(&mut self, playback: Playback, cx: &mut Context<Self>) {
        self.settings.playback = playback;
        self.save();
        cx.notify();
    }

    fn cache(&mut self, id: usize, clip: Arc<Clip>) {
        let mut total = clip.samples.len();
        for pad in &mut self.pads {
            if pad.id == id {
                pad.pcm = Some(clip.clone());
            } else if pad.file.is_some()
                && let Some(data) = &pad.pcm
            {
                if total + data.samples.len() > 2_000_000 {
                    pad.pcm = None;
                } else {
                    total += data.samples.len();
                }
            }
        }
    }

    fn open_clip(&mut self, id: usize, action: ClipAction, cx: &mut Context<Self>) {
        self.editor = Some((id, action));
        self.message = None;
        cx.notify();
    }

    fn bind(&mut self, id: usize, key: Option<Shortcut>) {
        let Some(pad) = self.pads.iter().find(|pad| pad.id == id) else { return };
        let identity = pad.identity();
        let old = self.bindings.get(&id).copied();
        if let Some(key) = key {
            if old != Some(key) && !self.hotkeys.set(key, true) {
                self.message = Some(t("Kürzel belegt. Wähle ein anderes.", "Shortcut in use. Try another.").into());
                return;
            }
            self.bindings.insert(id, key);
            self.settings.shortcuts.insert(identity, key);
        } else {
            self.bindings.remove(&id);
            self.settings.shortcuts.remove(&identity);
        }
        if let Some(previous) = old && old != key {
            self.hotkeys.set(previous, false);
        }
        self.message = None;
        self.editor = None;
        self.save();
    }

    fn remove(&mut self, id: usize, delete: bool) {
        let Some(pad) = self.pads.iter().find(|p| p.id == id) else { return };
        if delete {
            let Some(path) = pad.file.as_ref() else { return };
            if self.editor != Some((id, ClipAction::Delete))
                || !pad.deletable() || std::fs::remove_file(path).is_err()
            {
                self.message = Some(t("Datei konnte nicht gelöscht werden.", "Could not delete the file.").into());
                self.editor = Some((id, ClipAction::Options));
                return;
            }
            self.settings.downloads.retain(|_, f| f != path);
        }
        self.settings.shortcuts.remove(&pad.identity());
        if let Some(path) = &pad.file {
            self.settings.files.retain(|f| f != path);
        } else {
            self.settings.hidden_cues.insert(pad.identity());
        }
        if let Some(key) = self.bindings.remove(&id) {
            self.hotkeys.set(key, false);
        }
        if self.loading == Some(id) {
            self.loading = None;
        }
        if let Some(engine) = &self.engine {
            engine.controls.stop_clip(id);
        }
        self.pads.retain(|p| p.id != id);
        self.editor = None;
        self.message = None;
        self.save();
    }

    fn stop_clips(&mut self) {
        self.loading = None;
        if self.live() || self.monitor {
            if let Some(e) = &self.engine {
                e.controls.stop();
            }
        } else {
            self.stop();
        }
    }

    fn trigger(&mut self, id: usize, cx: &mut Context<Self>) {
        self.message = (self.settings.direct && self.settings.manual_live && !self.live())
            .then(|| t("Nur lokal. Der Mikrofoneffekt ist inaktiv.", "Local only. The microphone effect is off.").into());
        self.loading = None;
        let Some(pad) = self.pads.iter().find(|p| p.id == id) else {
            return;
        };
        let (stop, play) = self.engine.as_ref().map_or((false, true), |engine| {
            self.settings.playback.click(engine.controls.busy(), engine.controls.progress(id).is_some())
        });
        if !play {
            if let Some(engine) = &self.engine {
                engine.controls.stop();
            }
            cx.notify();
            return;
        }
        if let Some(clip) = pad.pcm.clone() {
            if self.engine.is_none() {
                match Engine::audition(&self.devices, &self.settings) {
                    Ok(engine) => {
                        self.engine = Some(engine);
                        self.watch(cx);
                    }
                    Err(e) => {
                        self.message = Some(e.to_string());
                        cx.notify();
                        return;
                    }
                }
            }
            if let Some(engine) = &self.engine {
                if stop {
                    engine.controls.stop();
                }
                let gain = self.settings.clip_volumes
                    .get(&pad.identity()).copied().unwrap_or(100);
                engine.controls.play(id, clip, gain);
            }
        } else if let Some(path) = pad.file.clone() {
            self.loading = Some(id);
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_spawn(async move { clips::decode(&path) })
                    .await;
                this.update(cx, |s, cx| {
                    if s.loading != Some(id) {
                        return;
                    }
                    s.loading = None;
                    match result {
                        Ok(clip) => {
                            s.cache(id, clip);
                            s.trigger(id, cx);
                        }
                        Err(e) => s.message = Some(e.to_string()),
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if self.popup.is_some() {
            if key == "escape" && !event.is_held {
                self.popup = None;
                cx.notify();
            }
            return;
        }
        if let Some(panel) = self.panel {
            if self.menu.is_some() {
                if key == "escape" && !event.is_held {
                    self.menu = None;
                    cx.notify();
                }
                return;
            }
            if let Panel::Filters(filters) = panel && key == "enter" && !event.is_held {
                self.apply_filters(filters, cx);
            } else if key == "escape" && !event.is_held {
                self.close_panel();
                cx.notify();
            }
            return;
        }
        if let Some((id, action)) = self.editor {
            if event.is_held { return; }
            if key == "escape" {
                self.editor = (action != ClipAction::Options).then_some((id, ClipAction::Options));
                self.message = None;
            } else if let ClipAction::Record(pending) = action {
                if key == "enter" && modifiers == Modifiers::default() && pending.is_some() {
                    self.bind(id, pending);
                } else if let Some(key) = Shortcut::parse(key, modifiers) {
                    self.open_clip(id, ClipAction::Record(Some(key)), cx);
                } else {
                    self.editor = Some((id, ClipAction::Record(None)));
                    self.message = Some(t("Ungültiges Kürzel. Probiere Strg+K oder F8.", "Invalid shortcut. Try Ctrl+K or F8.").into());
                }
            }
            cx.notify();
            return;
        }
        if (modifiers.control || modifiers.platform)
            && !modifiers.alt
            && key == "v"
            && self.menu.is_none()
        {
            self.paste(cx);
            return;
        }
        if self.tab == Tab::Market && self.menu.is_none() {
            match key {
                "backspace" => {
                    if self.market.query.pop().is_some() {
                        self.typed(cx);
                    }
                    return;
                }
                "enter" => {
                    self.search(true, cx);
                    return;
                }
                "escape" => {
                    self.market.preview = None;
                    self.message = None;
                    if !self.market.query.is_empty() {
                        self.market.query.clear();
                        self.typed(cx);
                    }
                    cx.notify();
                    return;
                }
                _ => {}
            }
            // Letters arrive through the input handler below.
            return;
        }
        if event.is_held || modifiers != Modifiers::default() {
            return;
        }
        if key == "escape" {
            if self.menu.take().is_none() {
                self.stop_clips();
                self.message = None;
            }
            cx.notify();
        } else if self.menu.is_none()
            && !self.importing
            && let Ok(n @ 1..=9) = key.parse::<usize>()
            && let Some(pad) = self.pads.get(n - 1)
        {
            self.trigger(pad.id, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Feed, Market, Pad, Settings, Sound, Source};

    fn sound(name: &str) -> Sound {
        Sound { title: name.into(), audio: name.into() }
    }

    #[test]
    fn market_ranks_both_sites_and_combines_filters() {
        let mut settings = Settings::default();
        let mut m = Market { query: "  BIG   boom ".into(), ..Default::default() };
        m.feeds[0].append(vec![sound("Boom big"), sound("Other"), sound("Big boom remix")]);
        m.feeds[1].append(vec![sound("BIG-boom!"), sound("A big boom")]);
        let titles = |m: &Market| m.results(&settings).into_iter()
            .map(|s| s.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(&m), ["BIG-boom!", "Big boom remix", "A big boom", "Boom big", "Other"]);
        m.filters.title = true;
        m.filters.alphabetical = true;
        assert_eq!(titles(&m), ["A big boom", "BIG-boom!", "Big boom remix", "Boom big"]);
        m.filters.source = Some(Source::Myinstants);
        assert_eq!(titles(&m), ["A big boom", "BIG-boom!"]);
        settings.downloads.insert("BIG-boom!".into(), "clip.wav".into());
        settings.files.push("clip.wav".into());
        m.filters.hide_added = true;
        assert_eq!(m.results(&settings), [&sound("A big boom")]);
        settings.files.clear();
        assert_eq!(m.results(&settings).len(), 2);
    }

    #[test]
    fn market_stops_on_repeated_pages() {
        let mut feed = Feed::default();
        let page: Vec<_> = (0..super::market::PAGE).map(|i| sound(&i.to_string())).collect();
        feed.append(page.clone());
        assert!(!feed.exhausted);
        feed.append(page.clone());
        assert!(feed.exhausted);
        assert_eq!(feed.sounds, page);
    }


    #[test]
    fn removed_cue_stays_off_the_board_after_reload() {
        let mut settings: super::Settings = serde_json::from_str("{}").unwrap();
        let pads = Pad::load(&settings);
        settings.hidden_cues.insert(pads[0].identity());
        let saved = serde_json::to_vec(&settings).unwrap();
        let restored = Pad::load(&serde_json::from_slice(&saved).unwrap());
        assert!(restored.iter().map(Pad::identity).eq(pads[1..].iter().map(Pad::identity)));
        assert!(restored.iter().enumerate().all(|(i, pad)| pad.id == i + 1));
    }

    #[test]
    fn restoring_cues_preserves_existing_pads_and_ids() {
        let mut settings = super::Settings::default();
        settings.files.push("custom.wav".into());
        let mut pads = Pad::load(&settings);
        let count = pads.len();
        let mut next = count + 1;
        let removed = pads.remove(1).identity();
        let existing = pads[1].id;
        Pad::add_cues(&mut pads, &mut next, &settings);
        assert_eq!(pads.len(), count);
        assert_eq!(pads[0].file.as_ref(), settings.files.first());
        assert_eq!(pads[1].id, existing);
        assert_eq!(pads.last().unwrap().identity(), removed);
        assert_eq!(pads.last().unwrap().id, count + 1);
    }

    #[test]
    fn only_audio_in_clips_can_be_deleted_and_names_do_not_collide() {
        let folder = std::env::current_exe().unwrap().with_file_name("test-clips");
        std::fs::create_dir_all(&folder).unwrap();
        let name = format!("fono-test-{}.mp3", std::process::id());
        let inside = folder.join(&name);
        let outside = folder.parent().unwrap().join(&name);
        let mut files = vec![];
        for path in [&inside, &outside, &inside.with_extension("txt")] {
            drop(std::fs::File::create_new(path).unwrap());
            files.push(Pad::from_file(files.len() + 1, path));
        }
        let allowed: Vec<_> = files.iter().map(|pad| pad.deletable_in(&folder)).collect();
        for pad in &files {
            std::fs::remove_file(pad.file.as_ref().unwrap()).unwrap();
        }
        assert_eq!(allowed, [true, false, false]);
        assert_ne!(files[0].identity(), files[1].identity());
        assert!(!files[0].deletable_in(&folder));
    }
}

/// Text for the marketplace search. Typing always adds at the end.
impl EntityInputHandler for Studio {
    fn text_for_range(
        &mut self,
        range: std::ops::Range<usize>,
        adjusted: &mut Option<std::ops::Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text: Vec<u16> = self.market.query.encode_utf16().collect();
        let range = range.start.min(text.len())..range.end.min(text.len());
        *adjusted = Some(range.clone());
        Some(String::from_utf16_lossy(&text[range]))
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.market.query.encode_utf16().count();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<std::ops::Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _: Option<std::ops::Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab != Tab::Market || self.menu.is_some() || self.panel.is_some() {
            return;
        }
        let room = 80usize.saturating_sub(self.market.query.chars().count());
        let added: String = text.chars().filter(|c| !c.is_control()).take(room).collect();
        if !added.is_empty() {
            self.market.query.push_str(&added);
            self.typed(cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<std::ops::Range<usize>>,
        text: &str,
        _: Option<std::ops::Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _: std::ops::Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
