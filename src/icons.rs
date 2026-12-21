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

        pub fn icon(glyph:Glyph, side:f32, color:u32) -> gpui::Svg {
            let data = match glyph {
                $(Glyph::$name => concat!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke="black" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">"#,
                    $body, "</svg>"),)+
            };
            svg().data(data.as_bytes()).size(px(side)).flex_none().text_color(rgb(color))
        }
    };
}

glyphs! {
    Mark = r#"<path stroke-width="2.9" d="M3 11v3m4.5-7v11M12 3v18m4.5-14v10M21 10v3"/>"#,
    Sun = r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M2.5 12h2M19.5 12h2M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#,
    Moon = r#"<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>"#,
    Help = r#"<circle cx="12" cy="12" r="9"/><path d="M9 9a3 3 0 1 1 4.5 2.6C12.5 12.2 12 12.7 12 14m0 3h.01"/>"#,
    Info = r#"<circle cx="12" cy="12" r="9"/><path d="M12 7h.01M11 11h1v6m-1 0h2"/>"#,
    Min = r#"<path d="M5 12h14"/>"#,
    Max = r#"<rect x="5" y="5" width="14" height="14" rx="1"/>"#,
    Restore = r#"<rect x="4" y="8" width="12" height="12" rx="1"/><path d="M8 5V4h12v12h-1"/>"#,
    Close = r#"<path d="M5 5l14 14M19 5L5 19"/>"#,
    Mic = r#"<rect x="9" y="2" width="6" height="13" rx="3"/><path d="M5 10v1a7 7 0 0 0 14 0v-1M12 18v4M9 22h6"/>"#,
    Mute = r#"<path d="M3 3l18 18M5 11a7 7 0 0 0 11.6 5.3M12 18v4M9 22h6M19 11l-.2 1.8M9 9v3a3 3 0 0 0 4 2.8L9 9ZM9 4a3 3 0 0 1 6 1v5" fill="black"/>"#,
    Headphones = r#"<path d="M3 15v-3a9 9 0 1 1 18 0v3"/><rect x="3" y="12" width="5" height="8" rx="2"/><rect x="16" y="12" width="5" height="8" rx="2"/>"#,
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
