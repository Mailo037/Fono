//! Quick controls under the Windows taskbar thumbnail.
use crate::{
    icons::{Glyph, svg_data},
    lang::{english, t},
    theme::{DARK, LIGHT_MODE},
};
use async_channel::{Receiver, Sender};
use resvg::{tiny_skia, usvg};
use std::cell::RefCell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const MUTE: u32 = 1;
const MONITOR: u32 = 2;
const MIX: u32 = 3;
const STOP_CLIPS: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Mute,
    Monitor,
    Mix,
    StopClips,
    Created,
    Appearance,
}

// Fono has one main window. The subclass and its owner run on the GPUI thread.
thread_local! {
    static EVENTS: RefCell<Option<Sender<Event>>> = const { RefCell::new(None) };
}

fn click(wparam: WPARAM) -> Option<Event> {
    let code = wparam.0 as u32;
    if code >> 16 != THBN_CLICKED {
        return None;
    }
    match code & 0xffff {
        MUTE => Some(Event::Mute),
        MONITOR => Some(Event::Monitor),
        MIX => Some(Event::Mix),
        STOP_CLIPS => Some(Event::StopClips),
        _ => None,
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    created: usize,
) -> LRESULT {
    let event = match message {
        WM_COMMAND => click(wparam),
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DPICHANGED => Some(Event::Appearance),
        _ if message == created as u32 => Some(Event::Created),
        _ => None,
    };
    if let Some(event) = event {
        EVENTS.with_borrow(|sender| {
            if let Some(sender) = sender {
                let _ = sender.try_send(event);
            }
        });
        if message == WM_COMMAND {
            return LRESULT(0);
        }
    }
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(procedure), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

// Windows can use a light taskbar even when Fono uses a dark theme.
fn icon_color() -> u32 {
    let mut light = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        );
    }
    if light == 0 {
        DARK.text
    } else {
        LIGHT_MODE.text
    }
}

fn icon_png(glyph: Glyph, side: u32, color: u32) -> Option<Vec<u8>> {
    let svg = svg_data(glyph).replace("black", &format!("#{color:06x}"));
    let tree = usvg::Tree::from_str(&svg, &Default::default()).ok()?;
    let scale = side as f32 / tree.size().width();
    let mut pixels = tiny_skia::Pixmap::new(side, side)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );
    pixels.encode_png().ok()
}

