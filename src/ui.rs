use crate::{
    autostart,
    checks::{self, Effect, Report},
    avatar::Icon,
    clips::{self, Clip},
    control::Command as ControlCommand,
    edit::{self, Caret},
    engine::{Engine, Preview},
    film::Film,
    hotkeys::{Hotkeys, Shortcut},
    icons::{Glyph, SYMBOLS, app_icon, icon},
    lang::t,
    market::{self, Sound, Source},
    routing::{DEFAULT_OUTPUT, Devices, Dropout, Group, Origin, Playback, Route, Settings, WindowsCables},
    taskbar::{self, Taskbar},
    theme::*,
    tray::{self, Tray},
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

/// A clip that is playing. Dropping it ends the playback.
struct Showing {
    film: Film,
    shape: f32,
    picture: Option<Arc<RenderImage>>,
    _play: Task<()>,
}

/// A page of the settings.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Mic,
    Phones,
    Mix,
    Sounds,
    Profiles,
    Look,
    General,
    Help,
    About,
}

impl Page {
    fn title(self) -> (Glyph, &'static str) {
        match self {
            Self::Mic => (Glyph::Mic, t("Mikrofon", "Microphone")),
            Self::Phones => (Glyph::Headphones, t("Kopfhörer", "Headphones")),
            Self::Mix => (Glyph::Cable, t("Mix-Ausgang", "Mix output")),
            Self::Sounds => (Glyph::Board, "Soundboard"),
            Self::Profiles => (Glyph::Profile, t("Profile", "Profiles")),
            Self::Look => (Glyph::Palette, t("Farben", "Colours")),
            Self::General => (Glyph::Sliders, t("Allgemein", "General")),
            Self::Help => (Glyph::Help, t("Hilfe", "Help")),
            Self::About => (Glyph::Info, t("Über Fono", "About Fono")),
        }
    }
}

/// Where the mix goes.
#[derive(Clone)]
enum Way {
    /// Straight into a microphone: the given one or the one already chosen.
    Direct(Option<String>),
    Route(Route),
}

#[derive(Clone, Copy, Debug, PartialEq)]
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
    Bass,
    Mid,
    Treble,
    Distortion,
    Radio,
    Metal,
    /// Accent colour of the window.
    Hue,
}

impl Gain {
    /// Where a typed number belongs between 0 and 1. Units are optional.
    fn read(self, text: &str) -> Option<f32> {
        use crate::voice::{GATE_FLOOR, GATE_RANGE, PITCH_MAX, TONE_RANGE};
        let number: String = text.trim().replace(',', ".").chars()
            .take_while(|c| c.is_ascii_digit() || "+-.".contains(*c)).collect();
        let value: f32 = number.parse().ok()?;
        let both = |range: i32| (value + range as f32) / (2 * range) as f32;
        Some(match self {
            Self::Pitch => both(PITCH_MAX),
            Self::Bass | Self::Mid | Self::Treble => both(TONE_RANGE),
            Self::Gate => (value - GATE_FLOOR as f32) / GATE_RANGE as f32,
            Self::Mic => value / crate::bus::MAX_GAIN as f32,
            Self::Hue => value / 359.,
            _ => value / 100.,
        }.clamp(0., 1.))
    }

    /// Levels that go down as well as up, with their range on both sides.
    fn signed(self, voice: &mut crate::routing::Voice) -> Option<(&mut i32, i32)> {
        use crate::voice::{PITCH_MAX, TONE_RANGE};
        Some(match self {
            Self::Pitch => (&mut voice.pitch, PITCH_MAX),
            Self::Bass => (&mut voice.bass, TONE_RANGE),
            Self::Mid => (&mut voice.mid, TONE_RANGE),
            Self::Treble => (&mut voice.treble, TONE_RANGE),
            _ => return None,
        })
    }
}

/// A ready-made voice. It sets the sound and leaves the reverb alone.
#[derive(Clone, Copy, PartialEq)]
enum Preset {
    Natural,
    Deep,
    High,
    Robot,
    Radio,
    Monster,
}

