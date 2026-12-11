//! **Diagnostic, never for play.** With `PSXRS_DIAG_COMPUTE_DUMP` naming a folder, each gfx7
//! compute program a dispatch reaches is written there once, as `<hash>.bin` (its code) and
//! `<hash>.txt` (the group size, `COMPUTE_PGM_RSRC2` and the user data of the first dispatch
//! that met it), so a refusal can be reproduced offline. Nothing is written without it.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

/// The environment variable naming the folder.
const DUMP: &str = "PSXRS_DIAG_COMPUTE_DUMP";

fn seen() -> &'static Mutex<HashSet<u64>> {
    static SEEN: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Writes the program the first time `hash` is met, when the variable is set.
pub(super) fn dump(hash: u64, code: &[u8], group: [u32; 3], resources: u32, user: &[u32]) {
    // Every dispatch comes here: the variable is read once.
    static FOLDER: OnceLock<Option<std::ffi::OsString>> = OnceLock::new();
    let Some(folder) = FOLDER.get_or_init(|| std::env::var_os(DUMP)) else {
        return;
    };
    let Ok(mut seen) = seen().lock() else {
        return;
    };
    if !seen.insert(hash) {
        return;
    }
    let folder = std::path::Path::new(folder);
    let mut text = format!("group {group:?}\nresources {resources:#010x}\nuser");
    for word in user {
        let _ = write!(text, " {word:#010x}");
    }
    text.push('\n');
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{hash:016x}.bin")), code);
    let _ = std::fs::write(folder.join(format!("{hash:016x}.txt")), text);
}