struct Icon(HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

struct Icons {
    mic: Icon,
    mute: Icon,
    headphones: Icon,
    headphones_off: Icon,
    power: Icon,
    wave: Icon,
    stop: Icon,
}

impl Icons {
    fn new() -> Option<Self> {
        let side = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let color = icon_color();
        let load = |glyph| {
            let png = icon_png(glyph, side as u32, color)?;
            unsafe {
                CreateIconFromResourceEx(&png, true, 0x30000, side, side, LR_DEFAULTCOLOR)
                    .ok()
                    .map(Icon)
            }
        };
        Some(Self {
            mic: load(Glyph::Mic)?,
            mute: load(Glyph::Mute)?,
            headphones: load(Glyph::Headphones)?,
            headphones_off: load(Glyph::HeadphonesOff)?,
            power: load(Glyph::Power)?,
            wave: load(Glyph::Voice)?,
            stop: load(Glyph::Stop)?,
        })
    }

    fn buttons(&self, muted: bool, monitor: bool, mix: bool) -> [THUMBBUTTON; 4] {
        let button = |id, icon: &Icon, tip: &str| {
            let mut item = THUMBBUTTON {
                dwMask: THB_ICON | THB_TOOLTIP,
                iId: id,
                hIcon: icon.0,
                ..Default::default()
            };
            crate::tray::copy(&mut item.szTip, tip);
            item
        };
        [
            if muted {
                button(MUTE, &self.mute, t("Stumm aus", "Unmute"))
            } else {
                button(
                    MUTE,
                    &self.mic,
                    t("Mikrofon stummschalten", "Mute microphone"),
                )
            },
            if monitor {
                button(
                    MONITOR,
                    &self.headphones,
                    t("Mithören aus", "Turn off monitor"),
                )
            } else {
                button(
                    MONITOR,
                    &self.headphones_off,
                    t("Eigene Stimme hören", "Hear your own voice"),
                )
            },
            if mix {
                button(MIX, &self.wave, t("Mix stoppen", "Stop mix"))
            } else {
                button(MIX, &self.power, t("Mix starten", "Start mix"))
            },
            button(STOP_CLIPS, &self.stop, t("Clips stoppen", "Stop clips")),
        ]
    }
}

pub struct Taskbar {
    hwnd: HWND,
    icons: Icons,
    list: Option<ITaskbarList3>,
    last_request: Option<(bool, bool, bool, bool)>,
}

impl Taskbar {
    pub fn new(hwnd: HWND) -> Option<(Self, Receiver<Event>)> {
        let icons = Icons::new()?;
        let created = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
        if created == 0
            || !unsafe { SetWindowSubclass(hwnd, Some(procedure), 1, created as usize) }.as_bool()
        {
            return None;
        }
        let (sender, receiver) = async_channel::unbounded();
        EVENTS.set(Some(sender));
        Some((
            Self {
                hwnd,
                icons,
                list: None,
                last_request: None,
            },
            receiver,
        ))
    }

    pub fn refresh(&mut self, event: Event) {
        if event == Event::Created {
            // Explorer rebuilt the button after a restart or a restore from the tray.
            self.list = None;
        }
        if let Some(icons) = Icons::new() {
            self.icons = icons;
        }
        self.last_request = None;
    }

    pub fn update(&mut self, muted: bool, monitor: bool, mix: bool) {
        let state = (muted, monitor, mix, english());
        if self.last_request == Some(state) {
            return;
        }
        // Avoid retrying on each meter tick while the taskbar is hidden.
        self.last_request = Some(state);
        let buttons = self.icons.buttons(muted, monitor, mix);
        if self.publish(&buttons).is_err() {
            self.list = None;
        }
    }

    fn publish(&mut self, buttons: &[THUMBBUTTON]) -> windows::core::Result<()> {
        // GPUI initializes OLE on the window thread. The first update can
        // precede TaskbarButtonCreated, which gives us another chance to add.
        unsafe {
            if let Some(list) = &self.list {
                return list.ThumbBarUpdateButtons(self.hwnd, buttons);
            }
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            list.HrInit()?;
            // A window can only add the toolbar once.
            if list.ThumbBarAddButtons(self.hwnd, buttons).is_err() {
                list.ThumbBarUpdateButtons(self.hwnd, buttons)?;
            }
            self.list = Some(list);
            Ok(())
        }
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        unsafe {
            let _ = RemoveWindowSubclass(self.hwnd, Some(procedure), 1);
        }
        EVENTS.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_icons_follow_the_switches_and_keep_their_actions() {
        let icons = Icons::new().expect("Windows could not load the thumbnail icons");
        let on = icons.buttons(false, true, true);
        let off = icons.buttons(true, false, false);
        assert_eq!(
            on.map(|b| b.hIcon),
            [icons.mic.0, icons.headphones.0, icons.wave.0, icons.stop.0]
        );
        assert_eq!(
            off.map(|b| b.hIcon),
            [
                icons.mute.0,
                icons.headphones_off.0,
                icons.power.0,
                icons.stop.0
            ]
        );
        for buttons in [on, off] {
            assert_eq!(
                buttons.map(|b| click(WPARAM(((THBN_CLICKED << 16) | b.iId) as usize))),
                [Event::Mute, Event::Monitor, Event::Mix, Event::StopClips].map(Some)
            );
        }
        assert_eq!(click(WPARAM(MUTE as usize)), None);
    }
}
