use gpui::{Image, ImageFormat, Img, img, prelude::*, px, rgb, svg};
use std::sync::{Arc, OnceLock};

pub fn app_icon(side: f32) -> Img {
    static ICON: OnceLock<Arc<Image>> = OnceLock::new();
    let image = ICON
        .get_or_init(|| {
            Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../assets/fono.png").to_vec(),
            ))
        })
        .clone();
    img(image).size(px(side)).flex_none()
}

macro_rules! glyphs {
    ($($name:ident = $body:literal),+ $(,)?) => {
        #[derive(Clone,Copy)]
        pub enum Glyph { $($name),+ }

        pub fn svg_data(glyph: Glyph) -> &'static str {
            match glyph {
                $(Glyph::$name => concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="black" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">"#,
                    $body, "</svg>"),)+
            }
        }

        pub fn icon(glyph: Glyph, side: f32, color: u32) -> gpui::Svg {
            svg().data(svg_data(glyph).as_bytes()).size(px(side)).flex_none().text_color(rgb(color))
        }
    };
}

glyphs! {
    Sun = r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M2.5 12h2M19.5 12h2M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#,
    Moon = r#"<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>"#,
    Game = r#"<path d="M8 7h8a5.5 5.5 0 0 1 5.4 4.6l.5 3.4a2.7 2.7 0 0 1-4.7 2.1L15.5 15h-7l-1.7 2.1A2.7 2.7 0 0 1 2.1 15l.5-3.4A5.5 5.5 0 0 1 8 7zM8 9.8v3M6.5 11.3h3M15 12.3h.1M17.3 10.3h.1"/>"#,
    Chat = r#"<path d="M6 4h12a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3h-6l-5 4v-4H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zM8 9h8M8 12.5h5"/>"#,
    Star = r#"<path d="M12.0 3.6L14.4 9.4L20.6 9.8L15.8 13.8L17.3 19.9L12.0 16.6L6.7 19.9L8.2 13.8L3.4 9.8L9.6 9.4z"/>"#,
    Heart = r#"<path d="M12 20.5S3.5 15.5 3.5 9.3A4.6 4.6 0 0 1 12 6.8a4.6 4.6 0 0 1 8.5 2.5c0 6.2-8.5 11.2-8.5 11.2z"/>"#,
    Bolt = r#"<path d="M13.5 2.5L5 13.5h6l-.5 8L19 10.5h-6z"/>"#,
    Flame = r#"<path d="M12 2.5c.5 4 5.5 6 5.5 11.5a5.5 5.5 0 0 1-11 0c0-2.5 1.2-4 2.5-5.2.3 1.700 1 2.5 1.800 2.700C10.5 8.5 10.5 5 12 2.5z"/>"#,
    Ghost = r#"<path d="M5 20.5V11a7 7 0 0 1 14 0v9.5l-2.400-2-2.300 2-2.300-2-2.300 2-2.300-2zM9.5 11h.1M14.5 11h.1"/>"#,
    Crown = r#"<path d="M4 18.5L3 7l5 4.5L12 5l4 6.5L21 7l-1 11.5z"/>"#,
    Radio = r#"<rect x="6" y="8" width="12" height="13.5" rx="2.5"/><path d="M9 8V2.5M9.5 12h5M9.5 15h5M12 18.300h.1"/>"#,
    Monster = r#"<path d="M5 20v-8a7 7 0 0 1 14 0v8M6.5 6.5L5 3M17.5 6.5L19 3M9.5 11.5h.1M14.5 11.5h.1M8.5 16l1.800 1.5L12 16l1.700 1.5 1.800-1.5"/>"#,
    Palette = r#"<path d="M12 3a9 9 0 1 0 0 18c1.5 0 2-1 1.6-2.2-.5-1.6.4-2.8 2-2.8H18a3 3 0 0 0 3-3.2C20.6 7 16.8 3 12 3z"/><path d="M7.5 12h.1M9.5 7.8h.1M14.5 7.8h.1"/>"#,
    Picture = r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="M4 17l5-4.5 3.5 3 3-2.5 5 4"/>"#,
    Help = r#"<circle cx="12" cy="12" r="9"/><path d="M9 9a3 3 0 1 1 4.5 2.6C12.5 12.2 12 12.7 12 14m0 3h.01"/>"#,
    Info = r#"<circle cx="12" cy="12" r="9"/><path d="M12 7h.01M11 11h1v6m-1 0h2"/>"#,
    Gear = r#"<path d="M10.3 5.2L10.5 2.6L13.5 2.6L13.7 5.2L15.6 6.0L17.6 4.3L19.7 6.4L18.0 8.4L18.8 10.3L21.4 10.5L21.4 13.5L18.8 13.7L18.0 15.6L19.7 17.6L17.6 19.7L15.6 18.0L13.7 18.8L13.5 21.4L10.5 21.4L10.3 18.8L8.4 18.0L6.4 19.7L4.3 17.6L6.0 15.6L5.2 13.7L2.6 13.5L2.6 10.5L5.2 10.3L6.0 8.4L4.3 6.4L6.4 4.3L8.4 6.0z"/><circle cx="12" cy="12" r="3"/>"#,
    Min = r#"<path d="M5 12h14"/>"#,
    Max = r#"<rect x="5" y="5" width="14" height="14" rx="1"/>"#,
    Restore = r#"<rect x="4" y="8" width="12" height="12" rx="1"/><path d="M8 5V4h12v12h-1"/>"#,
    Close = r#"<path d="M5 5l14 14M19 5L5 19"/>"#,
    Mic = r#"<rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v1a7 7 0 0 0 14 0v-1M12 18v4M9 22h6"/>"#,
    Mute = r#"<path d="M3 3l18 18M5 11a7 7 0 0 0 11.6 5.3M12 18v4M9 22h6M19 11l-.2 1.8M9 9v3a3 3 0 0 0 4 2.8L9 9ZM9 4a3 3 0 0 1 6 1v5" fill="black"/>"#,
    Headphones = r#"<path d="M3 15v-3a9 9 0 1 1 18 0v3"/><rect x="3" y="12" width="5" height="8" rx="2"/><rect x="16" y="12" width="5" height="8" rx="2"/>"#,
    HeadphonesOff = r#"<path d="M3 3l18 18M3 15v-3a9 9 0 0 1 1.5-5M8 4a9 9 0 0 1 13 8v4M16 12h3a2 2 0 0 1 2 2"/><rect x="3" y="12" width="5" height="8" rx="2"/>"#,
    Headset = r#"<path d="M4 14v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="12.5" width="4.5" height="6.5" rx="2"/><rect x="16.5" y="12.5" width="4.5" height="6.5" rx="2"/><path d="M19 19c0 1.8-1.5 2.5-3.5 2.5H13"/>"#,
    Webcam = r#"<circle cx="12" cy="10" r="7.5"/><circle cx="12" cy="10" r="2.8"/><path d="M8.5 17l-2 4h11l-2-4"/>"#,
    Display = r#"<rect x="3" y="4" width="18" height="12.5" rx="2"/><path d="M12 16.5V20M8 20.5h8"/>"#,
    App = r#"<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M3 8.5h18M8 13v3M12 12v5M16 13v3"/>"#,
    Cable = r#"<path d="M5 4v3M9 4v3M3 7h8v1a4 4 0 0 1-8 0zM7 12v4a4 4 0 0 0 4 4h2a4 4 0 0 0 4-4v-3M14 13h6v-2a3 3 0 0 0-6 0zM17 8V4"/>"#,
    Down = r#"<path d="M6 9l6 6 6-6"/>"#,
    Check = r#"<path d="M4 13l5 5L20 6"/>"#,
    Reload = r#"<path d="M20 5v5h-5M4 19v-5h5M4.6 9a8 8 0 0 1 14.8-1L20 10M4 14l.6 2a8 8 0 0 0 14.8-1"/>"#,
    Speaker = r#"<path d="M3 9h4l5-4v14l-5-4H3zM16 9a4 4 0 0 1 0 6M19 6a8 8 0 0 1 0 12"/>"#,
    Plus = r#"<path d="M5 12h14M12 5v14"/>"#,
    Spinner = r#"<path stroke-width="3" d="M12 3a9 9 0 1 1-9 9"/>"#,
    Play = r#"<path d="M7.5 5.8a1 1 0 0 1 1.5-.9l10 6.2a1 1 0 0 1 0 1.8L9 19.1a1 1 0 0 1-1.5-.9z" fill="black"/>"#,
    Stop = r#"<rect x="5" y="5" width="14" height="14" rx="2" fill="black"/>"#,
    Power = r#"<path d="M12 3v9M7 5.8a8.3 8.3 0 1 0 10 0"/>"#,
    Keyboard = r#"<rect x="2" y="5" width="20" height="14" rx="3"/><path d="M6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8"/>"#,
    Remove = r#"<rect x="3" y="3" width="18" height="18" rx="4"/><path d="M8 12h8"/>"#,
    Trash = r#"<path d="M3 6h18M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M5 6l1 13a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2l1-13M10 10v7m4-7v7"/>"#,
    Back = r#"<path d="M15 6l-6 6 6 6"/>"#,
    Profile = r#"<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5c.6-4 3.6-6 7.5-6s6.9 2 7.5 6"/>"#,
    Edit = r#"<path d="M4 20l1-4.5L16 4.5l3.5 3.5L8.5 19zM13.5 7l3.5 3.5"/>"#,
    Copy = r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5.5 15H5a1.5 1.5 0 0 1-1.5-1.5V5A1.5 1.5 0 0 1 5 3.5h8.5A1.5 1.5 0 0 1 15 5v.5"/>"#,
    Next = r#"<path d="M9 6l6 6-6 6"/>"#,
    List = r#"<path d="M4 6h1m4 0h11M4 12h1m4 0h11M4 18h1m4 0h11"/>"#,
    Board = r#"<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><rect x="13" y="13" width="7" height="7" rx="1.5"/>"#,
    Voice = r#"<path d="M4 9v6M8 6v12M12 3v18M16 7v10M20 10v4"/>"#,
    Natural = r#"<path d="M5 19C3.5 9 10 4 20 4c0 10-5 16.5-15 15zM5 19l8-8"/>"#,
    Deep = r#"<path d="M3 12c3-10 6-10 9 0s6 10 9 0"/>"#,
    High = r#"<path d="M3 12c1.5-10 3-10 4.5 0s3 10 4.5 0 3-10 4.5 0 3 10 4.5 0"/>"#,
    Robot = r#"<rect x="5" y="8" width="14" height="12" rx="3"/><path d="M12 8V4M9.5 13v2M14.5 13v2M2 13v3M22 13v3"/>"#,
    Sliders = r#"<path d="M3 7h3m5 0h10M3 17h10m5 0h3"/><circle cx="8.5" cy="7" r="2.5"/><circle cx="15.5" cy="17" r="2.5"/>"#,
    Market = r#"<path d="M5.2 8h13.6a1 1 0 0 1 1 1.1l-1 10a1 1 0 0 1-1 .9H6.2a1 1 0 0 1-1-.9l-1-10a1 1 0 0 1 1-1.1z"/><path d="M9 8V7a3 3 0 0 1 6 0v1"/>"#,
    Search = r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#,
    Link = r#"<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>"#,
    Download = r#"<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>"#,
    File = r#"<path d="M10 17V6l10-2v11M10 10l10-2"/><ellipse cx="7" cy="17" rx="3" ry="2.5"/><ellipse cx="17" cy="15" rx="3" ry="2.5"/>"#,
}

/// Symbols to choose from for a profile, with the name stored in the settings.
pub const SYMBOLS: [(&str, Glyph); 16] = [
    ("person", Glyph::Profile),
    ("game", Glyph::Game),
    ("headset", Glyph::Headset),
    ("mic", Glyph::Mic),
    ("chat", Glyph::Chat),
    ("webcam", Glyph::Webcam),
    ("music", Glyph::File),
    ("robot", Glyph::Robot),
    ("ghost", Glyph::Ghost),
    ("star", Glyph::Star),
    ("heart", Glyph::Heart),
    ("bolt", Glyph::Bolt),
    ("flame", Glyph::Flame),
    ("crown", Glyph::Crown),
    ("sun", Glyph::Sun),
    ("moon", Glyph::Moon),
];