impl Preset {
    fn apply(self, v: &mut crate::routing::Voice) {
        (v.pitch, v.bass, v.mid, v.treble) = (0, 0, 0, 0);
        (v.distortion, v.radio, v.metal) = (false, false, false);
        let clean = matches!(self, Self::Deep | Self::High);
        (v.denoise, v.gate) = (clean, clean);
        v.compress = self != Self::Natural;
        match self {
            Self::Natural => v.echo = false,
            Self::Deep => v.pitch = -5,
            Self::High => v.pitch = 5,
            Self::Robot => {
                v.pitch = 7;
                (v.metal, v.metal_level) = (true, 40);
            }
            Self::Radio => {
                (v.radio, v.radio_level) = (true, 85);
                (v.distortion, v.distortion_level) = (true, 25);
            }
            Self::Monster => {
                (v.pitch, v.bass, v.treble) = (-9, 6, -3);
                (v.distortion, v.distortion_level) = (true, 45);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Board,
    Voice,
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
    show_filters: bool,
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
    /// `first` keeps the ids apart from sounds of the last profile.
    fn load(settings: &Settings, first: usize) -> Vec<Self> {
        let mut pads: Vec<_> = settings
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| Pad::from_file(first + i, f))
            .collect();
        let mut next = first + pads.len();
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

    /// Every word of the search has to appear in the name.
    fn matches(&self, query: &str) -> bool {
        let name = search_words(self.title());
        search_words(query).split(' ').all(|word| name.contains(word))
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
    /// A level without a switch.
    Level(Gain),
    Profiles,
    Voice(usize),
}

/// A right-click menu at the pointer.
struct Popup {
    at: Point<Pixels>,
    target: Target,
}

#[derive(Clone, Copy, PartialEq)]
enum ClipAction {
    Record(Option<Shortcut>),
    Remove,
    Delete,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Welcome,
    Headphones,
    Microphone,
    Discord,
    Ready,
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
    panel: Option<Step>,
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
    /// The open settings page.
    menu: Option<Page>,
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
    /// Filters the soundboard by name.
    board_query: String,
    /// The soundboard search takes the keys. Otherwise 1 to 9 play sounds.
    searching: bool,
    /// Finds a setting by name, and whether this search takes the keys.
    settings_query: String,
    settings_searching: bool,
    /// What is being renamed, with the text typed so far.
    naming: Option<(Named, String)>,
    /// Caret of the field it was last used in. Another field starts at its end.
    caret: (Option<Field>, Caret),
    /// The pointer is selecting text.
    selecting: bool,
    /// How far a long text is scrolled in its field.
    text_shift: Rc<Cell<f32>>,
    /// What waits for a second click to be removed.
    dropping: Option<Named>,
    /// What is set up for Discord. None until the first look.
    report: Option<Report>,
    /// The user asked for a check, so the button shows it.
    checking: bool,
    /// The clip that shows how a step works.
    film: Option<Showing>,
    /// What Windows starts at sign-in, as of opening the settings.
    autostart: autostart::State,
    tray: Option<Tray>,
    taskbar: Option<Taskbar>,
}

/// Where a setting can be found.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Page(Page),
    Voice,
}

#[derive(Debug)]
struct Setting {
    place: Place,
    name: &'static str,
    /// Other words people may try, in both languages.
    words: &'static str,
}

/// Everything the search in the settings knows, in the order of the pages.
fn all_settings() -> Vec<Setting> {
    let s = |place, name, words| Setting { place, name, words };
    let (mic, phones, mix, sounds) = (Place::Page(Page::Mic), Place::Page(Page::Phones), Place::Page(Page::Mix), Place::Page(Page::Sounds));
    let help = Place::Page(Page::Help);
    let (profiles, look, general, about) =
        (Place::Page(Page::Profiles), Place::Page(Page::Look), Place::Page(Page::General), Place::Page(Page::About));
    vec![
        s(mic, t("Mikrofon wählen", "Choose microphone"), "gerät device eingang input aufnahme headset webcam"),
        s(mic, t("Mikrofon-Lautstärke", "Microphone volume"), "pegel level gain lauter leiser louder"),
        s(mic, t("Mikrofon stumm", "Mute microphone"), "stummschalten mute aus off"),
        s(phones, t("Kopfhörer wählen", "Choose headphones"), "gerät device ausgang output lautsprecher speaker headset standard default windows"),
        s(phones, t("Eigene Stimme hören", "Hear your own voice"), "mithören monitor"),
        s(phones, t("Mithör-Lautstärke", "Monitor volume"), "pegel level kopfhörer headphones"),
        s(phones, t("Testton abspielen", "Play a test sound"), "ping test"),
        s(mix, t("Mix-Ausgang wählen", "Choose mix output"), "discord kabel cable vb-cable vac weg route ausgang output"),
        s(mix, t("Discord-Automatik", "Discord auto"), "auto automatisch mix starten start"),
        s(mix, t("Direkt ins Mikrofon", "Straight into the mic"), "equalizer apo direct discord"),
        s(sounds, t("Abspielverhalten", "Playback behavior"), "stoppen überlagern klick overlay stop replace"),
        s(sounds, t("Lautstärke aller Clips", "Volume of all clips"), "pegel level sounds soundboard"),
        s(sounds, t("Lautstärke einzelner Sounds", "Volume of single sounds"), "pegel level clip"),
        s(profiles, t("Profile verwalten", "Manage profiles"), "neu new anlegen create umbenennen rename löschen delete kopieren copy icon bild picture"),
        s(look, t("Farbthema", "Colour theme"), "dunkel dark hell light schwarz black aussehen look design color"),
        s(look, t("Akzentfarbe", "Accent colour"), "hex code farbton hue color eigene farbe"),
        s(general, t("Sprache", "Language"), "deutsch german englisch english"),
        s(general, t("Bei der Anmeldung starten", "Start when I sign in"), "autostart windows startup hochfahren boot"),
        s(general, t("Beim Schließen weiterlaufen", "Keep running when closed"), "hintergrund background tray beenden quit fenster window"),
        s(help, t("Einrichtung neu starten", "Run the setup again"), "assistent wizard guide onboarding test"),
        s(help, t("Discord hört mich nicht", "Discord cannot hear me"), "problem fehler kein ton no sound"),
        s(help, t("Einrichtung prüfen", "Check the setup"), "installiert installed equalizer apo kabel cable vb-cable treiber driver"),
        s(help, t("Tastenkürzel in Fono", "Shortcuts in Fono"), "tasten keys keyboard strg ctrl"),
        s(about, t("Nach Updates suchen", "Check for updates"), "version neu new installieren install"),
        s(about, "GitHub", "quellcode source code fehler melden bug report projekt project"),
        s(Place::Voice, t("Eigene Stimmen und Voreinstellungen", "Own voices and presets"), "speichern save roboter robot funk radio monster tief hoch deep high preset"),
        s(Place::Voice, "Pitch", "tonhöhe tiefer höher deeper higher"),
        s(Place::Voice, t("Bass, Mitten und Höhen", "Bass, mid and treble"), "equalizer eq klang tone"),
        s(Place::Voice, t("Verzerrung", "Distortion"), "effekt effect übersteuert overdrive"),
        s(Place::Voice, t("Funkgerät und Metallisch", "Radio and metallic"), "effekt effect walkie talkie roboter robot"),
        s(Place::Voice, t("Hall und Echo", "Reverb and echo"), "effekt effect raum room"),
        s(Place::Voice, t("Rauschen und Gate", "Noise and gate"), "rauschunterdrückung suppression lüfter fan denoise"),
        s(Place::Voice, t("Kompressor und Brummfilter", "Compressor and hum filter"), "leise laut quiet loud"),
    ]
}

/// Settings whose name, page or other words contain every searched word.
fn find_settings(query: &str) -> Vec<Setting> {
    let query = search_words(query);
    if query.is_empty() {
        return vec![];
    }
    let mut found: Vec<_> = all_settings().into_iter().filter(|setting| {
        let page = match setting.place {
            Place::Page(page) => page.title().1,
            Place::Voice => "stimme voice",
        };
        let text = search_words(&format!("{} {} {page}", setting.name, setting.words));
        query.split(' ').all(|word| text.contains(word))
    }).collect();
    // A hit in the name comes before one in the other words.
    found.sort_by_key(|setting| !search_words(setting.name).contains(&query));
    found
}

/// The text field that takes the keys.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Name(Named),
    Settings,
    Board,
    Market,
}

/// So the menu in the title bar always fits the window.
const MAX_PROFILES: usize = 10;
const MAX_VOICES: usize = 12;
const NAME_LENGTH: usize = 24;

/// What the user can type a short text for.
#[derive(Clone, Copy, PartialEq)]
enum Named {
    Profile(usize),
    Voice(usize),
    /// The accent colour, typed as a code.
    Hex,
    /// A level, typed as a number. `true` on the desk, where some show up too.
    Level(Gain, bool),
}

fn native(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(windows::Win32::Foundation::HWND(handle.hwnd.get() as _)),
        _ => None,
    }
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
        set_look(settings.look);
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
        let pads = Pad::load(&settings, 1);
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
        Self::watch_setup(cx);
        Self::watch_default(cx);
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
        let (tray, events) = Tray::start();
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this.update_in(cx, |_, window, cx| match event {
                    tray::Event::Open => {
                        if let Some(hwnd) = native(window) {
                            tray::show(hwnd);
                        }
                        window.activate_window();
                    }
                    tray::Event::Quit => cx.quit(),
                }).is_err() { break; }
            }
        }).detach();
        cx.on_app_quit(|s, _| {
            s.tray.take();
            async {}
        }).detach();
        let studio = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            studio.update(cx, |s, cx| s.close_window(window, cx)).unwrap_or(true)
        });
        let mut studio = Self {
            panel: settings.show_guide.then_some(Step::Welcome),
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
            board_query: String::new(),
            searching: false,
            settings_query: String::new(),
            settings_searching: false,
            naming: None,
            caret: Default::default(),
            selecting: false,
            text_shift: Default::default(),
            dropping: None,
            report: None,
            checking: false,
            film: None,
            autostart: autostart::state(),
            tray,
            taskbar: None,
        };
        studio.bind_saved();
        // Development aid: open a panel at start, e.g. FONO_PANEL=filters.
        #[cfg(debug_assertions)]
        if let Ok(name) = std::env::var("FONO_PANEL") {
            studio.panel = match name.as_str() {
                "guide" => Some(Step::Welcome),
                "guide-phones" => Some(Step::Headphones),
                "guide-mic" => Some(Step::Microphone),
                "discord" => Some(Step::Discord),
                "ready" => Some(Step::Ready),
                _ => studio.panel,
            };
            match name.as_str() {
                "mic" => studio.menu = Some(Page::Mic),
                "phones" => studio.menu = Some(Page::Phones),
                "route" => studio.menu = Some(Page::Mix),
                "playback" => studio.menu = Some(Page::Sounds),
                "profiles" => studio.menu = Some(Page::Profiles),
                "voice" => studio.tab = Tab::Voice,
                "help" => studio.menu = Some(Page::Help),
                "filters" => {
                    studio.tab = Tab::Market;
                    studio.market.show_filters = true;
                }
                "record" => studio.editor = studio.pads.first().map(|pad| (pad.id, ClipAction::Record(None))),
                "switch" => studio.popup = Some(Popup { at: point(px(700.), px(HEADER)), target: Target::Profiles }),
                "look" => studio.menu = Some(Page::Look),
                "general" => studio.menu = Some(Page::General),
                "info" => studio.menu = Some(Page::About),
                "clip" => studio.editor = studio.pads.first().map(|pad| (pad.id, ClipAction::Remove)),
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
        if let Some((bar, events)) = native(window).and_then(Taskbar::new) {
            studio.taskbar = Some(bar);
            studio.update_taskbar();
            // A minimized window can still change through Discord or Stream Deck.
            cx.observe_self(|s, _| s.update_taskbar()).detach();
            cx.spawn(async move |this, cx| {
                while let Ok(event) = events.recv().await {
                    if this.update(cx, |s, cx| s.taskbar_event(event, cx)).is_err() {
                        break;
                    }
                }
            }).detach();
        }
        studio
    }

    fn taskbar_event(&mut self, event: taskbar::Event, cx: &mut Context<Self>) {
        use taskbar::Event;
        match event {
            Event::Mute => self.set_mute(!self.muted),
            Event::Monitor => self.set_monitor(!self.monitor && !self.waiting.monitor, cx),
            Event::Mix => self.set_mix(!self.live() && !self.waiting.mix, cx),
            Event::StopClips => self.stop_clips(),
            Event::Created | Event::Appearance => {
                if let Some(bar) = &mut self.taskbar {
                    bar.refresh(event);
                }
                self.update_taskbar();
                return;
            }
        }
        cx.notify();
    }

    fn update_taskbar(&mut self) {
        let mix = self.live() || self.waiting.mix;
        if let Some(bar) = &mut self.taskbar {
            bar.update(self.muted, self.monitor || self.waiting.monitor, mix);
        }
    }

    /// Whether closing the window ends Fono. Otherwise it only hides.
    fn close_window(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        // Without the icon, nothing would show that Fono is still running.
        let (true, Some(tray), Some(hwnd)) = (self.settings.background, &self.tray, native(window)) else {
            return true;
        };
        let first = !self.settings.background_noted;
        if first {
            tray.notify();
        }
        tray::hide(hwnd);
        // Tests and previews belong to the window. Open menus would hold back
        // shortcuts, Discord auto and reconnecting. The first-run guide stays.
        self.stop_test();
        self.market.preview = None;
        self.finish_naming(true);
        self.menu = None;
        self.editor = None;
        self.popup = None;
        if !self.settings.show_guide {
            self.close_panel();
        }
        if first {
            self.settings.background_noted = true;
            self.save();
        }
        cx.notify();
        false
    }

    fn set_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        self.message = autostart::set(on).err().map(|_| t("Autostart konnte nicht geändert werden.",
            "Could not change what starts at sign-in.").into());
        self.autostart = autostart::state();
        cx.notify();
    }

    fn set_background(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.background = on;
        self.save();
        cx.notify();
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
        self.settings.auto_paused = self.follows_discord() && self.auto.paused();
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
        self.panel.is_some()
    }

    fn go_to(&mut self, step: Step, cx: &mut Context<Self>) {
        self.stop_test();
        self.finish_naming(true);
        self.message = None;
        if step == Step::Discord {
            // A cable may have been installed a moment ago.
            self.refresh();
        }
        self.panel = Some(step);
        if step == Step::Discord {
            self.check_setup(cx);
        }
        cx.notify();
    }

    fn next_step(&mut self, cx: &mut Context<Self>) {
        let next = match self.panel {
            Some(Step::Welcome) => Step::Headphones,
            Some(Step::Headphones) => Step::Microphone,
            Some(Step::Microphone) => Step::Discord,
            Some(Step::Discord) => Step::Ready,
            _ => {
                self.close_panel();
                self.tab = Tab::Board;
                cx.notify();
                return;
            }
        };
        self.go_to(next, cx);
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

    fn toggle_film(&mut self, film: Film, cx: &mut Context<Self>) {
        let again = self.film.as_ref().is_some_and(|f| f.film == film);
        self.stop_film(cx);
        if again {
            return;
        }
        let Some(mut reel) = film.open(crate::lang::english()) else { return };
        let shape = reel.shape();
        let play = cx.spawn(async move |this, cx| {
            loop {
                let (next, back) = cx.background_spawn(async move { (reel.next(), reel) }).await;
                reel = back;
                let Some((picture, stay)) = next else { break };
                let picture = Arc::new(RenderImage::new(vec![image::Frame::new(picture)]));
                let shown = this.update(cx, |s, cx| {
                    // Without a viewer the clip ends instead of using the processor.
                    if !s.shows_steps() {
                        s.stop_film(cx);
                        return false;
                    }
                    if let Some(old) = s.film.as_mut().and_then(|f| f.picture.replace(picture)) {
                        cx.drop_image(old, None);
                    }
                    cx.notify();
                    true
                });
                if !shown.unwrap_or(false) {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(stay)).await;
            }
        });
        self.film = Some(Showing { film, shape, picture: None, _play: play });
        cx.notify();
    }

    fn stop_film(&mut self, cx: &mut Context<Self>) {
        if let Some(old) = self.film.take() {
            if let Some(picture) = old.picture {
                cx.drop_image(picture, None);
            }
            cx.notify();
        }
    }

    /// The steps for Discord are on screen.
    fn shows_steps(&self) -> bool {
        self.visible && match self.menu {
            Some(page) => page == Page::Help,
            None => self.panel == Some(Step::Discord),
        }
    }

    /// Looks again every other second, but only while someone sees the result.
    fn watch_setup(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(shown) = this.update(cx, |s, _| s.shows_steps()) else { break };
                if shown && Self::look(&this, cx).await.is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        }).detach();
    }

    /// Notices when Windows changes its default output.
    fn watch_default(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let Ok(known) = this.update(cx, |s, _| s.devices.default_output.clone()) else { break };
                let devices = cx.background_spawn(async move {
                    (crate::routing::default_output() != known)
                        .then(|| Devices::scan(&WindowsCables).ok())
                        .flatten()
                }).await;
                if this.update(cx, |s, cx| s.follow_default(devices, cx)).is_err() {
                    break;
                }
            }
        }).detach();
    }

    /// Moves what plays on the headphones along with the Windows default.
    fn follow_default(&mut self, devices: Option<Devices>, cx: &mut Context<Self>) {
        if let Some(devices) = devices {
            self.devices = devices;
            self.devices.suggest(&mut self.settings);
            cx.notify();
        }
        if self.settings.phones != DEFAULT_OUTPUT {
            return;
        }
        let phones = self.devices.headphones(&self.settings).map(|d| d.id.as_str());
        let moved = self.engine.as_ref().and_then(Engine::heard).is_some_and(|heard| phones != Some(heard));
        // The mix may already play on the new output. Starting again reports that.
        let clash = self.live() && self.devices.validate(&self.settings).is_err();
        if moved || clash {
            self.reopen(clash, cx);
            cx.notify();
        }
    }

    async fn look(this: &WeakEntity<Self>, cx: &mut AsyncApp) -> anyhow::Result<()> {
        let target = |s: &Self| {
            let input = if s.settings.direct {
                Some(s.settings.mic.clone())
            } else {
                s.settings.route.as_ref().map(|pair| pair.capture.clone()).filter(|id| !id.is_empty())
            };
            (s.settings.mic.clone(), input)
        };
        let asked = this.update(cx, |s, _| target(s))?;
        let (mic, input) = asked.clone();
        let (report, devices) = cx.background_spawn(async move {
            (checks::run(&mic, input.as_deref()), Devices::scan(&WindowsCables))
        }).await;
        this.update(cx, |s, cx| {
            // A new cable shows up without a click. Lists that did not change stay as they are.
            if let Ok(devices) = devices
                && devices.routes.iter().map(Route::pair).ne(s.devices.routes.iter().map(Route::pair))
            {
                s.devices = devices;
                s.devices.suggest(&mut s.settings);
                cx.notify();
            }
            if target(s) == asked && s.report.as_ref() != Some(&report) {
                s.report = Some(report);
                cx.notify();
            }
        })
    }

    /// The button. The result may come at once, so the sign of life stays a moment.
    fn check_setup(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let pause = cx.background_executor().timer(Duration::from_millis(500));
            Self::look(&this, cx).await.ok();
            pause.await;
            this.update(cx, |s, cx| {
                s.checking = false;
                cx.notify();
            }).ok();
        }).detach();
    }

    fn watch_discord(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(pair) = this.update(cx, |s, _| {
                    s.settings.route.clone().filter(|_| {
                        s.follows_discord()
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
                        // Windows blocks scripts by default, also on a fresh install.
                        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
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
                    if status == Some(0) && s.guiding() {
                        // The setup only prepares. The mix starts later.
                        s.message = None;
                        s.setup_needed = false;
                        s.check_setup(cx);
                    } else if status == Some(0) {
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
                                Some(15) => t("Equalizer APO hat eigene Filter. Ergänze in config.txt die Zeile „Include: Fono-Direct.txt“.",
                                    "Equalizer APO has its own filters. Add the line “Include: Fono-Direct.txt” to config.txt."),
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
        self.settings.keep_profile();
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

    fn open_settings(&mut self, page: Page, cx: &mut Context<Self>) {
        self.stop_test();
        self.finish_naming(true);
        self.dropping = None;
        self.market.preview = None;
        self.message = None;
        self.autostart = autostart::state();
        self.clear_settings_search();
        self.menu = Some(page);
        if page == Page::Help {
            self.check_setup(cx);
        }
        cx.notify();
    }

    fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.stop_test();
        self.finish_naming(true);
        self.dropping = None;
        self.message = None;
        self.menu = None;
        cx.notify();
    }

    /// The sounds on screen, in the order of their numbers.
    fn shown_pads(&self) -> Vec<&Pad> {
        self.pads.iter().filter(|pad| pad.matches(&self.board_query)).collect()
    }

    fn clear_settings_search(&mut self) {
        self.settings_query.clear();
        self.settings_searching = false;
    }

    /// Opens the place where a found setting lives.
    fn open_place(&mut self, place: Place, cx: &mut Context<Self>) {
        match place {
            Place::Page(page) => self.open_settings(page, cx),
            Place::Voice => {
                self.clear_settings_search();
                self.close_settings(cx);
                self.close_panel();
                self.tab = Tab::Voice;
            }
        }
        cx.notify();
    }

    fn clear_search(&mut self) {
        self.board_query.clear();
        self.searching = false;
    }

    /// Registers the shortcuts of the profile in use.
    fn bind_saved(&mut self) {
        for pad in &self.pads {
            if let Some(&key) = self.settings.shortcuts.get(&pad.identity()) {
                if self.hotkeys.set(key, true) {
                    self.bindings.insert(pad.id, key);
                } else {
                    self.message = Some(format!("{} · {}", pad.title(),
                        t("Kürzel ist belegt oder ungültig.", "Shortcut unavailable or invalid.")));
                }
            }
        }
    }

    /// Changes sounds, shortcuts and voice. The mix keeps running.
    fn switch_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.settings.profile || index >= self.settings.profiles.len() {
            return;
        }
        // Files still being read would land in the wrong profile.
        if self.importing || !self.market.saving.is_empty() {
            self.message = Some(t("Bitte warte, bis der Vorgang fertig ist.", "Wait for the current task to finish.").into());
            cx.notify();
            return;
        }
        self.stop_test();
        self.stop_clips();
        self.message = None;
        self.drag = None;
        self.editor = None;
        self.dropping = None;
        self.voice_before_preset = None;
        for (_, key) in self.bindings.drain() {
            self.hotkeys.set(key, false);
        }
        let before = (self.settings.mic.clone(), self.settings.phones.clone());
        self.settings.use_profile(index);
        set_look(self.settings.look);
        self.follow_devices(before, cx);
        let old = std::mem::replace(&mut self.pads, Pad::load(&self.settings, self.next_id));
        self.next_id += self.pads.len();
        // Sounds in both profiles need not be read again.
        for pad in self.pads.iter_mut().filter(|pad| pad.file.is_some()) {
            pad.pcm = old.iter().find(|o| o.file == pad.file).and_then(|o| o.pcm.clone());
        }
        self.clear_search();
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.bind_saved();
        self.apply_levels();
        self.save();
        cx.notify();
    }

    fn cycle_profile(&mut self, back: bool, cx: &mut Context<Self>) {
        let count = self.settings.profiles.len();
        self.switch_profile((self.settings.profile + if back { count - 1 } else { 1 }) % count, cx);
    }

    /// Adds a profile, fresh or as a copy, changes to it and asks for its name.
    fn add_profile(&mut self, copy: Option<usize>, cx: &mut Context<Self>) {
        self.finish_naming(true);
        let count = self.settings.profiles.len();
        if count >= MAX_PROFILES {
            return;
        }
        self.settings.keep_profile();
        let mut profile = copy.and_then(|i| self.settings.profiles.get(i)).cloned().unwrap_or_default();
        if copy.is_none() {
            // Told apart at a glance, even before anyone picks an icon.
            let used = |name: &str| self.settings.profiles.iter()
                .any(|p| matches!(&p.icon, Icon::Symbol(s) if s == name));
            if let Some((name, _)) = SYMBOLS.iter().skip(1).find(|(name, _)| !used(name)) {
                profile.icon = Icon::Symbol((*name).into());
            }
        }
        profile.name = (count + 1..)
            .map(|n| format!("{} {n}", t("Profil", "Profile")))
            .find(|name| self.settings.profiles.iter().all(|p| p.name != *name))
            .unwrap_or_default();
        self.settings.profiles.push(profile);
        self.switch_profile(count, cx);
        if self.settings.profile != count {
            // The change had to wait. Do not leave an unexpected profile behind.
            self.settings.drop_profile(count);
            return;
        }
        let message = self.message.take();
        self.open_settings(Page::Profiles, cx);
        self.message = message;
        let name = self.settings.profiles[count].name.clone();
        self.start_typing(Named::Profile(count), name);
    }

    /// The first click asks, the second removes. One profile always stays.
    fn delete_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        self.finish_naming(true);
        let count = self.settings.profiles.len();
        if count < 2 || index >= count {
            return;
        }
        if self.dropping != Some(Named::Profile(index)) {
            self.dropping = Some(Named::Profile(index));
            cx.notify();
            return;
        }
        if index == self.settings.profile {
            self.switch_profile(if index == 0 { 1 } else { index - 1 }, cx);
        }
        if index != self.settings.profile {
            self.dropping = None;
            self.settings.drop_profile(index);
            self.save();
        }
        cx.notify();
    }

    fn named(&mut self, what: Named) -> Option<(&mut String, &mut Icon)> {
        match what {
            Named::Profile(i) => self.settings.profiles.get_mut(i).map(|p| (&mut p.name, &mut p.icon)),
            Named::Voice(i) => self.settings.voices.get_mut(i).map(|v| (&mut v.name, &mut v.icon)),
            Named::Hex | Named::Level(..) => None,
        }
    }

    fn set_icon(&mut self, what: Named, next: Icon, cx: &mut Context<Self>) {
        if let Some((_, icon)) = self.named(what) {
            *icon = next;
            self.save();
        }
        cx.notify();
    }

    /// Saves the current effects as a voice of its own and asks for its name.
    fn add_voice(&mut self, cx: &mut Context<Self>) {
        self.finish_naming(true);
        self.dropping = None;
        let count = self.settings.voices.len();
        if count >= MAX_VOICES {
            return;
        }
        let name = (count + 1..)
            .map(|n| format!("{} {n}", t("Stimme", "Voice")))
            .find(|name| self.settings.voices.iter().all(|v| v.name != *name))
            .unwrap_or_default();
        self.settings.voices.push(crate::routing::SavedVoice {
            name,
            icon: Icon::Symbol("star".into()),
            voice: self.settings.voice,
        });
        self.save();
        let name = self.settings.voices[count].name.clone();
        self.start_typing(Named::Voice(count), name);
        cx.notify();
    }

    fn use_voice(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(voice) = self.settings.voices.get(index).map(|saved| saved.voice) else { return };
        self.voice_before_preset.get_or_insert(self.settings.voice);
        self.settings.voice = voice;
        self.apply_levels();
        self.save();
        cx.notify();
    }

    fn delete_voice(&mut self, index: usize, cx: &mut Context<Self>) {
        self.dropping = None;
        if index < self.settings.voices.len() {
            self.settings.voices.remove(index);
            self.save();
        }
        cx.notify();
    }

    /// Asks for a picture for what is being edited.
    fn choose_picture(&mut self, what: Named, cx: &mut Context<Self>) {
        self.message = None;
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async {
                rfd::FileDialog::new()
                    .set_title(t("Bild auswählen", "Choose a picture"))
                    .add_filter(t("Bilder", "Pictures"), &crate::avatar::FORMATS)
                    .pick_file()
                    .map(|path| crate::avatar::import(&path))
            }).await;
            this.update(cx, |s, cx| {
                match result {
                    // The list may have changed while the dialog was open.
                    Some(Ok(icon)) if s.naming.as_ref().is_some_and(|(n, _)| *n == what) => {
                        s.set_icon(what, icon, cx);
                    }
                    Some(Err(_)) => s.message = Some(t("Bild konnte nicht gelesen werden. Nimm PNG, JPG oder WebP.",
                        "Could not read the picture. Use PNG, JPG or WebP.").into()),
                    _ => {}
                }
                cx.notify();
            }).ok();
        }).detach();
    }

    /// An empty name keeps the old one.
    fn finish_naming(&mut self, keep: bool) {
        if let Some((Named::Level(gain, _), typed)) = &self.naming {
            // Untouched, a rounded number must not replace the exact level.
            let value = gain.read(typed).filter(|_| keep && *typed != self.typed_level(*gain));
            let gain = *gain;
            self.naming = None;
            if let Some(value) = value {
                self.set_level(gain, value);
                self.save();
            }
            return;
        }
        if let Some((_, typed)) = self.naming.take_if(|(what, _)| *what == Named::Hex) {
            if !keep || typed.trim_start_matches('#').is_empty() {
                return;
            }
            if parse_hex(&typed) == Some(self.accent_code()) {
                return;
            }
            if let Some(color) = parse_hex(&typed) {
                self.settings.look.accent = Accent::Hex(color);
                set_look(self.settings.look);
                self.save();
            } else {
                self.message = Some(t("Kein gültiger Farbcode. Beispiel: #7FC4FF", "Not a colour code. Example: #7FC4FF").into());
            }
            return;
        }
        if let Some((what, typed)) = self.naming.take()
            && keep
            && !typed.trim().is_empty()
            && let Some((name, _)) = self.named(what)
        {
            *name = typed.trim().to_owned();
            self.save();
        }
    }

    /// The guide needs one device at a time and continues after the choice.
    fn leave_for_guide(&mut self) {
        if self.guiding() {
            self.menu = None;
        }
    }

    /// Chooses where the mix goes: into a microphone, a cable or a plain output.
    fn choose_way(&mut self, way: Way, cx: &mut Context<Self>) {
        self.leave_for_guide();
        self.report = None;
        self.message = None;
        // A new choice also replaces the device Fono is waiting for.
        let waiting = std::mem::take(&mut self.waiting);
        let mut live = self.live() || waiting.mix;
        self.monitor |= waiting.monitor;
        let guiding = self.guiding();
        let was_direct = self.settings.direct;
        let mut name = None;
        match way {
            Way::Direct(mic) => {
                if let Some(mic) = mic {
                    self.settings.mic = mic;
                }
                // The guide only picks the route. The mix starts later.
                live = !guiding;
                self.settings.direct = true;
            }
            Way::Route(route) => {
                let next = route.pair();
                if was_direct || (self.settings.route.as_ref() != Some(&next) && self.auto.active()) {
                    live = false;
                }
                if was_direct && next.is_cable() {
                    self.settings.auto_discord = true;
                    name = Some(route.name().to_owned());
                }
                self.settings.route = Some(next);
                self.settings.direct = false;
            }
        }
        self.settings.manual_live = live;
        self.settings.auto_paused = false;
        self.auto = Default::default();
        self.start(live, cx);
        self.keep_waiting(Dropout { mix: waiting.mix && live, ..waiting }, cx);
        if let Some(name) = name.filter(|_| !guiding && self.message.is_none()) {
            self.message = Some(format!("{} {name}",
                t("Der Mix startet, sobald Discord diesen Eingang nutzt:", "The mix starts once Discord uses this input:")));
        }
        self.save();
        cx.notify();
    }

    /// Whether the mix follows Discord. Discord can only use a cable.
    fn follows_discord(&self) -> bool {
        self.settings.auto_discord && self.cable_chosen()
    }

    fn cable_chosen(&self) -> bool {
        !self.settings.direct && self.settings.route.as_ref().is_none_or(crate::routing::Pair::is_cable)
    }

    fn choose(&mut self, which: Page, index: usize, cx: &mut Context<Self>) {
        self.leave_for_guide();
        self.message = None;
        // A new choice also replaces the device Fono is waiting for.
        let waiting = std::mem::take(&mut self.waiting);
        let mut live = self.live() || waiting.mix;
        self.monitor |= waiting.monitor;
        match which {
            Page::Mic => {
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
            // The list starts with the Windows default.
            Page::Phones => {
                let id = match index.checked_sub(1) {
                    None => DEFAULT_OUTPUT,
                    Some(i) => match self.devices.phones.get(i) {
                        Some(d) => &d.id,
                        None => return,
                    },
                };
                self.settings.phones = id.to_owned();
            }
            // The mix output is chosen through `choose_way`.
            _ => return,
        }
        if !live && !self.monitor {
            self.stop();
        } else if which == Page::Phones && !waiting.any() {
            self.apply_monitor();
        } else if which == Page::Mic || live || waiting.any() {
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
        let gain = drag.gain;
        let factor = if gain == Gain::Hue {
            ((factor * 359.) as u16 / HUE_STEP * HUE_STEP) as f32 / 359.
        } else {
            factor
        };
        self.set_level(gain, factor);
        cx.notify();
    }

    /// Sets a level from its share of the range, 0 to 1.
    fn set_level(&mut self, gain: Gain, factor: f32) {
        if let Some((value, range)) = gain.signed(&mut self.settings.voice) {
            *value = ((factor * 2. - 1.) * range as f32).round() as i32;
            self.apply_levels();
            return;
        }
        if let Gain::Hue = gain {
            self.settings.look.accent = Accent::Hue((factor * 359.).round() as u16);
            set_look(self.settings.look);
            return;
        }
        if let Gain::Clip(id) = gain {
            let Some(pad) = self.pads.iter().find(|pad| pad.id == id) else { return };
            let volume = (factor * 100.).round() as u32;
            self.settings.clip_volumes.insert(pad.identity(), volume);
            if let Some(engine) = &self.engine {
                engine.controls.set_volume(id, volume);
            }
            return;
        }
        let voice = &mut self.settings.voice;
        let (level, max) = match gain {
            Gain::Mic => (&mut self.settings.mic_gain, crate::bus::MAX_GAIN as f32),
            Gain::Monitor => (&mut self.settings.monitor_gain, 100.),
            Gain::Board => (&mut self.settings.clip_gain, 100.),
            Gain::Denoise => (&mut voice.denoise_level, 100.),
            Gain::Gate => (&mut voice.gate_level, crate::voice::GATE_RANGE as f32),
            Gain::Compress => (&mut voice.compress_level, 100.),
            Gain::Pitch | Gain::Bass | Gain::Mid | Gain::Treble | Gain::Hue => unreachable!(),
            Gain::Distortion => (&mut voice.distortion_level, 100.),
            Gain::Radio => (&mut voice.radio_level, 100.),
            Gain::Metal => (&mut voice.metal_level, 100.),
            Gain::Echo => (&mut voice.echo_level, 100.),
            Gain::Clip(_) => unreachable!(),
            Gain::EchoDuration => (&mut voice.echo_duration, 100.),
        };
        *level = (factor * max).round() as u32;
        self.apply_levels();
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
            Gain::Bass => current.bass = voice.bass,
            Gain::Mid => current.mid = voice.mid,
            Gain::Treble => current.treble = voice.treble,
            Gain::Distortion => current.distortion_level = voice.distortion_level,
            Gain::Radio => current.radio_level = voice.radio_level,
            Gain::Metal => current.metal_level = voice.metal_level,
            Gain::Hue => {
                self.settings.look.accent = fresh.look.accent;
                set_look(self.settings.look);
            }
            Gain::Clip(id) => {
                if let Some(pad) = self.pads.iter().find(|pad| pad.id == id) {
                    self.settings.clip_volumes.remove(&pad.identity());
                    if let Some(engine) = &self.engine {
                        engine.controls.set_volume(id, 100);
                    }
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

    fn voice_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        if self.voice_before_preset.is_none() {
            self.voice_before_preset = Some(self.settings.voice);
        }
        preset.apply(&mut self.settings.voice);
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
        self.clear_search();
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
        } else if matches!(self.field(), Some(Field::Board | Field::Market)) {
            self.type_text(&text, cx);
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
                self.clear_search();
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
                        let old = s.settings.downloads.insert(sound.audio.clone(), path.clone());
                        if let Some(old) = &old {
                            s.settings.replace_file(old, &path);
                        }
                        if let Some(old) = old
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

    fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        self.settings.look = look;
        set_look(look);
        self.save();
        cx.notify();
    }

    /// Lets the profile in use differ from the standard, or follow it again.
    fn set_own(&mut self, group: Group, on: bool, cx: &mut Context<Self>) {
        let before = (self.settings.mic.clone(), self.settings.phones.clone());
        self.message = None;
        self.voice_before_preset = None;
        self.settings.set_own(group, on);
        set_look(self.settings.look);
        self.follow_devices(before, cx);
        self.apply_levels();
        self.save();
        cx.notify();
    }

    /// Reopens what runs if the microphone or headphones are now different ones.
    fn follow_devices(&mut self, (mic, phones): (String, String), cx: &mut Context<Self>) {
        let (mic, phones) = (mic != self.settings.mic, phones != self.settings.phones);
        if mic || phones {
            self.reopen(mic, cx);
        }
    }

    /// Opens the headphones again, and with `all` the microphone and the mix too.
    fn reopen(&mut self, all: bool, cx: &mut Context<Self>) {
        let waiting = std::mem::take(&mut self.waiting);
        let live = self.live() || waiting.mix;
        self.monitor |= waiting.monitor;
        // The voice test in the setup does not come back by itself.
        let monitor = self.monitor && !self.test_monitor;
        if !live && !self.monitor {
            self.stop();
            return;
        }
        if all || waiting.any() {
            self.start(live, cx);
        } else {
            self.apply_monitor();
        }
        self.test_monitor &= self.monitor;
        // A device that is not there yet is awaited like after a disconnect.
        self.keep_waiting(Dropout { mix: live, monitor }, cx);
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
                self.editor = None;
                return;
            }
            self.settings.downloads.retain(|_, f| f != path);
            self.settings.forget_file(path);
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
        if self.edit_key(key, modifiers, cx) {
            return;
        }
        // A level typed in a menu comes first.
        if self.popup.is_some() && self.naming.is_none() {
            if key == "escape" && !event.is_held {
                self.popup = None;
                cx.notify();
            }
            return;
        }
        if self.naming.is_some() {
            // Letters arrive through the input handler below.
            match key {
                "enter" if !event.is_held => self.finish_naming(true),
                "escape" if !event.is_held => self.finish_naming(false),
                _ => return,
            }
            cx.notify();
            return;
        }
        // Only while the question is on screen.
        let asked = self.dropping.filter(|what| match what {
            Named::Profile(_) => self.menu == Some(Page::Profiles),
            Named::Voice(_) => self.menu.is_none() && self.tab == Tab::Voice && self.panel.is_none(),
            _ => false,
        });
        if let Some(what) = asked && matches!(key, "enter" | "escape") {
            if event.is_held {
                return;
            }
            match what {
                Named::Profile(i) if key == "enter" => self.delete_profile(i, cx),
                Named::Voice(i) if key == "enter" => self.delete_voice(i, cx),
                _ => self.dropping = None,
            }
            cx.notify();
            return;
        }
        if self.menu.is_some() && key == "f" && modifiers.control && !modifiers.alt && !modifiers.shift {
            self.settings_searching = true;
            cx.notify();
            return;
        }
        if self.menu.is_some() && self.settings_searching {
            match key {
                "escape" if !event.is_held => self.clear_settings_search(),
                "enter" if !event.is_held => {
                    if let Some(found) = find_settings(&self.settings_query).first() {
                        self.open_place(found.place, cx);
                    }
                }
                // Letters arrive through the input handler below.
                _ => return,
            }
            cx.notify();
            return;
        }
        if self.panel.is_some() {
            if self.menu.is_some() {
                if key == "escape" && !event.is_held {
                    self.close_settings(cx);
                }
                return;
            }
            if key == "enter" && !event.is_held {
                self.next_step(cx);
            } else if key == "escape" && !event.is_held {
                self.close_panel();
                cx.notify();
            }
            return;
        }
        if let Some((id, action)) = self.editor {
            if event.is_held { return; }
            if key == "escape" {
                self.editor = None;
                self.message = None;
            } else if key == "enter" && matches!(action, ClipAction::Remove | ClipAction::Delete) {
                self.remove(id, action == ClipAction::Delete);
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
        if key == "tab" && modifiers.control && !modifiers.alt && !event.is_held {
            self.cycle_profile(modifiers.shift, cx);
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
        if key == "f" && modifiers.control && !modifiers.alt && !modifiers.shift
            && self.menu.is_none() && self.tab != Tab::Market
        {
            self.tab = Tab::Board;
            self.searching = true;
            cx.notify();
            return;
        }
        if self.searching && self.tab == Tab::Board && self.menu.is_none() {
            match key {
                "escape" => self.clear_search(),
                "enter" if !event.is_held && !self.board_query.is_empty() => {
                    if let Some(id) = self.shown_pads().first().map(|pad| pad.id) {
                        self.trigger(id, cx);
                    }
                }
                // Letters arrive through the input handler below.
                _ => return,
            }
            self.scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
            return;
        }
        if self.tab == Tab::Market && self.menu.is_none() {
            match key {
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
            if self.menu.is_some() {
                self.close_settings(cx);
                return;
            }
            self.stop_clips();
            self.message = None;
            cx.notify();
        } else if self.menu.is_none()
            && !self.importing
            && let Ok(n @ 1..=9) = key.parse::<usize>()
            && let Some(id) = self.shown_pads().get(n - 1).map(|pad| pad.id)
        {
            self.trigger(id, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Feed, Gain, Market, Pad, Preset, Settings, Sound, Source};

    #[test]
    fn settings_are_found_by_other_words() {
        use super::{Page, Place, find_settings};
        let first = |query: &str| find_settings(query).first().map(|setting| setting.place);
        assert_eq!(first("autostart"), Some(Place::Page(Page::General)));
        assert_eq!(first("DARK"), Some(Place::Page(Page::Look)));
        assert_eq!(first("vb-cable"), Some(Place::Page(Page::Mix)));
        assert_eq!(first("bass"), Some(Place::Voice));
        assert_eq!(first("github"), Some(Place::Page(Page::About)));
        assert!(first("  ").is_none() && first("autostart bass").is_none());
    }

    #[test]
    fn typed_levels() {
        let near = |gain: Gain, text: &str, share: f32| {
            let got = gain.read(text).unwrap();
            assert!((got - share).abs() < 1e-4, "{gain:?} {text}: {got}");
        };
        near(Gain::Board, "39", 0.39);
        near(Gain::Clip(4), " 39 %", 0.39);
        near(Gain::Mic, "98", 0.196);
        near(Gain::Mic, "9999", 1.);
        near(Gain::Bass, "-6", 0.25);
        near(Gain::Bass, "+12 dB", 1.);
        near(Gain::Pitch, "0", 0.5);
        near(Gain::Gate, "-50", 0.5);
        near(Gain::Board, "49,6", 0.496);
        for text in ["", "-", "%", "+-3", "1.2.3"] {
            assert!(Gain::Board.read(text).is_none(), "{text}");
        }
    }

    #[test]
    fn board_search_needs_every_word() {
        let pad = Pad::from_file(1, std::path::Path::new("KFC_Pigeon-Yodel.mp3"));
        for hit in ["", "  ", "pigeon", "YOD kfc", "kfc-pig"] {
            assert!(pad.matches(hit), "{hit}");
        }
        assert!(!pad.matches("pigeon rabbit"));
        assert!(Pad::from_file(1, std::path::Path::new("кот.mp3")).matches("КО"));
    }

    #[test]
    fn natural_preset_clears_every_colour() {
        let mut v = crate::routing::Voice::default();
        for preset in [Preset::Monster, Preset::Radio, Preset::Robot, Preset::High, Preset::Deep] {
            preset.apply(&mut v);
            assert!(v.any());
            v.echo = true;
            Preset::Natural.apply(&mut v);
            assert!(!v.any());
        }
    }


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
        let pads = Pad::load(&settings, 1);
        settings.hidden_cues.insert(pads[0].identity());
        let saved = serde_json::to_vec(&settings).unwrap();
        let restored = Pad::load(&serde_json::from_slice(&saved).unwrap(), 1);
        assert!(restored.iter().map(Pad::identity).eq(pads[1..].iter().map(Pad::identity)));
        assert!(restored.iter().enumerate().all(|(i, pad)| pad.id == i + 1));
    }

    #[test]
    fn restoring_cues_preserves_existing_pads_and_ids() {
        let mut settings = super::Settings::default();
        settings.files.push("custom.wav".into());
        let mut pads = Pad::load(&settings, 1);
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

impl Studio {
    fn field(&self) -> Option<Field> {
        if let Some((what, _)) = &self.naming {
            return Some(Field::Name(*what));
        }
        if self.popup.is_some() || self.editor.is_some() {
            return None;
        }
        if self.menu.is_some() {
            return self.settings_searching.then_some(Field::Settings);
        }
        match self.tab {
            _ if self.panel.is_some() => None,
            Tab::Board if self.searching => Some(Field::Board),
            Tab::Market => Some(Field::Market),
            _ => None,
        }
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Name(_) => self.naming.as_ref().map_or("", |(_, text)| text),
            Field::Settings => &self.settings_query,
            Field::Board => &self.board_query,
            Field::Market => &self.market.query,
        }
    }

    fn typing(&self) -> &str {
        self.field().map_or("", |field| self.text(field))
    }

    fn caret(&self) -> Caret {
        let text = self.typing();
        match self.caret {
            (Some(field), caret) if Some(field) == self.field() => caret.fit(text),
            _ => Caret::end(text),
        }
    }

    /// Opens a field with its text selected, so typing replaces it.
    fn start_typing(&mut self, what: Named, text: String) {
        self.dropping = None;
        self.caret = (Some(Field::Name(what)), Caret::all(&text));
        self.naming = Some((what, text));
    }

    /// The number of a level without its unit.
    fn typed_level(&self, gain: Gain) -> String {
        self.level(gain).1.chars().take_while(|c| c.is_ascii_digit() || "+-".contains(*c)).collect()
    }

    fn accent_code(&self) -> u32 {
        match self.settings.look.accent {
            Accent::Hex(color) => color & 0xffffff,
            _ => pal().accent,
        }
    }

    /// Changes the text or caret of the field in use.
    fn edit(&mut self, change: impl FnOnce(&mut String, &mut Caret), cx: &mut Context<Self>) {
        let Some(field) = self.field() else { return };
        let mut caret = self.caret();
        let slot = match field {
            Field::Name(_) => match &mut self.naming {
                Some((_, text)) => text,
                None => return,
            },
            Field::Settings => &mut self.settings_query,
            Field::Board => &mut self.board_query,
            Field::Market => &mut self.market.query,
        };
        let before = slot.clone();
        change(slot, &mut caret);
        let changed = *slot != before;
        self.caret = (Some(field), caret);
        match field {
            Field::Board if changed => self.scroll.set_offset(point(px(0.), px(0.))),
            Field::Market if changed => self.typed(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Puts typed or pasted text in place of the selection.
    fn type_text(&mut self, new: &str, cx: &mut Context<Self>) {
        let Some(field) = self.field() else { return };
        let (most, code) = match field {
            Field::Name(Named::Hex) => (7, true),
            Field::Name(Named::Level(..)) => (6, false),
            Field::Name(_) => (NAME_LENGTH, false),
            Field::Settings => (40, false),
            Field::Board | Field::Market => (80, false),
        };
        let number = matches!(field, Field::Name(Named::Level(..)));
        let new: String = new.chars().filter(|c| if code {
            *c == '#' || c.is_ascii_hexdigit()
        } else if number {
            c.is_ascii_digit() || "+-.,".contains(*c)
        } else {
            !c.is_control()
        }).collect();
        if new.is_empty() {
            return;
        }
        self.edit(|text, caret| {
            // A whole colour code always replaces what is there.
            if code && new.len() > 1 && parse_hex(&new).is_some() {
                *caret = Caret::all(text);
            }
            let kept = text.chars().count() - text[caret.range()].chars().count();
            let new: String = new.chars().take(most.max(kept) - kept).collect();
            caret.insert(text, &new);
        }, cx);
    }

    /// The usual keys of a text field. Returns whether the key was one of them.
    fn edit_key(&mut self, key: &str, modifiers: Modifiers, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.field() else { return false };
        if modifiers.alt || modifiers.platform {
            return false;
        }
        let word = modifiers.control;
        let step = match key {
            "left" | "backspace" if word => edit::Step::WordLeft,
            "right" | "delete" if word => edit::Step::WordRight,
            "left" | "backspace" => edit::Step::Left,
            "right" | "delete" => edit::Step::Right,
            "home" => edit::Step::Start,
            "end" => edit::Step::End,
            "a" if word => {
                self.edit(|text, caret| *caret = Caret::all(text), cx);
                return true;
            }
            "c" | "x" if word => {
                let picked = self.typing()[self.caret().range()].to_owned();
                if !picked.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(picked));
                    if key == "x" {
                        self.edit(|text, caret| caret.insert(text, ""), cx);
                    }
                }
                return true;
            }
            "v" if word => {
                if matches!(field, Field::Board | Field::Market) {
                    // Files and sound links are added instead.
                    self.paste(cx);
                } else if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.type_text(&text, cx);
                }
                return true;
            }
            _ => return false,
        };
        let delete = matches!(key, "backspace" | "delete");
        self.edit(|text, caret| if delete {
            caret.delete(text, step);
        } else {
            caret.step(text, step, modifiers.shift);
        }, cx);
        true
    }

    /// A click, double click or drag in the field.
    fn point_at(&mut self, at: usize, clicks: usize, extend: bool, cx: &mut Context<Self>) {
        self.edit(|text, caret| {
            let at = Caret { from: at, at }.fit(text).at;
            match clicks {
                2 => caret.word(text, at),
                3.. => *caret = Caret::all(text),
                _ => caret.place(at, extend),
            }
        }, cx);
    }
}

impl EntityInputHandler for Studio {
    fn text_for_range(
        &mut self,
        range: std::ops::Range<usize>,
        adjusted: &mut Option<std::ops::Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let text: Vec<u16> = self.typing().encode_utf16().collect();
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
        let (text, caret) = (self.typing(), self.caret());
        let units = |at: usize| text[..at].encode_utf16().count();
        Some(UTF16Selection {
            range: units(caret.range().start)..units(caret.range().end),
            reversed: caret.at < caret.from,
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
        self.type_text(text, cx);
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
