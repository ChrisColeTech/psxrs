//! The free-space check of a save directory that is about to be created: the blocks asked
//! for must fit the host volume the saves live on.
//! reference-matched: shadPS4Plus `save_data/savedata.cpp:438-450` (the request is the blocks
//! times 32,768 bytes against the volume's available bytes; short of it, the missing blocks
//! are written to the mount result and the answer is `NO_SPACE_FS`), `:232-243` (the mount
//! result: the 16-byte mount point, then the required blocks), `savedata_error.h:17`.

use super::Saves;
use super::param::BLOCK_BYTES;
use crate::{Args, RegistryError};

const NO_SPACE_FS: u64 = 0x809f_000a;
const RESULT_REQUIRED_BLOCKS: u64 = 16;

/// The answer when the saves' volume cannot hold `blocks` more, after writing how many are
/// missing to the mount result at `result`; None when they fit.
pub(crate) fn short(
    args: &dyn Args,
    saves: &Saves,
    result: u64,
    blocks: u64,
) -> Result<Option<u64>, RegistryError> {
    let root = &saves.folder.root;
    std::fs::create_dir_all(root)
        .map_err(|error| super::failed("sceSaveDataMount", root, error))?;
    let available = (saves.free_bytes)(root)?;
    let requested = blocks.saturating_mul(BLOCK_BYTES);
    if requested <= available {
        return Ok(None);
    }
    let missing = (requested - available) / BLOCK_BYTES;
    args.write_memory(result + RESULT_REQUIRED_BLOCKS, &missing.to_le_bytes())?;
    Ok(Some(NO_SPACE_FS))
}
