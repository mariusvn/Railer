//! Content files: reading, versions and validation. Files are RON and start with a version number.

pub mod consist;
pub mod imported_scenery;
pub mod route;
pub mod scenery;
pub mod signalling;
pub mod track;
pub mod vehicle;

use std::path::Path;

use anyhow::{Context, bail, ensure};
use ron::extensions::Extensions;
use serde::Deserialize;
use serde::de::DeserializeOwned;

#[derive(Deserialize)]
struct FileVersion {
    version: u32,
}

/// The current version of a kind of file. A format change raises `VERSION` and converts the
/// previous one in `parse_version`.
pub trait ContentFile: Sized {
    const VERSION: u32;

    fn parse_version(version: u32, text: &str) -> anyhow::Result<Self>;

    /// Names the faulty element and field.
    fn validate(&self) -> anyhow::Result<()>;
}

pub fn read_file<T: ContentFile>(path: &Path) -> anyhow::Result<T> {
    std::fs::read_to_string(path)
        .map_err(anyhow::Error::from)
        .and_then(|text| parse(&text))
        .with_context(|| format!("invalid file {}", path.display()))
}

pub fn parse<T: ContentFile>(text: &str) -> anyhow::Result<T> {
    let FileVersion { version } = from_ron(text)?;
    if version == 0 || version > T::VERSION {
        bail!(
            "version: this game reads versions 1 to {}, got {version}",
            T::VERSION
        );
    }
    let content = T::parse_version(version, text)?;
    content.validate()?;
    Ok(content)
}

fn from_ron<T: DeserializeOwned>(text: &str) -> anyhow::Result<T> {
    ron::Options::default()
        .with_default_extension(Extensions::IMPLICIT_SOME | Extensions::UNWRAP_VARIANT_NEWTYPES)
        .from_str(text)
        .map_err(|error| anyhow::anyhow!("line {}: {}", error.span.start.line, error.code))
}

fn ensure_finite(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(value.is_finite(), "{name}: expected a finite number");
    Ok(())
}

pub(crate) fn ensure_not_negative(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.is_finite() && value >= 0.0,
        "{name}: expected 0 or a number above it, got {value}"
    );
    Ok(())
}

pub(crate) fn ensure_positive(name: &str, value: f64) -> anyhow::Result<()> {
    ensure!(
        value.is_finite() && value > 0.0,
        "{name}: expected a number above 0, got {value}"
    );
    Ok(())
}
