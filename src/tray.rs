//! Icon in the Windows notification area, so Fono can run without its window.
use crate::lang::t;
use async_channel::Sender;
use std::{cell::RefCell, sync::mpsc, time::Duration};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, w},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Open,
    Quit,
}

const ICON: u32 = 1;
const CALLBACK: u32 = WM_APP + 1;
const NOTIFY: u32 = WM_APP + 2;
const BALLOON_CLICK: u32 = WM_USER + 5;
const OPEN: usize = 1;
const QUIT: usize = 2;

struct State {
    events: Sender<Event>,
    /// Explorer broadcasts this after a restart, when all icons are gone.
    taskbar_created: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The menu and a busy Explorer block their thread. Keep them away from GPUI, like the shortcuts.
pub struct Tray {
    window: isize,
    /// Disconnects when the thread is done.
    ended: mpsc::Receiver<()>,
}

impl Tray {
    pub fn start() -> (Option<Self>, async_channel::Receiver<Event>) {
        let (events, receiver) = async_channel::bounded(8);
        let (ready, window) = mpsc::channel();
        let (running, ended) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let _running: mpsc::Sender<()> = running;
            let Ok(hwnd) = create(events) else {
                return;
            };
            if ready.send(hwnd.0 as isize).is_err() {
                return;
            }
            // At sign-in the taskbar may not exist yet. TaskbarCreated follows then.
            add(hwnd);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                DispatchMessageW(&msg);
            }
        });
        (window.recv().ok().map(|window| Self { window, ended }), receiver)
    }

    /// Tells the user where Fono went.
    pub fn notify(&self) {
        self.post(NOTIFY);
    }

    fn post(&self, message: u32) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.window as _)), message, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.post(WM_CLOSE);
        // Windows keeps the icon of an ended process until the pointer touches it.
        // Give Explorer a moment to remove it, but never hold up quitting.
        let _ = self.ended.recv_timeout(Duration::from_millis(500));
    }
}

/// Leaves the taskbar. The window and everything behind it stay alive.
pub fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindowAsync(hwnd, SW_HIDE);
    }
}

/// Brings a hidden or minimized window back at its old size.
pub fn show(hwnd: HWND) {
    unsafe {
        let command = if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW };
        let _ = ShowWindowAsync(hwnd, command);
    }
}

/// Copies text into a fixed, zero-terminated field.
pub(crate) fn copy(field: &mut [u16], text: &str) {
    let mut at = 0;
    for c in text.chars() {
        if at + c.len_utf16() >= field.len() {
            break;
        }
        at += c.encode_utf16(&mut field[at..]).len();
    }
    field[at..].fill(0);
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON,
        ..Default::default()
    }
}

unsafe fn create(events: Sender<Event>) -> windows::core::Result<HWND> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = w!("Fono-Tray");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module.into(),
            lpszClassName: class,
            ..Default::default()
        });
        STATE.set(Some(State {
            events,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
        }));
        // A message-only window would miss the TaskbarCreated broadcast.
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            class,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
}

unsafe fn add(hwnd: HWND) {
    unsafe {
        let mut data = data(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = CALLBACK;
        copy(&mut data.szTip, "Fono");
        // winresource stores the app icon as resource 1.
        if let Ok(module) = GetModuleHandleW(None)
            && let Ok(icon) = LoadImageW(
                Some(module.into()),
                PCWSTR(1 as _),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            )
        {
            data.hIcon = HICON(icon.0);
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &data);
    }
}

unsafe fn notify(hwnd: HWND) {
    let mut data = data(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_NONE;
    copy(
        &mut data.szInfoTitle,
        t("Fono läuft im Hintergrund weiter", "Fono keeps running in the background"),
    );
    copy(
        &mut data.szInfo,
        t("Zum Beenden rechts auf das Symbol klicken.", "To quit, right-click the icon."),
    );
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

unsafe fn menu(hwnd: HWND) -> Option<Event> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let open = HSTRING::from(t("Fono öffnen", "Open Fono"));
        let quit = HSTRING::from(t("Beenden", "Quit"));
        let _ = AppendMenuW(menu, MF_STRING, OPEN, &open);
        let _ = SetMenuDefaultItem(menu, OPEN as u32, 0);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, QUIT, &quit);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without the foreground, a click elsewhere would not close the menu.
        let _ = SetForegroundWindow(hwnd);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        match choice.0 as usize {
            OPEN => Some(Event::Open),
            QUIT => Some(Event::Quit),
            _ => None,
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Release the borrow before the menu, which dispatches further messages.
    let state = STATE.with_borrow(|s| s.as_ref().map(|s| (s.events.clone(), s.taskbar_created)));
    unsafe {
        match (message, state) {
            (CALLBACK, Some((events, _))) => {
                let event = match lparam.0 as u32 {
                    WM_LBUTTONUP | BALLOON_CLICK => Some(Event::Open),
                    WM_RBUTTONUP => menu(hwnd),
                    _ => None,
                };
                if let Some(event) = event {
                    let _ = events.try_send(event);
                }
                LRESULT(0)
            }
            (NOTIFY, _) => {
                notify(hwnd);
                LRESULT(0)
            }
            (WM_DESTROY, _) => {
                let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
                PostQuitMessage(0);
                LRESULT(0)
            }
            (_, Some((_, created))) if created != 0 && message == created => {
                add(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_and_terminated() {
        let mut field = [7u16; 4];
        copy(&mut field, "Fono");
        assert_eq!(field, [b'F' as u16, b'o' as u16, b'n' as u16, 0]);
        // Never half a surrogate pair.
        copy(&mut field, "ab🎤");
        assert_eq!(field, [b'a' as u16, b'b' as u16, 0, 0]);
    }

    #[test]
    fn click_opens_and_drop_ends_the_thread() {
        let (tray, events) = Tray::start();
        let tray = tray.unwrap();
        unsafe {
            PostMessageW(
                Some(HWND(tray.window as _)),
                CALLBACK,
                WPARAM(ICON as usize),
                LPARAM(WM_LBUTTONUP as isize),
            )
            .unwrap();
        }
        assert_eq!(events.recv_blocking(), Ok(Event::Open));
        drop(tray);
        // The thread owns the only sender.
        assert!(events.recv_blocking().is_err());
    }
}
