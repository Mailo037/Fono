use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock, RwLock},
};

pub const DIALOG_WIDTH: f32 = 366.;
/// Settings page: navigation, content and the controls in its rows.
pub const SETTINGS_NAV: f32 = 200.;
/// Height of a settings row with a control.
pub const SETTING: f32 = 44.;
pub const SETTINGS_WIDTH: f32 = 640.;
pub const SETTINGS_CONTROL: f32 = 240.;
/// Slider on the Voice tab, which shares the window with the desk.
pub const VOICE_CONTROL: f32 = 190.;
/// Narrowest voice preset before the row wraps.
pub const PRESET: f32 = 88.;
/// Card of a colour theme. Six fit next to each other in the settings.
pub const SWATCH: (f32, f32) = (101., 46.);
/// Text column of the setup.
pub const GUIDE_WIDTH: f32 = 560.;
/// Field for a colour code.
pub const HEX_WIDTH: f32 = 104.;
/// Widest tooltip before its text wraps.
pub const TIP_WIDTH: f32 = 280.;
/// Longest profile name in the title bar.
pub const PROFILE_WIDTH: f32 = 120.;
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
/// Heading of a settings page.
pub const HEADING: f32 = 18.;
pub const FONT: &str = "Geist";
/// Numbers, keys and levels.
pub const MONO: &str = "Geist Mono";
pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
];

/// Colours of the app icon: ink bars `#212122` on a warm paper tile `#f2f2f0`.
#[derive(Clone, Copy)]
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
    /// Filled part of faders and sliders.
    pub fill: u32,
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
    fill: 0xc9c8c4,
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
    fill: 0x4b4b4d,
    active: 0xdcdbd6,
    danger: 0xd6453d,
    scrim: 0x2121228a,
    warn: 0xc98a12,
    hot: 0xd65a48,
};

/// Surfaces and text of the whole window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Graphite,
    Black,
    Midnight,
    Forest,
    Plum,
    Mocha,
    Paper,
    Snow,
    Blossom,
    Mint,
}

pub const THEMES: [Theme; 10] = [
    Theme::Graphite, Theme::Black, Theme::Midnight, Theme::Forest, Theme::Plum,
    Theme::Mocha, Theme::Paper, Theme::Snow, Theme::Blossom, Theme::Mint,
];

impl Theme {
    pub fn name(self) -> &'static str {
        use crate::lang::t;
        match self {
            Self::Graphite => t("Graphit", "Graphite"),
            Self::Black => t("Schwarz", "Black"),
            Self::Midnight => t("Mitternacht", "Midnight"),
            Self::Forest => t("Wald", "Forest"),
            Self::Plum => t("Pflaume", "Plum"),
            Self::Mocha => t("Mokka", "Mocha"),
            Self::Paper => t("Papier", "Paper"),
            Self::Snow => t("Schnee", "Snow"),
            Self::Blossom => t("Blüte", "Blossom"),
            Self::Mint => t("Minze", "Mint"),
        }
    }

    pub fn light(self) -> bool {
        matches!(self, Self::Paper | Self::Snow | Self::Blossom | Self::Mint)
    }

    fn palette(self) -> Palette {
        match self {
            Self::Graphite => DARK,
            Self::Black => Palette {
                base: 0x000000, field: 0x0c0c0d, tile: 0x161617, hover: 0x222223, boundary: 0x1c1c1d,
                track: 0x3c3c3e, active: 0x2c2c2d, ..DARK
            },
            Self::Midnight => tinted(DARK, 265., 0.03),
            Self::Forest => tinted(DARK, 160., 0.022),
            Self::Plum => tinted(DARK, 325., 0.03),
            Self::Mocha => tinted(DARK, 55., 0.022),
            Self::Paper => LIGHT_MODE,
            Self::Snow => tinted(LIGHT_MODE, 250., 0.006),
            Self::Blossom => tinted(LIGHT_MODE, 5., 0.02),
            Self::Mint => tinted(LIGHT_MODE, 165., 0.02),
        }
    }
}

/// Colour of the main button, active switches, levels and faders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Accent {
    /// Paper or ink, like the app icon.
    #[default]
    Neutral,
    /// Hue in degrees, 0 to 359.
    Hue(u16),
    /// Any colour, as 0xRRGGBB.
    Hex(u32),
}

/// Reads `#7FC4FF`, `7fc4ff` or the short `#7CF`.
pub fn parse_hex(text: &str) -> Option<u32> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(value),
        3 => Some((0..3).fold(0, |rgb, i| rgb | (value >> (4 * i) & 0xf) * 0x11 << (8 * i))),
        _ => None,
    }
}

fn linear(v: f32) -> f32 {
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// Contrast of two colours after WCAG, from 1 to 21.
fn contrast(a: u32, b: u32) -> f32 {
    let light = |color: u32| {
        let part = |shift: u32| linear((color >> shift & 0xff) as f32 / 255.);
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
    };
    (light(a) / light(b)).max(light(b) / light(a))
}

fn mix(from: u32, to: u32, share: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |rgb, shift| {
        let part = |color: u32| (color >> shift & 0xff) as f32;
        rgb << 8 | (part(from) + (part(to) - part(from)) * share).round() as u32
    })
}

/// Where a colour sits on the hue slider.
pub fn hue_of(color: u32) -> f32 {
    let part = |shift: u32| linear((color >> shift & 0xff) as f32 / 255.);
    let (r, g, b) = (part(16), part(8), part(0));
    let x = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let y = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let z = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * x - 2.428_592_2 * y + 0.450_593_7 * z;
    let b = 0.025_904_037 * x + 0.782_771_77 * y - 0.808_675_77 * z;
    b.atan2(a).to_degrees().rem_euclid(360.)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub accent: Accent,
}

