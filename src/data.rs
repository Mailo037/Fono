use anyhow::{Context, Result, ensure};
use std::path::PathBuf;

/// Shared by all builds for this Windows user. Never fall back to the working directory.
pub fn folder() -> Result<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA")?);
    ensure!(base.is_absolute(), "LOCALAPPDATA");
    Ok(base.join("Fono"))
}
