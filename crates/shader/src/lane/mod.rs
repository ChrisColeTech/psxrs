//! The lane path (docs/16 §6.1, docs/waves/W1c.md): a gfx7 compute program translated one GCN
//! lane per invocation, its wave of 64 two subgroups of 32 whose cross-lane reads meet in
//! workgroup memory in uniform control flow, its V#s and T#s bound at dispatch time
//! (`DispatchModule::lane_inputs`) instead of walked through a page table.
//!
//! The translation is the checked path's (`compile_dispatch`); what differs is the run: no
//! dispatch proofs, buffers bound in place in imported guest memory, images bound as the draws
//! bind them. Behind `PSXRS_DIAG_LANE_PATH` (`crates/gpu`); the wave model is the fallback.

mod reads;

pub use reads::{DescriptorKind, DescriptorRead, dispatch_reads};

use crate::model::{DispatchModule, Error, Generation, ShaderBinary, ShaderStage};

/// Compiles a gfx7 compute program for the lane path, or refuses it by name (the byte and the
/// mnemonic of what has no rule).
pub fn compile_lane(binary: &ShaderBinary) -> Result<DispatchModule, Error> {
    if binary.generation != Generation::Gfx7 || binary.stage != ShaderStage::Compute {
        let text = "the lane path takes gfx7 compute programs only";
        return Err(Error::Dispatch(text.into()));
    }
    crate::compile_dispatch(binary)
}
