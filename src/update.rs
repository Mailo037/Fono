//! Only the installed app follows stable releases from the official repository.
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, time::Duration};

const API: &str = "https://api.github.com/repos/Mailo037/Fono/releases/latest";
const DOWNLOADS: &str = "https://github.com/Mailo037/Fono/releases/download";
const MAX_SIZE: u64 = 128 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
    size: u64,
}

pub struct Update {
    pub version: Version,
    name: String,
    digest: String,
    size: u64,
}

fn select(release: Release, current: &Version) -> Option<Update> {
    if release.draft || release.prerelease {
        return None;
    }
    let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
    if !version.pre.is_empty() || !version.build.is_empty() || version <= *current {
        return None;
    }
    let name = format!("Fono-{version}-Setup-x64.exe");
    let asset = release.assets.into_iter().find(|a| a.name == name)?;
    let digest = asset.digest?.strip_prefix("sha256:")?.to_owned();
    if !(1..=MAX_SIZE).contains(&asset.size)
        || digest.len() != 64
        || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    Some(Update {
        version,
        name,
        digest,
        size: asset.size,
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(concat!("Fono/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

fn latest(current: &Version) -> Result<Option<Update>> {
    let bytes = agent()
        .get(API)
        .call()?
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_vec()?;
    Ok(select(serde_json::from_slice(&bytes)?, current))
}

pub fn installed() -> bool {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else {
        return false;
    };
    let expected = PathBuf::from(base)
        .join("Programs")
        .join("Fono")
        .join("Fono.exe");
    std::env::current_exe()
        .is_ok_and(|exe| exe.as_os_str().eq_ignore_ascii_case(expected.as_os_str()))
}

pub fn check() -> Result<Option<Update>> {
    let Some(update) = latest(&Version::parse(env!("CARGO_PKG_VERSION"))?)? else {
        return Ok(None);
    };
    if !installed() {
        return Ok(Some(update));
    }
    let dir = crate::data::folder()?.join("Updates");
    fs::create_dir_all(&dir)?;
    let file = dir.join(&update.name);
    if !update.verified(&file) {
        let bytes = update.download()?;
        let temp = file.with_extension("part");
        fs::write(&temp, bytes)?;
        fs::rename(temp, file)?;
    }
    Ok(Some(update))
}

impl Update {
    fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size
            && Sha256::digest(bytes)
                .iter()
                .zip(self.digest.as_bytes().chunks_exact(2))
                .all(|(byte, pair)| {
                    let hex = std::str::from_utf8(pair).unwrap();
                    u8::from_str_radix(hex, 16) == Ok(*byte)
                })
    }

    fn verified(&self, path: &std::path::Path) -> bool {
        fs::metadata(path).is_ok_and(|m| m.len() == self.size)
            && fs::read(path).is_ok_and(|bytes| self.matches(&bytes))
    }

    fn download(&self) -> Result<Vec<u8>> {
        let url = format!("{DOWNLOADS}/v{}/{}", self.version, self.name);
        let bytes = agent()
            .get(url)
            .call()?
            .body_mut()
            .with_config()
            .limit(self.size + 1)
            .read_to_vec()?;
        ensure!(self.matches(&bytes), "SHA-256");
        Ok(bytes)
    }

    pub fn install(&self) -> Result<()> {
        use std::{os::windows::process::CommandExt, process::Command};
        ensure!(installed(), "Fono");
        let file = crate::data::folder()?.join("Updates").join(&self.name);
        ensure!(self.verified(&file), "SHA-256");
        let shell = PathBuf::from(std::env::var_os("SystemRoot").context("SystemRoot")?)
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        // Wait for the mutex and audio streams to be released before starting Inno.
        // Pass paths via environment variables, never as PowerShell source.
        Command::new(shell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("../installer/Update.ps1"),
            ])
            .env("FONO_PID", std::process::id().to_string())
            .env("FONO_SETUP", file)
            .env("FONO_HASH", &self.digest)
            .env("FONO_APP", std::env::current_exe()?)
            .env_remove("PSModulePath")
            .creation_flags(0x08000000)
            .spawn()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release() -> Release {
        Release {
            tag_name: "v0.10.0".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: "Fono-0.10.0-Setup-x64.exe".into(),
                size: 3,
                digest: Some(
                    "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                        .into(),
                ),
            }],
        }
    }

    #[test]
    fn stable_upgrade_only() {
        let current = Version::new(0, 9, 0);
        let u = select(release(), &current).unwrap();
        assert!(u.matches(b"abc"));
        assert!(!u.matches(b"abd"));
        assert!(!u.matches(b"ab"));
        assert!(select(release(), &u.version).is_none());
        assert!(select(release(), &Version::new(1, 0, 0)).is_none());
        assert!(
            select(
                Release {
                    draft: true,
                    ..release()
                },
                &current
            )
            .is_none()
        );
        assert!(
            select(
                Release {
                    prerelease: true,
                    ..release()
                },
                &current
            )
            .is_none()
        );
        for tag in ["v0.11.0-beta.1", "v0.10.0+build", "v0.10.0/../x", "v0.11.0"] {
            assert!(
                select(
                    Release {
                        tag_name: tag.into(),
                        ..release()
                    },
                    &current
                )
                .is_none()
            );
        }
    }

    #[test]
    fn requires_bounded_installer_with_digest() {
        for change in [
            |a: &mut Asset| a.size = MAX_SIZE + 1,
            |a: &mut Asset| a.digest = None,
            |a: &mut Asset| a.digest = Some("sha256:bad".into()),
            |a: &mut Asset| a.name = "other.exe".into(),
        ] {
            let mut r = release();
            change(&mut r.assets[0]);
            assert!(select(r, &Version::new(0, 1, 0)).is_none());
        }
    }

    #[test]
    #[ignore = "Reads public GitHub release metadata"]
    fn github_metadata() {
        let version = Version::parse(env!("CARGO_PKG_VERSION")).unwrap();
        let update = latest(&version).unwrap();
        assert!(update.is_none_or(|u| u.version > version));
    }

    #[test]
    #[ignore = "Downloads the public installer into memory without running it"]
    fn github_download() {
        let u = latest(&Version::new(0, 0, 0)).unwrap().unwrap();
        assert!(u.download().unwrap().starts_with(b"MZ"));
    }
}
