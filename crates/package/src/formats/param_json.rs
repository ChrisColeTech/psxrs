//! Pure `param.json` parsing (docs/02 section 2.10): the title id, the content id, the content
//! version, and the localized title (the default language's `titleName`). `serde_json` is the
//! one dependency addition docs/00 section 1 allows for this file.

use serde_json::Value;

use crate::model::error::{Error, Reason};

/// The fields a PS5 probe needs from `param.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamJson {
    pub title_id: String,
    pub title: String,
    pub version: String,
    pub content_id: String,
}

/// The title's `userDefinedParam<id>` integer, or none when it defines none; a value that is not
/// a 32-bit integer is an error naming the key. reference-matched: rps5e
/// `ps5hle/app_content.rs:51-60` (the key; ids 1 to 4).
pub fn user_parameter(file: &str, bytes: &[u8], id: u64) -> Result<Option<u32>, Error> {
    integer(file, bytes, &format!("userDefinedParam{id}"))
}

/// The title's top-level integer `key` (`downloadDataSize`, in MiB, ...), or none when it has
/// none; a value that is not a 32-bit integer is an error naming the key.
pub fn integer(file: &str, bytes: &[u8], key: &str) -> Result<Option<u32>, Error> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::new(file, 0, "JSON", Reason::NotASource))?;
    let Some(field) = value.get(key) else {
        return Ok(None);
    };
    let fits = |number: &i64| (i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(number);
    match field.as_i64().filter(fits) {
        Some(number) => Ok(Some(number as u32)),
        None => Err(Error::new(file, 0, key, Reason::NotASource)),
    }
}

/// Parses the fields out of `param.json`'s bytes. Every inconsistency is an error naming the
/// field; nothing is defaulted.
pub fn parse(file: &str, offset: u64, bytes: &[u8]) -> Result<ParamJson, Error> {
    let bad = |field: &str| Error::new(file, offset, field, Reason::NotASource);
    let value: Value = serde_json::from_slice(bytes).map_err(|_| bad("JSON"))?;
    let field_str = |name: &str| -> Result<String, Error> {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| Error::new(file, offset, name, Reason::NotASource))
    };
    let title_id = field_str("titleId")?;
    let content_id = field_str("contentId")?;
    let version = field_str("contentVersion")?;
    let localized = value
        .get("localizedParameters")
        .ok_or_else(|| Error::new(file, offset, "localizedParameters", Reason::NotASource))?;
    let default_language = localized
        .get("defaultLanguage")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::new(file, offset, "defaultLanguage", Reason::NotASource))?;
    let title = localized
        .get(default_language)
        .and_then(|language| language.get("titleName"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| Error::new(file, offset, "titleName", Reason::NotASource))?;
    Ok(ParamJson {
        title_id,
        title,
        version,
        content_id,
    })
}
