//! The shortcut in the Windows startup folder, shared with the installer.
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::{
            Shell::{FOLDERID_Startup, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SLGP_RAWPATH, ShellLink},
            WindowsAndMessaging::SW_SHOWMINNOACTIVE,
        },
    },
    core::{HSTRING, Interface},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Off,
    On,
    /// Windows starts Fono from another place, such as an older version.
    Other,
}

pub fn state() -> State {
    let read = || anyhow::Ok(state_of(&link()?, &std::env::current_exe()?));
    read().unwrap_or_default()
}

pub fn set(on: bool) -> Result<()> {
    set_at(&link()?, &std::env::current_exe()?, on)
}

fn link() -> Result<PathBuf> {
    // Development aid: keeps test runs away from the real startup folder.
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os("FONO_STARTUP") {
        return Ok(PathBuf::from(folder).join("Fono.lnk"));
    }
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None::<HANDLE>)?;
        let folder = raw.to_string();
        CoTaskMemFree(Some(raw.0 as _));
        Ok(PathBuf::from(folder?).join("Fono.lnk"))
    }
}

fn state_of(link: &Path, program: &Path) -> State {
    if !link.exists() {
        return State::Off;
    }
    match target(link) {
        Ok(target) if target.eq_ignore_ascii_case(&program.to_string_lossy()) => State::On,
        _ => State::Other,
    }
}

fn set_at(link: &Path, program: &Path, on: bool) -> Result<()> {
    if !on {
        if link.exists() {
            std::fs::remove_file(link)?;
        }
        return Ok(());
    }
    let folder = program.parent().context("Fono.exe")?;
    let _com = Com::start();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(program))?;
        shell.SetArguments(&HSTRING::from("--startup"))?;
        shell.SetWorkingDirectory(&HSTRING::from(folder))?;
        shell.SetIconLocation(&HSTRING::from(program), 0)?;
        shell.SetShowCmd(SW_SHOWMINNOACTIVE)?;
        shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)?;
    }
    Ok(())
}

fn target(link: &Path) -> Result<String> {
    let _com = Com::start();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.cast::<IPersistFile>()?.Load(&HSTRING::from(link), STGM_READ)?;
        let mut path = [0u16; 1024];
        shell.GetPath(&mut path, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        let end = path.iter().position(|c| *c == 0).unwrap_or(path.len());
        Ok(String::from_utf16(&path[..end])?)
    }
}

/// COM for this thread. The window already has it, tests do not.
struct Com(bool);
impl Com {
    fn start() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_tells_which_fono_starts() {
        let dir = std::env::current_dir().unwrap().join("target").join(format!("startup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("Fono.lnk");
        let (here, other) = (dir.join("Fönö.exe"), dir.join("old").join("Fono.exe"));
        assert_eq!(state_of(&link, &here), State::Off);
        set_at(&link, &here, false).unwrap();
        set_at(&link, &other, true).unwrap();
        assert_eq!(state_of(&link, &here), State::Other);
        // Turning it on replaces the shortcut to another version.
        set_at(&link, &here, true).unwrap();
        assert_eq!((state_of(&link, &here), state_of(&link, &other)), (State::On, State::Other));
        set_at(&link, &here, false).unwrap();
        assert!(!link.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
