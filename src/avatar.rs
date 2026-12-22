//! Pictures the user chooses for profiles.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Large enough for the settings at 200 percent.
const SIDE: u32 = 96;
const MAX_BYTES: u64 = 32 * 1024 * 1024;
pub const FORMATS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Icon {
    #[default]
    Person,
    /// One of Fono's own symbols. An unknown name shows the person.
    Symbol(String),
    /// A small copy in Fono's own folder.
    Image(PathBuf),
}

/// Keeps a small square copy, so the original may move or be deleted.
pub fn import(path: &Path) -> Result<Icon> {
    import_to(path, &crate::data::folder()?.join("Icons"))
}

fn import_to(path: &Path, folder: &Path) -> Result<Icon> {
    use sha2::{Digest, Sha256};
    ensure!(std::fs::metadata(path)?.len() <= MAX_BYTES, "32 MiB");
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let picture = reader.decode()?.resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Triangle);
    let mut data = std::io::Cursor::new(Vec::new());
    picture.to_rgba8().write_to(&mut data, image::ImageFormat::Png)?;
    let data = data.into_inner();
    let name: String = Sha256::digest(&data).iter().take(12).map(|b| format!("{b:02x}")).collect();
    std::fs::create_dir_all(folder)?;
    let target = folder.join(name).with_extension("png");
    std::fs::write(&target, data).context("Icons")?;
    Ok(Icon::Image(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_small_square_copy() {
        let dir = std::env::current_dir().unwrap().join("target").join(format!("icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("wide.png");
        image::RgbaImage::from_pixel(400, 100, image::Rgba([200, 10, 10, 255])).save(&source).unwrap();
        let Icon::Image(copy) = import_to(&source, &dir.join("Icons")).unwrap() else { panic!() };
        assert_eq!(image::image_dimensions(&copy).unwrap(), (SIDE, SIDE));
        assert_eq!(import_to(&source, &dir.join("Icons")).unwrap(), Icon::Image(copy));
        let text = dir.join("text.png");
        std::fs::write(&text, "no picture").unwrap();
        assert!(import_to(&text, &dir.join("Icons")).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
