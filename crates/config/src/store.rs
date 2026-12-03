use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Config, Error, constants::SECTION};

static SERIAL: AtomicU64 = AtomicU64::new(0);

/// One-time migration copies the complete legacy document; the legacy file is read-only.
pub fn inherit(path: &Path, legacy: &Path) -> Result<(), Error> {
    if path.exists() || !legacy.is_file() {
        return Ok(());
    }
    Config::load(legacy)?;
    let bytes = std::fs::read(legacy).map_err(|error| Error::io(legacy, "read legacy", error))?;
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("ini.{}.{serial}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| Error::io(&temp, "create migration", error))?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::hard_link(&temp, path)
    })();
    let _ = std::fs::remove_file(&temp);
    match result {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            Err(Error::io(path, "migrate legacy", error))
        }
        _ => Ok(()),
    }
}

/// Preserve unknown sections, keys, comments and line endings when updating known fields.
pub fn save(config: &Config, path: &Path) -> Result<(), Error> {
    let old = match std::fs::read_to_string(path) {
        Ok(text) => {
            Config::load(path)?;
            text
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Error::io(path, "read before save", error)),
    };
    let text = merged(config, &old);
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("ini.{}.{serial}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| Error::io(&temp, "create", error))?;
    let result = (|| {
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| Error::io(&temp, "write and sync", error))?;
        drop(file);
        std::fs::rename(&temp, path).map_err(|error| Error::io(path, "atomic rename", error))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn merged(config: &Config, old: &str) -> String {
    let fields = [
        ("width", config.width.to_string()),
        ("height", config.height.to_string()),
        ("fullscreen", config.fullscreen.to_string()),
        ("fps_limit", config.fps_limit.to_string()),
    ];
    let newline = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let mut output = String::new();
    let mut section = false;
    let mut found = [false; 4];
    for raw in old.split_inclusive('\n') {
        let line = raw.trim();
        if line.starts_with('[') {
            if section {
                append_missing(&mut output, &fields, &mut found, newline);
            }
            section = line == SECTION;
        }
        let field = section.then(|| line.split_once('=')).flatten();
        let matched = field.and_then(|(key, _)| fields.iter().position(|(k, _)| *k == key.trim()));
        if let Some(index) = matched {
            found[index] = true;
            let equals = raw.find('=').unwrap_or(raw.len());
            output.push_str(&raw[..=equals]);
            let rest = &raw[equals + 1..];
            let start = rest.len() - rest.trim_start().len();
            output.push_str(&rest[..start]);
            output.push_str(&fields[index].1);
            let end = rest.find([';', '#', '\r', '\n']).unwrap_or(rest.len());
            let trailing = rest[..end].len() - rest[..end].trim_end().len();
            output.push_str(&rest[end - trailing..]);
        } else {
            output.push_str(raw);
        }
    }
    if old.is_empty() {
        output.push_str(SECTION);
        output.push_str(newline);
    }
    append_missing(&mut output, &fields, &mut found, newline);
    output
}

fn append_missing(
    output: &mut String,
    fields: &[(&str, String); 4],
    found: &mut [bool; 4],
    nl: &str,
) {
    for (index, (key, value)) in fields.iter().enumerate() {
        if !found[index] {
            if !output.ends_with('\n') {
                output.push_str(nl);
            }
            output.push_str(&format!("{key}={value}{nl}"));
            found[index] = true;
        }
    }
}
