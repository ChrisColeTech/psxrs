//! A wave-model module through the module store (`services/module_store.rs`). The store's key
//! is what the dispatch's own cache keys a module by (`compute_state::Key`: the code, the group
//! size and `COMPUTE_PGM_RSRC2`), and a second compile's texel numbers and image shapes: the
//! whole binary's `Debug` text without its user data, which the dispatch's cache already
//! takes for a run-time value, under the translator version. Its time is a program's
//! (`Phase::Programs`), as a draw's compile is.

use shader::{ShaderBinary, UserReads, WaveModule, compile_wave};

use crate::constants::cache::KIND_WAVE_MODULE;
use crate::formats::module_codec::{decode_wave, encode_wave};
use crate::model::cache_record::key_of;
use crate::services::module_store::ModuleStore;
use crate::services::phases::{Phase, module_translated, timed};

/// Names a wave module in the store.
const KIND_TAG: &[u8] = b"gfx7 wave module";

fn store_key(binary: &ShaderBinary, resources: u32) -> [u8; 32] {
    let mut binary = binary.clone();
    binary.registers.user_sgprs.clear();
    binary.registers.user_reads = UserReads::default();
    let text = format!("{binary:?}");
    key_of(&[KIND_TAG, &resources.to_le_bytes(), text.as_bytes()])
}

fn compiled(binary: &ShaderBinary, resources: u32) -> Result<WaveModule, shader::Error> {
    module_translated();
    compile_wave(binary, resources)
}

/// The store's module when it holds one, else compiled (and kept when the compile succeeds).
pub(super) fn compile(
    store: Option<&ModuleStore>,
    binary: &ShaderBinary,
    resources: u32,
) -> Result<WaveModule, shader::Error> {
    timed(Phase::Programs, || {
        let Some(store) = store else {
            return compiled(binary, resources);
        };
        let name = store_key(binary, resources);
        if let Some(bytes) = store.fetch(KIND_WAVE_MODULE, name) {
            match decode_wave(&bytes) {
                Ok(module) => return Ok(module),
                Err(why) => eprintln!("module store: a wave module not read: {why}"),
            }
        }
        let module = compiled(binary, resources)?;
        if let Err(error) = store.keep(KIND_WAVE_MODULE, name, &encode_wave(&module)) {
            eprintln!("module store: a wave module not kept: {error}");
        }
        Ok(module)
    })
}
