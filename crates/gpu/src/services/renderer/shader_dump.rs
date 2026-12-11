//! **Diagnostic, never for play.** With `PSXRS_DIAG_SHADER_SPIRV` naming a folder, every gfx7
//! draw program the renderer compiles is written there once, as `<hash>-<stage>.spv`, so the
//! exact module a driver hangs on can be disassembled. Nothing is written without the variable.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

const DUMP: &str = "PSXRS_DIAG_SHADER_SPIRV";

fn seen() -> &'static Mutex<HashSet<String>> {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Writes `spirv` the first time `hash` is met for `stage`, when the variable is set.
pub(super) fn dump(hash: u64, stage: &str, spirv: &[u32]) {
    let Some(folder) = std::env::var_os(DUMP) else {
        return;
    };
    let name = format!("{hash:016x}-{stage}");
    let Ok(mut seen) = seen().lock() else {
        return;
    };
    if !seen.insert(name.clone()) {
        return;
    }
    let folder = std::path::Path::new(&folder);
    let bytes: Vec<u8> = spirv.iter().flat_map(|word| word.to_le_bytes()).collect();
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{name}.spv")), bytes);
}
