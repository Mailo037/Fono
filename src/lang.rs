use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Relaxed)
}

/// Picks the German or English text for the current language.
pub fn t(de: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { de }
}

/// English unless Windows itself runs in German.
pub fn system_english() -> bool {
    let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    id & 0x3ff != 0x07
}
