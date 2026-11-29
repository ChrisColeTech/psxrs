use std::path::Path;

use sha2::{Digest, Sha256};

use super::model::LiftError;

pub fn bytes(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn file(path: &Path) -> Result<String, LiftError> {
    Ok(bytes(&std::fs::read(path)?))
}
