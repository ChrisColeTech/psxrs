//! The gfx7 wave model (docs/waves/M7.md §12): a compute program compiled the way GCN runs it.
//!
//! - A 64-lane wave runs as two 32-lane subgroups of one workgroup; a Vulkan workgroup holds
//!   the GCN group's waves, 64 invocations each.
//! - The scalar state (SGPRs, `EXEC`, `VCC`, `SCC`, `M0`) is wave-uniform: every invocation of
//!   a wave holds the same words and computes them alike, and a word made from the lanes (a
//!   compare's mask, `v_readfirstlane_b32`, `v_readlane_b32`, `ds_append`) is exchanged
//!   between the two halves through workgroup memory (`plan.rs`).
//! - Every branch is taken on that state, so control flow is the wave's. The program runs as
//!   supersteps: in each, every wave runs segments of its program until it needs an exchange,
//!   an `s_barrier` or its end, then the whole workgroup meets at one barrier in uniform
//!   control flow (`emit/skeleton.rs`).
//! - Vector divergence is `EXEC` masking: an inactive lane runs the code, and its writes are
//!   dropped.
//! - Memory is the guest's, read and written by address through a page table
//!   (`constants::wave`), so no address needs proving before a run.

mod descriptor_reads;
mod emit;
mod entry;
mod facts;
mod facts_uses;
mod image_paths;
mod images;
mod plan;

pub use descriptor_reads::{DescriptorKind, DescriptorRead};
pub(crate) use descriptor_reads::{descriptor_reads, image_paths};
pub use entry::WaveEntry;
pub use images::WaveImage;

use crate::formats;
use crate::model::{Error, Generation, ShaderBinary, ShaderStage, TexelNumber};

/// A compiled gfx7 compute program and what its dispatch needs.
#[derive(Clone, Debug)]
pub struct WaveModule {
    pub spirv: Vec<u32>,
    pub entry: WaveEntry,
    /// The module uses the Global Data Share binding.
    pub uses_gds: bool,
    /// Workgroup memory the module declares: the LDS and the exchange words.
    pub shared_bytes: u32,
    /// The textures and samplers the dispatch binds, by slot (`wave_layout::PARAM_*`).
    pub images: Vec<WaveImage>,
    /// Some instruction writes guest memory by address (`constants::wave::MEMORY_WRITES`).
    pub writes_memory: bool,
}

impl WaveModule {
    /// Invocations per Vulkan workgroup: whole waves.
    pub fn invocations(&self) -> u32 {
        self.entry.waves() * crate::constants::wave::WAVE_LANES
    }
}

/// Compiles a gfx7 compute program with `COMPUTE_PGM_RSRC2` = `resources` under the wave
/// model, or refuses it by name (the instruction's byte and mnemonic).
pub fn compile_wave(binary: &ShaderBinary, resources: u32) -> Result<WaveModule, Error> {
    if binary.generation != Generation::Gfx7 || binary.stage != ShaderStage::Compute {
        let text = "the wave model takes gfx7 compute programs only";
        return Err(Error::Dispatch(text.into()));
    }
    let entry = WaveEntry::of(resources, binary.registers.workgroup_size)?;
    let instructions = formats::decode_program(binary)?;
    let facts = facts::Facts::of(&instructions, &binary.code)?;
    let mut images = images::ImagePlan::of(&instructions, &facts, entry.user_sgprs)?;
    let registers = &binary.registers;
    for image in &mut images.images {
        let numbers = registers.texel_numbers.iter();
        let mut listed = numbers.filter(|(binding, _)| *binding == image.binding);
        image.number = listed
            .next()
            .map_or(TexelNumber::Float, |(_, number)| *number);
        let shapes = registers.image_shapes.iter();
        if let Some((_, shape)) = shapes.into_iter().find(|(at, _)| *at == image.binding) {
            image.shape = *shape;
        }
    }
    let writes = crate::constants::wave::MEMORY_WRITES;
    let writes_memory =
        (facts.names.iter()).any(|name| writes.iter().any(|start| name.starts_with(start)));
    let plan = plan::Plan::of(&instructions, &facts)?;
    let both = (&facts, &images);
    let rounded = registers.rounds_each_operation;
    let (spirv, uses_gds, shared_bytes) =
        emit::emit(&instructions, both, &plan, (&entry, rounded))?;
    Ok(WaveModule {
        spirv,
        entry,
        uses_gds,
        shared_bytes,
        images: images.images,
        writes_memory,
    })
}
