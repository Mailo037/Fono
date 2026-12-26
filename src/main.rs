#![windows_subsystem = "windows"]

mod autostart;
mod avatar;
mod bus;
mod checks;
mod clips;
mod control;
mod data;
mod discord;
mod edit;
mod engine;
mod film;
mod hotkeys;
mod icons;
mod lang;
mod market;
mod mix;
mod routing;
mod taskbar;
mod theme;
mod tray;
mod ui;
mod update;
mod voice;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use theme::*;

fn main() {
    let startup = std::env::args_os().any(|arg| arg == "--startup");
    let Some(_instance) = instance::acquire(startup) else {
        return;
    };
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.text_system()
            .add_fonts(FONTS.iter().map(|font| std::borrow::Cow::Borrowed(*font)).collect())
            .ok();
        let bounds = Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
                focus: !startup,
                titlebar: Some(TitlebarOptions {
                    title: Some("Fono".into()),
                    // Fono draws its own bar. The title stays for the taskbar.
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                if startup {
                    window.on_next_frame(|window, _| window.minimize_window());
                }
                cx.new(|cx| ui::Studio::new(window, cx))
            },
        )
        .detach_and_log_err(cx);
        if !startup {
            cx.activate(true);
        }
    });
}

mod instance {
    use windows::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow,
        },
    };
    use windows::core::w;

    pub struct Instance(HANDLE);
    impl Drop for Instance {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    pub fn acquire(startup: bool) -> Option<Instance> {
        // Installed and development builds share one user profile.
        let key = w!("Local\\Fono-Desktop");
        unsafe {
            let handle = CreateMutexW(None, false, key).ok()?;
            let existing = GetLastError() == ERROR_ALREADY_EXISTS;
            let instance = Instance(handle);
            if !existing {
                return Some(instance);
            }
            if !startup && let Ok(hwnd) = FindWindowW(w!("Zed::Window"), w!("Fono")) {
                // The running Fono may be minimized or only in the notification area.
                crate::tray::show(hwnd);
                let _ = SetForegroundWindow(hwnd);
            }
            None
        }
    }
}
