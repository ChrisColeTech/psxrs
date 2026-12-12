//! **Diagnostic, never for play** (docs/waves/DEV4-FL.md). With `PSXRS_DIAG_MODULE_SWAP` naming
//! a folder, each lane module a dispatch takes a pipeline for and each draw module a pipeline
//! is made from is written there once as `<name>.spv` (the first eight bytes of its words'
//! SHA-256, in hex), and when the folder holds `<name>.new.spv` those words are compiled in
//! its place. So one program can be run on the device with a hand-edited module, in the game
//! or from a record (`gpu/tests/diag_hot_pair.rs`), with every input it has there. A run
//! with a replacement keeps it in the module store like any module (a later boot builds a
//! pipeline for it that nothing takes). Nothing is read or written without the variable.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::model::cache_record::key_of;
use crate::model::words::words_of;

/// The environment variable naming the folder.
const SWITCH: &str = "PSXRS_DIAG_MODULE_SWAP";

/// The words to compile for a module of `spirv`: its own, or its replacement's.
pub(in crate::services::platform) fn swapped(spirv: &[u32]) -> Cow<'_, [u32]> {
    match std::env::var_os(SWITCH) {
        Some(folder) => swapped_in(Path::new(&folder), spirv),
        None => Cow::Borrowed(spirv),
    }
}

/// The module's file name in the folder, without its extension.
fn name_of(spirv: &[u32]) -> String {
    let bytes: Vec<u8> = spirv.iter().flat_map(|word| word.to_le_bytes()).collect();
    let key = key_of(&[&bytes]);
    key.iter().take(8).map(|it| format!("{it:02x}")).collect()
}

fn swapped_in<'a>(folder: &Path, spirv: &'a [u32]) -> Cow<'a, [u32]> {
    let name = name_of(spirv);
    let own: PathBuf = folder.join(format!("{name}.spv"));
    if !own.exists() {
        let bytes: Vec<u8> = spirv.iter().flat_map(|word| word.to_le_bytes()).collect();
        if let Err(error) =
            std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&own, bytes))
        {
            eprintln!("lane swap: {} not written: {error}", own.display());
        }
    }
    let new = folder.join(format!("{name}.new.spv"));
    match std::fs::read(&new) {
        Ok(bytes) if bytes.len() % 4 == 0 && !bytes.is_empty() => {
            eprintln!("lane swap: {name} replaced by {}", new.display());
            Cow::Owned(words_of(&bytes))
        }
        Ok(_) => {
            eprintln!("lane swap: {} is not whole words, left out", new.display());
            Cow::Borrowed(spirv)
        }
        Err(_) => Cow::Borrowed(spirv),
    }
}

#[cfg(test)]
#[path = "tests/wave_swap.rs"]
mod tests;
