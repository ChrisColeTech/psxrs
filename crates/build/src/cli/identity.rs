use crate::constants::{identity as words, out, relink};
use std::sync::OnceLock;

static IDENTITY: OnceLock<Result<String, String>> = OnceLock::new();

/// Hash the selected process image, not a guessed dist/target path. Cached for status/F5.
pub fn text() -> Result<&'static str, String> {
    IDENTITY
        .get_or_init(|| {
            let path = std::env::current_exe().map_err(|error| error.to_string())?;
            let hash = crate::lift::hash_file(&path).map_err(|error| error.to_string())?;
            let value = serde_json::json!({
                "host_path": path,
                "host_sha256": hash,
                "source_revision": words::REVISION.unwrap_or(words::UNRECORDED),
                "source_dirty": words::DIRTY.unwrap_or(words::UNRECORDED),
                "protocol": relink::PROTOCOL,
                "code": relink::CODE,
            });
            serde_json::to_string(&value).map_err(|error| error.to_string())
        })
        .as_ref()
        .map(String::as_str)
        .map_err(Clone::clone)
}

pub fn run() -> i32 {
    match text() {
        Ok(text) => {
            println!("{text}");
            out::EXIT_OK
        }
        Err(error) => {
            eprintln!("{error}");
            out::EXIT_FAILED
        }
    }
}
