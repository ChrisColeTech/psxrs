//! One record of the module store (`services/module_store.rs`), as its file holds it:
//!
//! | bytes | field |
//! |---|---|
//! | 8 | magic `PSXRSMC1` |
//! | 4 | layout (`RECORD_FORMAT`) |
//! | 4 | what it holds (`KIND_*`) |
//! | 32 | the translator version it was made by |
//! | 32 | its key |
//! | 8 | the payload's length |
//! | 32 | the payload's SHA-256 |
//! | n | the payload |
//!
//! A record is used only when every field matches what is asked for and the payload is whole
//! and hashes to what it says; anything else is refused with the reason, and rebuilt.

use sha2::{Digest, Sha256};

use crate::constants::cache::{RECORD_FORMAT, RECORD_MAGIC};

const HEADER_BYTES: usize = 8 + 4 + 4 + 32 + 32 + 8 + 32;

/// What a record must have been made for: its kind, the translator version and its key.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RecordName {
    pub kind: u32,
    pub version: [u8; 32],
    pub key: [u8; 32],
}

/// The SHA-256 of `parts`, each preceded by its length, so no two lists of parts share one.
pub fn key_of(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// The file's bytes for `payload`.
pub fn wrap(name: &RecordName, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER_BYTES + payload.len());
    bytes.extend_from_slice(RECORD_MAGIC);
    bytes.extend_from_slice(&RECORD_FORMAT.to_le_bytes());
    bytes.extend_from_slice(&name.kind.to_le_bytes());
    bytes.extend_from_slice(&name.version);
    bytes.extend_from_slice(&name.key);
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&Sha256::digest(payload));
    bytes.extend_from_slice(payload);
    bytes
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// What the file says it is, without checking its payload (`unwrap` does).
pub fn name_of(bytes: &[u8]) -> Result<RecordName, String> {
    if bytes.len() < HEADER_BYTES {
        let length = bytes.len();
        return Err(format!("{length} bytes, shorter than a record's header"));
    }
    if &bytes[..8] != RECORD_MAGIC {
        return Err("not a psxrs module record (magic)".to_owned());
    }
    let format = word(bytes, 8);
    if format != RECORD_FORMAT {
        return Err(format!(
            "layout {format} (this build reads {RECORD_FORMAT})"
        ));
    }
    let mut version = [0u8; 32];
    version.copy_from_slice(&bytes[16..48]);
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes[48..80]);
    Ok(RecordName {
        kind: word(bytes, 12),
        version,
        key,
    })
}

/// The payload of a record made for `name`, or why it must not be used.
pub fn unwrap<'a>(name: &RecordName, bytes: &'a [u8]) -> Result<&'a [u8], String> {
    let found = name_of(bytes)?;
    if found.kind != name.kind {
        return Err(format!("holds kind {}, not {}", found.kind, name.kind));
    }
    if found.version != name.version {
        return Err("made by another translator version".to_owned());
    }
    if found.key != name.key {
        return Err("made for another key".to_owned());
    }
    let mut length = [0u8; 8];
    length.copy_from_slice(&bytes[80..88]);
    let payload = &bytes[HEADER_BYTES..];
    let said = u64::from_le_bytes(length);
    if said != payload.len() as u64 {
        let held = payload.len();
        return Err(format!(
            "says {said} payload bytes and holds {held} (cut short?)"
        ));
    }
    if Sha256::digest(payload).as_slice() != &bytes[88..120] {
        return Err("its payload does not match its hash".to_owned());
    }
    Ok(payload)
}

#[cfg(test)]
#[path = "tests/cache_record.rs"]
mod tests;
