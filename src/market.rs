//! Sounds from uwupad.me and myinstants.com: browse, preview and download.
use crate::{clips, lang::t};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Uwupad,
    Myinstants,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Uwupad => "uwupad",
            Source::Myinstants => "myinstants",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub title: String,
    pub audio: String,
}

pub const PAGE: usize = 30;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const UWU_CDN: &str = "https://cdn.uwupad.me/";
const INSTANTS: &str = "https://www.myinstants.com";

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Fono")
            .build()
            .into()
    })
}

fn offline<E>(_: E) -> anyhow::Error {
    anyhow::anyhow!(t(
        "Keine Verbindung zur Seite.",
        "Could not reach the site."
    ))
}

fn text(request: ureq::RequestBuilder<ureq::typestate::WithoutBody>) -> Result<String> {
    request
        .call()
        .map_err(offline)?
        .body_mut()
        .read_to_string()
        .map_err(offline)
}

#[derive(Deserialize)]
struct UwuList {
    data: Vec<UwuSound>,
}

#[derive(Deserialize)]
struct UwuSound {
    id: u64,
    title: String,
    extension: String,
    original_id: Option<u64>,
}

impl UwuSound {
    fn sound(self) -> Sound {
        Sound {
            title: self.title.trim().to_owned(),
            audio: format!(
                "{UWU_CDN}{}.{}",
                self.original_id.unwrap_or(self.id),
                self.extension
            ),
        }
    }
}

/// Popular sounds, or search results when `query` is not empty.
pub fn browse(source: Source, query: &str, page: usize) -> Result<Vec<Sound>> {
    let query = query.trim();
    match source {
        Source::Uwupad => {
            let offset = (page * PAGE).to_string();
            let request = if query.is_empty() {
                agent()
                    .get("https://uwupad.me/api/sounds/")
                    .query("tab", "popular")
            } else {
                agent()
                    .get("https://uwupad.me/api/search")
                    .query("query", query)
            }
            .query("v3", "true")
            .query("limit", PAGE.to_string())
            .query("offset", offset);
            let list: UwuList = serde_json::from_str(&text(request)?).map_err(offline)?;
            Ok(list.data.into_iter().map(UwuSound::sound).collect())
        }
        Source::Myinstants => {
            let request = if query.is_empty() {
                agent().get(format!("{INSTANTS}/en/trending/"))
            } else {
                agent()
                    .get(format!("{INSTANTS}/en/search/"))
                    .query("name", query)
            }
            .query("page", (page + 1).to_string());
            Ok(scrape(&text(request)?))
        }
    }
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &text[text.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

fn unescape(text: &str) -> String {
    text.replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

fn instant_audio(path: &str) -> Option<String> {
    (path.starts_with("/media/sounds/") && !path.contains(['"', '<', '>', ' ']))
        .then(|| format!("{INSTANTS}{path}"))
}

/// Reads the sound buttons of a myinstants list page.
fn scrape(html: &str) -> Vec<Sound> {
    html.split("class=\"instant\"")
        .skip(1)
        .filter_map(|block| {
            let audio = instant_audio(between(block, "play('", "'")?)?;
            let title = unescape(between(block, "class=\"instant-link link-secondary\">", "</a>")?);
            (!title.is_empty()).then_some(Sound { title, audio })
        })
        .collect()
}

fn title_from(audio: &str) -> String {
    let file = audio.rsplit('/').next().unwrap_or("Clip");
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    stem.replace(['_', '-'], " ").trim().to_owned()
}

/// True for links Fono can turn into a clip.
pub fn is_link(text: &str) -> bool {
    let text = text.trim();
    ["https://uwupad.me/", "https://www.uwupad.me/", UWU_CDN, "https://www.myinstants.com/", "https://myinstants.com/"]
        .iter()
        .any(|p| text.starts_with(p))
}

/// Turns a link from uwupad.me or myinstants.com into a sound.
pub fn resolve(link: &str) -> Result<Sound> {
    let link = link.trim().split(['#', '?']).next().unwrap_or("");
    let link = link.replace("://www.uwupad.me/", "://uwupad.me/").replace("://myinstants.com/", "://www.myinstants.com/");
    let unknown = || anyhow::anyhow!(t(
        "Nur Links von uwupad.me oder myinstants.com.",
        "Only links from uwupad.me or myinstants.com."
    ));
    ensure!(is_link(&link), unknown());
    if let Some(file) = link.strip_prefix(UWU_CDN) {
        ensure!(!file.is_empty() && !file.contains('/'), unknown());
        return Ok(Sound {
            title: title_from(file),
            audio: link.clone(),
        });
    }
    if let Some(path) = link.strip_prefix("https://uwupad.me/sound/") {
        let id: u64 = path.trim_end_matches('/').parse().map_err(|_| unknown())?;
        let body = text(agent().get(format!("https://uwupad.me/api/sounds/{id}")))?;
        let sound: UwuSound = serde_json::from_str(&body).map_err(offline)?;
        return Ok(sound.sound());
    }
    if let Some(path) = link.strip_prefix(INSTANTS) {
        if let Some(audio) = instant_audio(path) {
            return Ok(Sound {
                title: title_from(&audio),
                audio,
            });
        }
        if path.contains("/instant/") {
            let html = text(agent().get(link.as_str()))?;
            let audio = between(&html, "play('", "'")
                .and_then(instant_audio)
                .context(t("Kein Sound auf der Seite.", "No sound on that page."))?;
            let title = between(&html, "<h1 id=\"instant-page-title\">", "<")
                .map(unescape)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| title_from(&audio));
            return Ok(Sound { title, audio });
        }
    }
    Err(unknown())
}

fn extension(audio: &str) -> &'static str {
    let ext = audio.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    clips::FORMATS
        .iter()
        .find(|f| **f == ext)
        .copied()
        .unwrap_or("mp3")
}

fn bytes(sound: &Sound) -> Result<Vec<u8>> {
    ensure!(
        sound.audio.starts_with(UWU_CDN) || sound.audio.starts_with(INSTANTS),
        t("Unbekannte Quelle.", "Unknown source.")
    );
    let data = agent()
        .get(sound.audio.as_str())
        .call()
        .map_err(offline)?
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_vec()
        .map_err(|_| anyhow::anyhow!(t(
            "Download fehlgeschlagen oder größer als 64 MiB.",
            "Download failed or larger than 64 MiB."
        )))?;
    ensure!(!data.is_empty(), t("Datei ist leer.", "File is empty."));
    Ok(data)
}

/// Loads a sound into memory for the preview. Nothing is saved.
pub fn preview(sound: &Sound) -> Result<Arc<clips::Clip>> {
    clips::decode_bytes(bytes(sound)?, extension(&sound.audio))
}

/// Keep user downloads across upgrades and uninstall.
pub fn folder() -> Result<PathBuf> {
    Ok(crate::data::folder()?.join("Clips"))
}

fn file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_()!'".contains(c) { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(60)
        .collect();
    if name.is_empty() { "Clip".into() } else { name }
}

