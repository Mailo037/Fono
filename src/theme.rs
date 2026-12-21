use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const DIALOG_WIDTH: f32 = 366.;
pub const WIDTH: f32 = 1080.;
pub const HEIGHT: f32 = 640.;
pub const MIN_WIDTH: f32 = 800.;
pub const MIN_HEIGHT: f32 = 520.;
pub const HEADER: f32 = 32.;
pub const CAPTION_BUTTON: f32 = 40.;
pub const PAD_HEIGHT: f32 = 39.;
/// Height of a soundboard tile in the grid view.
pub const PAD_TILE: f32 = 96.;
/// Narrowest soundboard tile before the grid drops a column.
pub const PAD_MIN_WIDTH: f32 = 128.;
pub const ROW: f32 = 28.;
pub const BUTTON: f32 = 26.;
pub const KEY: f32 = 18.;
pub const PERCENT: f32 = 44.;
pub const SWITCH: f32 = 28.;
pub const TRACK_HEIGHT: f32 = 3.;
/// Channel strip in the desk.
pub const STRIP: f32 = 70.;
/// Master section of the desk.
pub const MASTER: f32 = 116.;
pub const FADER_WIDTH: f32 = 4.;
pub const FADER_CAP: (f32, f32) = (20., 10.);
pub const KNOB: f32 = 40.;
/// Width of one knob with its name.
pub const KNOB_COLUMN: f32 = 70.;
pub const RACK: f32 = 96.;
pub const SMALL: f32 = 4.;
pub const XXS: f32 = 6.;
pub const XS: f32 = 8.;
pub const SM: f32 = 12.;
pub const MD: f32 = 16.;
pub const LG: f32 = 24.;
pub const RAD: f32 = 10.;
pub const RAD_SM: f32 = 6.;
pub const ACTION_HEIGHT: f32 = 52.;
pub const SLIDER_KNOB: f32 = 10.;
/// Fade-in for tabs, dialogs and messages.
pub const FADE_MS: u64 = 180;
pub const SPIN_MS: u64 = 800;
pub const TINY: f32 = 11.;
pub const LABEL: f32 = 12.;
pub const BODY: f32 = 13.;
pub const TITLE: f32 = 14.;
pub const FONT: &str = "Geist";
/// Numbers, keys and levels.
pub const MONO: &str = "Geist Mono";
pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
];

/// Colours of the app icon: ink bars `#212122` on a warm paper tile `#f2f2f0`.
pub struct Palette {
    pub base: u32,
    pub field: u32,
    pub tile: u32,
    pub hover: u32,
    pub close_hover: u32,
    pub boundary: u32,
    pub track: u32,
    pub text: u32,
    pub light: u32,
    pub soft: u32,
    /// Text and icons on `accent`.
    pub ink: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub active: u32,
    pub danger: u32,
    pub scrim: u32,
    pub warn: u32,
    pub hot: u32,
}

pub const DARK: Palette = Palette {
    base: 0x161617,
    field: 0x1e1e1f,
    tile: 0x262627,
    hover: 0x303031,
    close_hover: 0xc42b1c,
    boundary: 0x2c2c2d,
    track: 0x48484a,
    text: 0xf2f2f0,
    light: 0xc9c8c4,
    soft: 0x9d9c98,
    ink: 0x212122,
    accent: 0xf2f2f0,
    accent_hover: 0xffffff,
    active: 0x3a3a39,
    danger: 0xff8989,
    scrim: 0x050506b0,
    warn: 0xf2c66d,
    hot: 0xf07a6a,
};

pub const LIGHT_MODE: Palette = Palette {
    base: 0xe8e7e3,
    field: 0xf2f2f0,
    tile: 0xfbfbfa,
    hover: 0xffffff,
    close_hover: 0xc42b1c,
    boundary: 0xdcdbd6,
    track: 0xcfcec9,
    text: 0x212122,
    light: 0x4b4b4d,
    soft: 0x6f6e6b,
    ink: 0xf6f6f4,
    accent: 0x212122,
    accent_hover: 0x000000,
    active: 0xdcdbd6,
    danger: 0xd6453d,
    scrim: 0x2121228a,
    warn: 0xc98a12,
    hot: 0xd65a48,
};

static LIGHT: AtomicBool = AtomicBool::new(false);

pub fn set_light(light: bool) {
    LIGHT.store(light, Relaxed);
}

pub fn is_light() -> bool {
    LIGHT.load(Relaxed)
}

/// The colours of the current theme. Dark is the default.
pub fn pal() -> &'static Palette {
    if is_light() { &LIGHT_MODE } else { &DARK }
}
