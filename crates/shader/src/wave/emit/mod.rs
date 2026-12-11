//! SPIR-V for the wave model: the module's interface (`setup.rs`), its superstep loop
//! (`skeleton.rs`), and each instruction family's semantics.

mod atomic_wave;
mod binary64;
mod binary64_add;
mod binary64_calls;
mod binary64_convert;
mod binary64_fma;
mod binary64_msb;
mod binary64_mul;
mod binary64_ops;
mod binary64_pre;
mod binary64_rcp;
mod binary64_round;
mod binary64_shift;
mod binary64_to_f32;
mod binary64_wide;
mod binary64_wide_bits;
mod binary64_wide_round;
mod buffer;
mod compare;
mod core;
mod cube;
mod element_bits;
mod enter;
mod flow;
mod format_io;
mod formats;
mod guest;
mod guest_calls;
mod guest_log;
mod image;
mod image_bind;
mod image_degamma;
mod image_offset;
mod image_order;
mod lanes;
mod lds;
mod lds_wave;
mod modifiers;
mod operands;
mod order;
mod packed;
mod scalar;
mod scalar_k;
mod scalar_one;
mod scalar_wide;
mod setup;
mod skeleton;
mod smem;
mod vector;
mod vector_float;
mod vector_more;

use std::collections::HashMap;

use rspirv::binary::Assemble;
use rspirv::dr::Builder;
use rspirv::spirv::Word;

use super::entry::WaveEntry;
use super::facts::Facts;
use super::images::ImagePlan;
use super::plan::Plan;
use crate::model::{Error, Instruction};

pub(super) use setup::{Io, Types};

/// The invocation's place: its wave in the group, its invocation in the subgroup, its lane in
/// the wave, `1 << sub`, and whether it is in the wave's high half (the odd subgroup).
#[derive(Clone, Copy, Default)]
pub(super) struct Lane {
    pub wave: Word,
    pub sub: Word,
    pub lane: Word,
    pub bit: Word,
    pub upper: Word,
}

/// The Function variables that hold the wave's registers and the superstep state.
#[derive(Default)]
pub(super) struct Vars {
    pub sgpr: Vec<Word>,
    pub vgpr: Vec<Word>,
    pub vcc: [Word; 2],
    pub exec: [Word; 2],
    pub m0: Word,
    pub scc: Word,
    pub pc: Word,
    pub state: Word,
    pub step: Word,
    pub barriers: Word,
    pub dirty: Word,
    /// The wave's stores so far (`order.rs`), and a lane's collision while ordering one.
    pub stores: Word,
    pub collides: Word,
}

pub(super) struct Emitter<'a> {
    pub b: Builder,
    pub ty: Types,
    pub io: Io,
    pub var: Vars,
    pub lane: Lane,
    pub glsl: Word,
    constants: HashMap<(Word, u32), Word>,
    pub u64_constants: HashMap<u64, Word>,
    pub pre: binary64_pre::Pre,
    pub f64calls: binary64_calls::Binary64Calls,
    pub instructions: &'a [Instruction],
    pub facts: &'a Facts,
    pub entry: WaveEntry,
    /// The instruction being emitted, for refusals.
    pub at: usize,
    calls: guest_calls::GuestCalls,
    /// How deep in `when` blocks the code being written is, and whether this lane is active
    /// as worked out at depth 0 since `EXEC` last changed (it dominates what follows).
    depth: u32,
    active_now: Option<Word>,
    /// The program's images (`wave/images.rs`), and each slot's variables (`image.rs`).
    pub images: &'a ImagePlan,
    pub image_vars: Vec<image_bind::SlotVars>,
    /// The device rounds each float operation alone (`ShaderRegisters::rounds_each_operation`).
    pub rounds_each_operation: bool,
}

/// Emits the module: its words, whether it uses the GDS, and its workgroup bytes.
pub(super) fn emit(
    instructions: &[Instruction],
    (facts, images): (&Facts, &ImagePlan),
    plan: &Plan,
    (entry, rounds_each_operation): (&WaveEntry, bool),
) -> Result<(Vec<u32>, bool, u32), Error> {
    let uses_gds = (facts.names.iter()).any(|name| ["ds_append", "ds_consume"].contains(&&**name));
    let vgprs = operands::vgpr_count(instructions);
    let mut b = Builder::new();
    let (ty, glsl) = setup::types(&mut b);
    let pre = binary64_pre::pre(&mut b, &ty);
    let mut emitter = Emitter {
        b,
        ty,
        io: Io::default(),
        var: Vars::default(),
        lane: Lane::default(),
        glsl,
        constants: HashMap::new(),
        u64_constants: HashMap::new(),
        pre,
        f64calls: binary64_calls::Binary64Calls::default(),
        instructions,
        facts,
        entry: *entry,
        at: 0,
        calls: guest_calls::GuestCalls::default(),
        depth: 0,
        active_now: None,
        images,
        image_vars: Vec::new(),
        rounds_each_operation,
    };
    let shared = emitter.declare(uses_gds)?;
    emitter.declare_images();
    emitter.guest_functions()?;
    emitter.binary64_functions()?;
    emitter.main(plan, vgprs)?;
    Ok((emitter.b.module().assemble(), uses_gds, shared))
}