fn write_clip(dir: &Path, name: &str, ext: &str, data: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::{ErrorKind, Write};
    for n in 1.. {
        let path = dir.join(if n == 1 {
            format!("{name}.{ext}")
        } else {
            format!("{name} {n}.{ext}")
        });
        let mut file = match std::fs::File::create_new(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        if let Err(e) = file.write_all(data) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    unreachable!()
}

/// Saves the sound into the Clips folder and checks that it plays.
pub fn download(sound: &Sound) -> Result<(PathBuf, Arc<clips::Clip>)> {
    let data = bytes(sound)?;
    let ext = extension(&sound.audio);
    let clip = clips::decode_bytes(data.clone(), ext)?;
    let dir = folder()?;
    std::fs::create_dir_all(&dir)?;
    let path = write_clip(&dir, &file_name(&sound.title), ext, &data)
        .map_err(|_| anyhow::anyhow!(t("Clip konnte nicht gespeichert werden.", "Could not save the clip.")))?;
    Ok((path, clip))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_instant_buttons() {
        let html = r#"<div class="instant"><button onclick="play('/media/sounds/movie_1.mp3', 'loader-1', 'bruh')"></button>
            <a href="/en/instant/bruh/" class="instant-link link-secondary">BRUH &amp; Co</a></div>
            <div class="instant"><button onclick="play('https://evil.example/x.mp3', 'l', 'x')"></button>
            <a class="instant-link link-secondary">Bad</a></div>"#;
        assert_eq!(
            scrape(html),
            vec![Sound {
                title: "BRUH & Co".into(),
                audio: "https://www.myinstants.com/media/sounds/movie_1.mp3".into()
            }]
        );
    }

    #[test]
    fn knows_links_and_names() {
        assert!(is_link("https://uwupad.me/sound/4091"));
        assert!(is_link(" https://www.myinstants.com/en/instant/bruh/ "));
        assert!(!is_link("https://example.com/a.mp3"));
        assert!(resolve("https://example.com/a.mp3").is_err());
        let s = resolve("https://cdn.uwupad.me/4091.mp3").unwrap();
        assert_eq!(s.title, "4091");
        let s = resolve("https://www.myinstants.com/media/sounds/dry-fart.mp3").unwrap();
        assert_eq!(s.title, "dry fart");
        assert_eq!(file_name("a/b:c*?  d"), "a b c d");
        assert_eq!(file_name("???"), "Clip");
        assert_eq!(extension("x/y.WAV"), "wav");
        assert_eq!(extension("x/y"), "mp3");
    }

    #[test]
    #[ignore = "Needs the internet."]
    fn live_sites() {
        for source in [Source::Uwupad, Source::Myinstants] {
            let popular = browse(source, "", 0).unwrap();
            assert!(popular.len() >= 10, "{source:?}");
            let found = browse(source, "bruh", 0).unwrap();
            assert!(!found.is_empty(), "{source:?}");
            let clip = preview(&found[0]).unwrap();
            assert!(clip.samples.len() > 100);
        }
        assert_eq!(resolve("https://uwupad.me/sound/4091").unwrap().audio, "https://cdn.uwupad.me/4091.mp3");
        let s = resolve("https://www.myinstants.com/en/instant/bruh/").unwrap();
        assert_eq!(s.title, "BRUH");
        assert!(preview(&s).is_ok());
    }
}
