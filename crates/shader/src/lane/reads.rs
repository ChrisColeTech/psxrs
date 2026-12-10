//! What a gfx7 compute dispatch can read, named without translating it: every descriptor its
//! instructions name, as a path into the dispatch's words. A record of a dispatch
//! (`PSXRS_DIAG_COMPUTE_RECORD`, docs/waves/W1c.md §2) reads these words as the dispatch would
//! and keeps the memory each V# and T# covers, so a program either translator refuses can
//! still be recorded.

pub use crate::wave::{DescriptorKind, DescriptorRead};

use crate::formats;
use crate::model::{Error, Generation, ShaderBinary, ShaderStage};

/// The descriptors `binary`'s instructions read, with `COMPUTE_PGM_RSRC2` = `resources`.
pub fn dispatch_reads(binary: &ShaderBinary, resources: u32) -> Result<Vec<DescriptorRead>, Error> {
    if binary.generation != Generation::Gfx7 || binary.stage != ShaderStage::Compute {
        let text = "a dispatch's reads are named for gfx7 compute programs only";
        return Err(Error::Dispatch(text.into()));
    }
    let instructions = formats::decode_program(binary)?;
    let group = binary.registers.workgroup_size;
    crate::wave::descriptor_reads(&instructions, &binary.code, resources, group)
}
