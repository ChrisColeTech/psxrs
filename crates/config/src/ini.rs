use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

const DEFAULT_WIDTH: u32 = 1280;
const DEFAULT_HEIGHT: u32 = 720;
const MIN_SIZE: u32 = 320;
const MAX_SIZE: u32 = 16_384;
const SECTION: &str = "[window]";

/// P1's complete per-game configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            fullscreen: false,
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
        let temp = temporary_path(path)?;
        let result = write_temp(self, &temp).and_then(|()| {
            std::fs::rename(&temp, path).map_err(|error| Error::io(path, "atomic rename", error))
        });
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }
}

fn parse(path: &Path, text: &str) -> Result<Config, Error> {
    let mut width = None;
    let mut height = None;
    let mut fullscreen = None;
    let mut section = false;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line == SECTION && !section {
            section = true;
            continue;
        }
        if !section || line.starts_with('[') {
            return Err(Error::syntax(path, index + 1, "section"));
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| Error::syntax(path, index + 1, "assignment"))?;
        match key.trim() {
            "width" if width.is_none() => width = Some(number(path, "width", value)?),
            "height" if height.is_none() => height = Some(number(path, "height", value)?),
            "fullscreen" if fullscreen.is_none() => fullscreen = Some(boolean(path, value)?),
            key => return Err(Error::syntax(path, index + 1, key)),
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

fn temporary_path(path: &Path) -> Result<PathBuf, Error> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::value(path, "path", "has no UTF-8 file name"))?;
    Ok(path.with_file_name(format!(".{name}.tmp")))
}

fn write_temp(config: &Config, path: &Path) -> Result<(), Error> {
    let text = format!(
        "{SECTION}\nwidth={}\nheight={}\nfullscreen={}\n",
        config.width, config.height, config.fullscreen
    );
    let mut file = std::fs::File::create(path).map_err(|error| Error::io(path, "create", error))?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| Error::io(path, "write and sync", error))
}

impl Error {
    fn io(path: &Path, field: &str, error: std::io::Error) -> Self {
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
