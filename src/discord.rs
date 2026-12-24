use windows::{
    Win32::{
        Foundation::{CloseHandle, RPC_E_CHANGED_MODE},
        Media::Audio::{
            AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
            IMMDeviceEnumerator, MMDeviceEnumerator,
        },
        System::{
            Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
    },
    core::{HSTRING, Interface, PWSTR, Result},
};

fn discord_exe(name: &str) -> bool {
    ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe"]
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn is_discord(pid: u32) -> bool {
    // Look up only the owner of an active session on the chosen cable.
    // No access to Discord files or its process memory.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if result.is_err() {
            return false;
        }
        let name = path[..len as usize]
            .rsplit(|c| *c == b'\\' as u16)
            .next()
            .unwrap_or_default();
        discord_exe(&String::from_utf16_lossy(name))
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn active_capture(id: &str, accepts: impl Fn(u32) -> bool) -> Result<bool> {
    // All COM objects are local to this worker and released before COM
    // uninitialization. Querying the session list opens no audio stream.
    unsafe {
        // CPAL may already own a single-threaded apartment here.
        // Never uninitialize a registration owned by another library.
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _apartment = if init == RPC_E_CHANGED_MODE {
            None
        } else {
            init.ok()?;
            Some(Apartment)
        };
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDevice(&HSTRING::from(id))?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = mgr.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let Ok(session) = sessions.GetSession(i) else {
                continue;
            };
            if session.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            if let Ok(session) = session.cast::<IAudioSessionControl2>()
                && let Ok(pid) = session.GetProcessId()
                && accepts(pid)
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub fn using_cable(capture: &str) -> bool {
    let Ok(id) = capture.parse::<cpal::DeviceId>() else {
        return false;
    };
    active_capture(id.id(), is_discord).unwrap_or(false)
}

#[cfg(test)]
pub fn another_capture_client(capture: &str) -> anyhow::Result<bool> {
    let id = capture
        .parse::<cpal::DeviceId>()
        .map_err(|_| anyhow::anyhow!("Device ID missing"))?;
    Ok(active_capture(id.id(), |pid| pid != std::process::id())?)
}

#[derive(Default, Debug)]
pub struct AutoMix {
    active: bool,
    paused: bool,
    idle: u8,
}

impl AutoMix {
    pub fn paused(&self) -> bool {
        self.paused
    }
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn manual(&mut self, start: bool) {
        self.active = false;
        self.paused = !start;
        self.idle = 0;
    }

    /// The automatic mode only owns streams it started itself. Manual stop
    /// stays in effect until Discord releases the cable. Two idle checks
    /// tolerate the short gap when the client reconfigures its input.
    pub fn update(&mut self, discord: bool, live: bool) -> Option<bool> {
        if discord {
            self.idle = 0;
            if !self.paused && !live && !self.active {
                self.active = true;
                return Some(true);
            }
        } else {
            self.idle = self.idle.saturating_add(1);
            if self.idle >= 2 {
                self.paused = false;
                if self.active {
                    self.active = false;
                    return live.then_some(false);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_process_name() {
        assert!(discord_exe("Discord.exe") && discord_exe("discordcanary.EXE"));
        assert!(!discord_exe("DiscordHelper.exe") && !discord_exe("Chrome.exe"));
    }

    #[test]
    fn avoids_reopening_after_manual_stop_and_ignores_manual_mix() {
        let mut state = AutoMix::default();
        assert_eq!(state.update(false, false), None);
        assert_eq!(state.update(true, false), Some(true));
        assert_eq!(state.update(false, true), None);
        assert_eq!(state.update(true, true), None);
        state.manual(false);
        for _ in 0..10 {
            assert_eq!(state.update(true, false), None);
        }
        state.update(false, false);
        state.update(false, false);
        assert_eq!(state.update(true, false), Some(true));
        assert_eq!(state.update(false, true), None);
        assert_eq!(state.update(false, true), Some(false));
        state.manual(true);
        assert_eq!(state.update(true, true), None);
        for _ in 0..3 {
            assert_eq!(state.update(false, true), None);
        }
    }

    #[test]
    #[ignore = "requires virtual cable. Opens capture and immediately discards all frames"]
    fn windows_reports_only_active_cable_client() -> anyhow::Result<()> {
        use crate::routing::{Devices, WindowsCables};
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let devices = Devices::scan(&WindowsCables)?;
        let id = devices.routes[0]
            .capture
            .as_ref()
            .unwrap()
            .id
            .parse::<cpal::DeviceId>()
            .unwrap();
        let own = || active_capture(id.id(), |pid| pid == std::process::id());
        println!(
            "Discord active on selected test cable: {}",
            using_cable(&id.to_string())
        );
        assert!(!own()?);
        let d = cpal::default_host().device_by_id(&id).unwrap();
        let format = d.default_input_config()?;
        let stream = d.build_input_stream_raw(
            format.config(),
            format.sample_format(),
            |_, _| {},
            |_| {},
            None,
        )?;
        stream.play()?;
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(own()?);
        drop(stream);
        std::thread::sleep(std::time::Duration::from_millis(350));
        assert!(!own()?);
        Ok(())
    }
}