/// Steps of the hue slider. Also bounds the number of palettes kept.
pub const HUE_STEP: u16 = 5;

/// OKLCH to sRGB. Equal lightness looks equally light in every hue.
pub fn oklch(l: f32, c: f32, hue: f32) -> u32 {
    let (s, k) = hue.to_radians().sin_cos();
    let (a, b) = (c * k, c * s);
    let cube = |x: f32| x * x * x;
    let x = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let y = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let z = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    [
        4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
        -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z,
        -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z,
    ]
    .into_iter()
    .fold(0, |rgb, v| {
        let v = v.clamp(0., 1.);
        let v = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 };
        rgb << 8 | (v * 255.).round() as u32
    })
}

/// The neutral palette with the same lightness in every step, but a hue.
fn tinted(from: Palette, hue: f32, chroma: f32) -> Palette {
    let tint = |color: u32, share: f32| {
        // For a grey, OKLCH lightness is the cube root of its linear value.
        let grey = (0..3).map(|i| (color >> (8 * i) & 0xff) as f32 / 255.).sum::<f32>() / 3.;
        oklch(linear(grey).cbrt(), chroma * share, hue)
    };
    Palette {
        base: tint(from.base, 1.),
        field: tint(from.field, 1.),
        tile: tint(from.tile, 1.),
        hover: tint(from.hover, 1.),
        boundary: tint(from.boundary, 1.),
        track: tint(from.track, 1.2),
        active: tint(from.active, 1.2),
        text: tint(from.text, 0.2),
        light: tint(from.light, 0.5),
        soft: tint(from.soft, 0.7),
        accent: tint(from.accent, 0.2),
        fill: tint(from.fill, 0.5),
        ..from
    }
}

pub fn palette(look: Look) -> &'static Palette {
    static MADE: OnceLock<Mutex<HashMap<Look, &'static Palette>>> = OnceLock::new();
    MADE.get_or_init(Default::default).lock().unwrap().entry(look).or_insert_with(|| {
        let mut p = look.theme.palette();
        if let Accent::Hue(hue) = look.accent {
            let hue = hue as f32;
            let light = look.theme.light();
            (p.accent, p.accent_hover, p.ink) = if light {
                (oklch(0.5, 0.15, hue), oklch(0.43, 0.14, hue), 0xffffff)
            } else {
                (oklch(0.8, 0.13, hue), oklch(0.87, 0.1, hue), oklch(0.2, 0.03, hue))
            };
            p.fill = p.accent;
        }
        if let Accent::Hex(color) = look.accent {
            let color = color & 0xffffff;
            let far = if look.theme.light() { 0x000000 } else { 0xffffff };
            // Taken as it is, unless switches and icons would disappear in the theme.
            p.accent = (0..=20).map(|step| mix(color, far, step as f32 / 20.))
                .find(|&c| contrast(c, p.active) >= 3. && contrast(c, p.tile) >= 3.)
                .unwrap_or(far);
            p.accent_hover = mix(p.accent, far, 0.2);
            p.ink = if contrast(p.accent, 0xffffff) > contrast(p.accent, 0) { 0xffffff } else { 0 };
            p.fill = p.accent;
        }
        // One small palette per look ever shown. Drawing code keeps references.
        Box::leak(Box::new(p))
    })
}

static CURRENT: RwLock<&'static Palette> = RwLock::new(&DARK);

pub fn set_look(look: Look) {
    *CURRENT.write().unwrap() = palette(look);
}

/// The colours in use.
pub fn pal() -> &'static Palette {
    *CURRENT.read().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_stays_readable() {
        let accents = (0..360).step_by(HUE_STEP as usize).map(|h| Accent::Hue(h as u16)).chain([Accent::Neutral])
            .chain([0x000000, 0xffffff, 0x777777, 0x0000ff, 0xffff00, 0x800000, 0x7fc4ff].map(Accent::Hex));
        for accent in accents {
            for theme in THEMES {
                let look = Look { theme, accent };
                let p = palette(look);
                for (name, front, back, least) in [
                    ("text", p.text, p.base, 12.), ("text", p.text, p.active, 7.),
                    ("light", p.light, p.tile, 6.), ("soft", p.soft, p.tile, 4.),
                    ("button", p.ink, p.accent, 4.5), ("icon", p.accent, p.active, 3.),
                ] {
                    let got = contrast(front, back);
                    assert!(got >= least, "{look:?} {name}: {got}");
                }
            }
        }
        assert_eq!(palette(Look::default()).base, DARK.base);
        assert_eq!((oklch(1., 0., 0.), oklch(0., 0., 0.)), (0xffffff, 0));
        // A usable colour is not touched.
        assert_eq!(palette(Look { accent: Accent::Hex(0x7fc4ff), ..Default::default() }).accent, 0x7fc4ff);
        assert_eq!(oklch(0.627_96, 0.257_68, 29.234), 0xff0000);
    }

    #[test]
    fn hex_codes() {
        for text in ["#7FC4FF", "7fc4ff", " #7fc4FF "] {
            assert_eq!(parse_hex(text), Some(0x7fc4ff));
        }
        assert_eq!(parse_hex("#7CF"), Some(0x77ccff));
        for text in ["", "#", "#12", "#1234", "#12345", "#1234567", "##123456", "#12345g", "+12345", "äöü"] {
            assert_eq!(parse_hex(text), None, "{text}");
        }
        for hue in [0., 90., 200., 300.] {
            let off = (hue_of(oklch(0.7, 0.1, hue)) - hue).abs();
            assert!(off.min(360. - off) < 2., "{hue}: {off}");
        }
    }
}
