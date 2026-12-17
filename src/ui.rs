use crate::{
    clips::{self, Clip},
    engine::{Engine, Preview},
    hotkeys::{Hotkeys, Shortcut},
    icons::{Glyph, icon},
    lang::t,
    market::{self, Sound, Source},
    routing::{Devices, Settings, WindowsCables},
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
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Board,
    Voice,
    Market,
}

/// The marketplace page: browse, preview and add sounds.
struct Market {
    source: Source,
    query: String,
    sounds: Vec<Sound>,
    page: usize,
    loading: bool,
    more: bool,
    error: Option<String>,
    request: usize,
    edit: usize,
    /// The sound being loaded or played, and its player once it runs.
    preview: Option<(String, Option<Preview>)>,
    saving: Vec<String>,
    scroll: ScrollHandle,
}

impl Default for Market {
    fn default() -> Self {
        Self {
            source: Source::Uwupad,
            query: String::new(),
            sounds: vec![],
            page: 0,
            loading: false,
            more: false,
            error: None,
            request: 0,
            edit: 0,
            preview: None,
            saving: vec![],
            scroll: ScrollHandle::new(),
        }
    }
}

struct Drag {
    gain: Gain,
    start: f32,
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

#[derive(Clone, Copy, PartialEq)]
enum ClipAction {
    Options,
    Record,
    Remove,
    Delete,
}

pub struct Studio {
    update: Option<crate::update::Update>,
    editor: Option<(usize, ClipAction)>,
    hotkeys: Hotkeys,
    bindings: std::collections::HashMap<usize, Shortcut>,
    focus: FocusHandle,
    settings: Settings,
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
    setup_needed: bool,
    setting_up: bool,
    visible: bool,
    tab: Tab,
    market: Market,
}

impl Studio {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut message = None;
        let profile = Settings::load();
        let profile_readable = profile.is_ok();
        let mut settings = profile.unwrap_or_else(|_| {
            message = Some(t("Einstellungen unlesbar. Geräte prüfen.", "Settings unreadable. Check the devices.").into());
            Settings::default()
        });
        crate::lang::set_english(settings.english.unwrap_or_else(crate::lang::system_english));
        let devices = Devices::scan(&WindowsCables).unwrap_or_else(|e| {
            message = Some(e.to_string());
            Devices::default()
        });
        devices.suggest(&mut settings);
        let mut pads: Vec<_> = settings
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| Pad::from_file(i + 1, f))
            .collect();
        for (names, clip) in clips::cues() {
            pads.push(Pad {
                id: pads.len() + 1,
                name: names.0.into(),
                names: Some(names),
                file: None,
                pcm: Some(clip),
            });
        }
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
                    if let Some((id, ClipAction::Record)) = s.editor {
                        s.bind(id, Some(key));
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
            update: None,
            hotkeys,
            bindings: Default::default(),
            editor: None,
            focus,
            settings,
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
            setup_needed: false,
            setting_up: false,
            visible: window.is_visible(),
            tab: Tab::Board,
            market: Market::default(),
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
        if studio.settings.auto_paused {
            studio.auto.manual(false);
        }
        if studio.settings.manual_live || studio.settings.monitor {
            studio.restore(cx);
        }
        if crate::update::installed() {
            if std::env::var_os("FONO_UPDATE_FAILED").is_some() {
                studio.message = Some(t("Update fehlgeschlagen. Bitte erneut versuchen.", "Update failed. Please try again.").into());
            }
            cx.spawn(async move |this, cx| {
                loop {
                    let result = cx.background_spawn(async { crate::update::check() }).await;
                    if this.update(cx, |studio, cx| {
                        if let Ok(update) = result {
                            studio.update = update;
                            cx.notify();
                        }
                    }).is_err() { break; }
                    cx.background_executor().timer(Duration::from_secs(12 * 60 * 60)).await;
                }
            }).detach();
        }
        studio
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
        if !self.needs_retry() {
            return;
        }
        // USB and Bluetooth can become available a few seconds after logon.
        // Never substitute another device or override a subsequent user stop.
        cx.spawn(async move |this, cx| {
            for delay in [2, 4, 8, 16] {
                cx.background_executor()
                    .timer(Duration::from_secs(delay))
                    .await;
                let retry = this.update(cx, |s, cx| {
                    if !s.needs_retry() {
                        return false;
                    }
                    if s.live() {
                        s.refresh();
                        s.monitor = true;
                        s.apply_monitor();
                    } else {
                        s.monitor = s.settings.monitor;
                        s.start(s.settings.manual_live, cx);
                    }
                    cx.notify();
                    s.needs_retry()
                });
                if !matches!(retry, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn needs_retry(&self) -> bool {
        (self.settings.manual_live && !self.live() && !self.setup_needed)
            || (self.settings.monitor && !self.monitor)
    }

    fn watch_discord(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(pair) = this.update(cx, |s, _| {
                    s.settings.route.clone().filter(|_| {
                        !s.settings.direct && s.settings.auto_discord && !s.settings.manual_live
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
        let mut live = self.live();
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
                if direct {
                    live = true;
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
                self.settings.manual_live = live;
                self.settings.auto_paused = false;
                self.auto = Default::default();
                self.start(live, cx);
                self.save();
                cx.notify();
                return;
            }
        }
        if !live && !self.monitor {
            self.stop();
        } else if which == Choice::Phones {
            self.apply_monitor();
        } else if which == Choice::Mic || live {
            self.start(live, cx);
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
                    tick = if studio.visible || engine.previewing_clip() {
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
                    studio.meter = peak.max(studio.meter - 0.09);
                    let busy = engine.controls.busy();
                    let connecting = engine.connecting();
                    if engine.failed() {
                        studio.stop();
                        studio.auto.manual(false);
                        studio.monitor = false;
                        studio.message = Some(
                            t("Gerät getrennt. Bitte Geräte aktualisieren und neu starten.", "Device disconnected. Refresh the devices and start again.").into(),
                        );
                    } else if engine.effect_missing() {
                        studio.start(false, cx);
                        studio.setup_needed = true;
                        studio.message = Some(t("Kein Mikrofoneffekt. Equalizer APO prüfen.", "No microphone effect. Check Equalizer APO.").into());
                        cx.notify();
                        return false;
                    } else if engine.monitor_failed() {
                        studio.monitor = false;
                        if studio.live() {
                            studio.apply_monitor();
                        } else {
                            studio.stop();
                        }
                        studio.message = Some(t("Kopfhörer getrennt.", "Headphones disconnected.").into());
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

    fn adjust(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        let factor = ((x - drag.start) / drag.width).clamp(0., 1.);
        let voice = &mut self.settings.voice;
        let (level, max) = match drag.gain {
            Gain::Mic => (&mut self.settings.mic_gain, crate::bus::MAX_GAIN as f32),
            Gain::Monitor => (&mut self.settings.monitor_gain, 100.),
            Gain::Board => (&mut self.settings.clip_gain, 100.),
            Gain::Denoise => (&mut voice.denoise_level, 100.),
            Gain::Gate => (&mut voice.gate_level, crate::voice::GATE_RANGE as f32),
            Gain::Compress => (&mut voice.compress_level, 100.),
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

    fn toggle_effect(&mut self, flip: fn(&mut crate::routing::Voice), cx: &mut Context<Self>) {
        flip(&mut self.settings.voice);
        self.apply_levels();
        self.save();
        cx.notify();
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
            self.market
                .query
                .extend(text.chars().filter(|c| !c.is_control()).take(80));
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
                    self.scroll.scroll_to_item(index / 3);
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
        if self.market.sounds.is_empty() && !self.market.loading {
            self.search(true, cx);
        }
        cx.notify();
    }

    fn set_source(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.market.source != source {
            self.market.source = source;
            self.search(true, cx);
        }
    }

    /// Loads the first page again (`reset`) or the next one.
    fn search(&mut self, reset: bool, cx: &mut Context<Self>) {
        let m = &mut self.market;
        if reset {
            m.page = 0;
            m.sounds.clear();
            m.scroll.set_offset(point(px(0.), px(0.)));
        } else {
            m.page += 1;
        }
        m.loading = true;
        m.error = None;
        m.request += 1;
        let (request, source, query, page) = (m.request, m.source, m.query.clone(), m.page);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { market::browse(source, &query, page) })
                .await;
            this.update(cx, |s, cx| {
                let m = &mut s.market;
                if m.request != request {
                    return;
                }
                m.loading = false;
                match result {
                    Ok(list) => {
                        m.more = list.len() >= market::PAGE;
                        for sound in list {
                            if !m.sounds.iter().any(|x| x.audio == sound.audio) {
                                m.sounds.push(sound);
                            }
                        }
                    }
                    Err(e) => {
                        m.more = false;
                        m.error = Some(e.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Searches shortly after the last key press.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.market.edit += 1;
        let edit = self.market.edit;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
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
                    .timer(Duration::from_millis(100))
                    .await;
                let Ok(going) = this.update(cx, |s, cx| match &s.market.preview {
                    Some((a, Some(p))) if *a == audio => {
                        if p.finished() {
                            s.market.preview = None;
                            cx.notify();
                            false
                        } else {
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
        let Some(path) = pad.file.as_ref() else { return };
        if delete {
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
        self.settings.files.retain(|f| f != path);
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

    fn playing(&self, id: usize) -> bool {
        self.engine.as_ref().is_some_and(|e| e.controls.playing(id))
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
                engine.controls.play(id, clip);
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
        if let Some((id, action)) = self.editor {
            if event.is_held { return; }
            if key == "escape" {
                self.editor = (action != ClipAction::Options).then_some((id, ClipAction::Options));
                self.message = None;
            } else if action == ClipAction::Record {
                if let Some(key) = Shortcut::parse(key, modifiers) {
                    self.bind(id, Some(key));
                } else {
                    self.message = Some(t("Ungültiges Kürzel. Probiere z. B. F8.", "Invalid shortcut. Try F8.").into());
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
                    self.market.edit += 1;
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
    use super::Pad;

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
        if self.tab != Tab::Market || self.menu.is_some() {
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
