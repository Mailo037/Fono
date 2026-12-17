use crate::lang::t;
use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use windows::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Shortcut {
    modifiers: u32,
    key: u8,
}

impl Shortcut {
    pub fn parse(key: &str, mods: gpui::Modifiers) -> Option<Self> {
        if mods.platform || mods.function {
            return None;
        }
        let mut modifiers = (mods.control as u32 * MOD_CONTROL.0)
            | (mods.alt as u32 * MOD_ALT.0)
            | (mods.shift as u32 * MOD_SHIFT.0);
        let key = match key.as_bytes() {
            [c] if c.is_ascii_alphanumeric() => c.to_ascii_uppercase(),
            // GPUI turns Shift+1 into "!" and clears Shift. Reverse that
            // translation using the current Windows keyboard layout.
            _ if key.encode_utf16().count() == 1 => {
                let scan = unsafe { VkKeyScanW(key.encode_utf16().next()?) };
                if scan >> 8 != 1 || !(scan as u8).is_ascii_digit() {
                    return None;
                }
                modifiers |= MOD_SHIFT.0;
                scan as u8
            }
            _ => {
                VK_F1.0 as u8
                    + key
                        .strip_prefix('f')?
                        .parse::<u8>()
                        .ok()
                        .filter(|n| (1..=11).contains(n))?
                    - 1
            }
        };
        let shortcut = Self { modifiers, key };
        shortcut.valid().then_some(shortcut)
    }

    fn valid(self) -> bool {
        let f_key = (VK_F1.0 as u8..=VK_F11.0 as u8).contains(&self.key);
        let ctrl = self.modifiers & MOD_CONTROL.0 != 0;
        let alt = self.modifiers & MOD_ALT.0 != 0;
        let shift = self.modifiers & MOD_SHIFT.0 != 0;
        self.modifiers <= 7
            && ((f_key && !(alt && self.key == VK_F4.0 as u8))
                || ((self.key.is_ascii_uppercase() || self.key.is_ascii_digit())
                    && ctrl
                    && (alt || shift)))
    }

    pub fn label(self) -> String {
        let mut label = String::new();
        if self.modifiers & MOD_CONTROL.0 != 0 {
            label.push_str(t("Strg+", "Ctrl+"));
        }
        if self.modifiers & MOD_ALT.0 != 0 {
            label.push_str("Alt+");
        }
        if self.modifiers & MOD_SHIFT.0 != 0 {
            label.push_str(t("Umschalt+", "Shift+"));
        }
        if self.key >= VK_F1.0 as u8 {
            label.push_str(&format!("F{}", self.key - VK_F1.0 as u8 + 1));
        } else {
            label.push(self.key as char);
        }
        label
    }

    fn id(self) -> i32 {
        ((self.modifiers << 8) | self.key as u32) as i32
    }
}

struct Request {
    shortcut: Shortcut,
    register: bool,
    reply: mpsc::Sender<bool>,
}

/// RegisterHotKey delivers WM_HOTKEY to the registering thread's queue.
/// Keep that queue separate from GPUI, including while minimized.
pub struct Hotkeys {
    thread: u32,
    requests: mpsc::Sender<Request>,
}

impl Hotkeys {
    pub fn start() -> (Self, async_channel::Receiver<Shortcut>) {
        let (ready, thread) = mpsc::channel();
        let (requests, commands) = mpsc::channel::<Request>();
        let (events, receiver) = async_channel::bounded(32);
        std::thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            if ready.send(GetCurrentThreadId()).is_err() {
                return;
            }
            let mut active = std::collections::HashMap::new();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                match msg.message {
                    WM_APP => {
                        let Ok(request) = commands.try_recv() else {
                            break;
                        };
                        let key = request.shortcut;
                        let id = key.id();
                        let ok = if request.register {
                            key.valid()
                                && !active.contains_key(&id)
                                && RegisterHotKey(
                                    None,
                                    id,
                                    HOT_KEY_MODIFIERS(key.modifiers | MOD_NOREPEAT.0),
                                    key.key.into(),
                                )
                                .is_ok()
                        } else {
                            UnregisterHotKey(None, id).is_ok()
                        };
                        if ok {
                            if request.register {
                                active.insert(id, key);
                            } else {
                                active.remove(&id);
                            }
                        }
                        let _ = request.reply.send(ok);
                    }
                    WM_HOTKEY => {
                        if let Some(key) = active.get(&(msg.wParam.0 as i32)) {
                            let _ = events.try_send(*key);
                        }
                    }
                    _ => {}
                }
            }
            for id in active.keys() {
                let _ = UnregisterHotKey(None, *id);
            }
        });
        (
            Self {
                thread: thread.recv().unwrap(),
                requests,
            },
            receiver,
        )
    }

    pub fn set(&self, shortcut: Shortcut, register: bool) -> bool {
        let (reply, result) = mpsc::channel();
        self.requests
            .send(Request {
                shortcut,
                register,
                reply,
            })
            .is_ok()
            && unsafe {
                PostThreadMessageW(self.thread, WM_APP, Default::default(), Default::default())
                    .is_ok()
            }
            && result.recv().unwrap_or(false)
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        unsafe {
            let _ =
                PostThreadMessageW(self.thread, WM_QUIT, Default::default(), Default::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_rules() {
        let mut mods = gpui::Modifiers::default();
        assert!(Shortcut::parse("a", mods).is_none());
        assert!(Shortcut::parse("f12", mods).is_none());
        assert_eq!(Shortcut::parse("f8", mods).unwrap().label(), "F8");
        mods.control = true;
        assert!(Shortcut::parse("v", mods).is_none());
        mods.shift = true;
        assert_eq!(Shortcut::parse("a", mods).unwrap().key, b'A');
    }

    #[test]
    fn windows_registration_can_be_released_and_reused() {
        let (keys, events) = Hotkeys::start();
        let key = Shortcut::parse(
            "f9",
            gpui::Modifiers {
                control: true,
                shift: true,
                alt: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(keys.set(key, true));
        assert!(!keys.set(key, true));
        unsafe {
            PostThreadMessageW(
                keys.thread,
                WM_HOTKEY,
                windows::Win32::Foundation::WPARAM(key.id() as usize),
                Default::default(),
            )
            .unwrap();
        }
        // The following unregister request is a barrier on the same queue.
        assert!(keys.set(key, false));
        assert_eq!(events.try_recv(), Ok(key));
        assert!(keys.set(key, true));
        assert!(keys.set(key, false));
    }
}
