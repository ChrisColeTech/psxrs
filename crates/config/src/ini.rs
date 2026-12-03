use std::fmt;
use std::path::{Path, PathBuf};

use crate::constants::*;

/// P1's complete per-game configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub fps_limit: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            fullscreen: false,
            fps_limit: HOST_FPS,
        }
    }
}

/// An ini failure with its path and offending field or operation.
#[derive(Debug)]
pub struct Error {
    path: PathBuf,
    field: String,
    detail: String,
}

impl Config {
    /// Missing files use defaults; present files must be complete and valid.
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(Error::io(path, "read", error)),
        };
        parse(path, &text)
    }

    /// Writes a complete ini to a sibling temporary file, syncs it, then renames it into place.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        validate(path, "width", self.width)?;
        validate(path, "height", self.height)?;
        if ![0, HOST_FPS].contains(&self.fps_limit) {
            return Err(Error::value(path, "fps_limit", CAP_ERROR));
        }
        crate::store::save(self, path)
    }
}

fn parse(path: &Path, text: &str) -> Result<Config, Error> {
    let mut width = None;
    let mut height = None;
    let mut fullscreen = None;
    let mut fps_limit = None;
    let mut section = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line == SECTION;
            continue;
        }
        if !section {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| Error::syntax(path, index + 1, "assignment"))?;
        let value = value.split([';', '#']).next().unwrap_or("").trim();
        match key.trim() {
            "width" if width.is_none() => width = Some(number(path, "width", value)?),
            "height" if height.is_none() => height = Some(number(path, "height", value)?),
            "fullscreen" if fullscreen.is_none() => fullscreen = Some(boolean(path, value)?),
            "fps_limit" if fps_limit.is_none() => {
                let cap = number(path, "fps_limit", value)?;
                if ![0, HOST_FPS].contains(&cap) {
                    return Err(Error::value(path, "fps_limit", CAP_ERROR));
                }
                fps_limit = Some(cap);
            }
            key @ ("width" | "height" | "fullscreen" | "fps_limit") => {
                return Err(Error::syntax(path, index + 1, key));
            }
            _ => {}
        }
    }
    let width = width.ok_or_else(|| Error::missing(path, "width"))?;
    let height = height.ok_or_else(|| Error::missing(path, "height"))?;
    validate(path, "width", width)?;
    validate(path, "height", height)?;
    Ok(Config {
        width,
        height,
        fullscreen: fullscreen.ok_or_else(|| Error::missing(path, "fullscreen"))?,
        fps_limit: fps_limit.unwrap_or(HOST_FPS),
    })
}

fn number(path: &Path, field: &str, value: &str) -> Result<u32, Error> {
    value
        .trim()
        .parse()
        .map_err(|_| Error::value(path, field, "expected an unsigned integer"))
}

fn boolean(path: &Path, value: &str) -> Result<bool, Error> {
    match value.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(Error::value(path, "fullscreen", "expected true or false")),
    }
}

fn validate(path: &Path, field: &str, value: u32) -> Result<(), Error> {
    if (MIN_SIZE..=MAX_SIZE).contains(&value) {
        Ok(())
    } else {
        Err(Error::value(path, field, "outside 320..16384"))
    }
}

impl Error {
    pub(crate) fn io(path: &Path, field: &str, error: std::io::Error) -> Self {
        Self::value(path, field, &error.to_string())
    }

    fn syntax(path: &Path, line: usize, field: &str) -> Self {
        Self::value(path, field, &format!("malformed line {line}"))
    }

    fn missing(path: &Path, field: &str) -> Self {
        Self::value(path, field, "missing")
    }

    fn value(path: &Path, field: &str, detail: &str) -> Self {
        Self {
            path: path.to_path_buf(),
            field: field.to_string(),
            detail: detail.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}: {}",
            self.path.display(),
            self.field,
            self.detail
        )
    }
}

impl std::error::Error for Error {}
