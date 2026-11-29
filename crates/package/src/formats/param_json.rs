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
