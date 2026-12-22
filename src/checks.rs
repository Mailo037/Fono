//! What is already set up for Discord. Only looks, changes nothing and needs no
//! elevated rights. The same signs as in `Direct/setup.ps1`.
use std::{path::Path, sync::OnceLock};
use windows::{
    Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegOpenKeyExW},
    core::HSTRING,
};

const APO: &str = r"C:\Program Files\EqualizerAPO";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Effect {
    #[default]
    Missing,
    /// Works, but does not know every voice effect of this version.
    Old,
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub apo: bool,
    /// The chosen microphone is ticked in the Device Selector.
    pub mic: bool,
    pub effect: Effect,
    /// Discord is recording from the device it should use.
    pub discord: bool,
}

/// `mic` is the microphone for the direct mix, `input` what Discord should use.
pub fn run(mic: &str, input: Option<&str>) -> Report {
    let root = Path::new(APO);
    let apo = root.join("DeviceSelector.exe").is_file();
    let guid = mic.rsplit_once(".{").and_then(|(_, guid)| guid.strip_suffix('}')).unwrap_or("");
    let mut report = Report {
        apo,
        mic: apo && !guid.is_empty() && registered(guid),
        effect: Effect::Missing,
        discord: input.is_some_and(crate::discord::using_cable),
    };
    let filters = std::fs::read_to_string(root.join(r"config\Fono-Direct.txt")).unwrap_or_default();
    if let Some(library) = library_for(&filters, guid)
        && root.join("VSTPlugins").join(library).is_file()
    {
        report.effect = match bundled() {
            Some(name) if name != library => Effect::Old,
            _ => Effect::Ready,
        };
    }
    report
}

fn registered(guid: &str) -> bool {
    let path = HSTRING::from(format!(r"SOFTWARE\EqualizerAPO\Child APOs\{{{guid}}}"));
    let mut key = HKEY::default();
    unsafe {
        let found = RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, None, KEY_READ, &mut key).is_ok();
        if found {
            let _ = RegCloseKey(key);
        }
        found
    }
}

/// The effect Fono has set for a microphone in its own filter file.
fn library_for<'a>(filters: &'a str, guid: &str) -> Option<&'a str> {
    let mut lines = filters.lines().skip_while(|line| {
        !line.strip_prefix("Device: {").and_then(|id| id.strip_suffix('}'))
            .is_some_and(|id| !guid.is_empty() && id.eq_ignore_ascii_case(guid))
    }).skip(1).take_while(|line| !line.starts_with("Device:"));
    lines.find_map(|line| line.strip_prefix("VSTPlugin: Library ")?.split(' ').next())
}

/// File name under which the setup installs the effect of this version.
fn bundled() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        use sha2::{Digest, Sha256};
        let file = std::env::current_exe().ok()?.with_file_name("Direct").join("FonoDirect.dll");
        let hash = Sha256::digest(std::fs::read(file).ok()?);
        Some(format!("FonoDirect-{:02X}{:02X}{:02X}{:02X}.dll", hash[0], hash[1], hash[2], hash[3]))
    }).as_deref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_effect_of_one_microphone() {
        let filters = "# Fono Direct v1 - managed capture filters\r\n\
            Device: {12345D48-0000-4000-8000-000000000001}\r\nStage: capture\r\n\
            VSTPlugin: Library FonoDirect-67370EF5.dll Slot 0.036539077759\r\n\
            Device: {67890D48-0000-4000-8000-000000000002}\r\nStage: capture\r\n";
        assert_eq!(library_for(filters, "12345d48-0000-4000-8000-000000000001"), Some("FonoDirect-67370EF5.dll"));
        // Never the effect of the next microphone, or of none.
        assert_eq!(library_for(filters, "67890d48-0000-4000-8000-000000000002"), None);
        assert_eq!(library_for(filters, ""), None);
        assert_eq!(library_for("", "12345d48-0000-4000-8000-000000000001"), None);
    }

    #[test]
    #[ignore = "Shows what is set up on this computer. Set FONO_MIC to an endpoint id"]
    fn local_setup() {
        let mic = std::env::var("FONO_MIC").unwrap();
        println!("{:?} bundled {:?}", run(&mic, Some(&mic)), bundled());
    }
}
