//! The gfx7 compute modules a device renderer keeps, and the run of one dispatch: compile the
//! program once per code and state, check it against the dispatch's memory, and run it on the
//! device, writing back the dwords it changed. This mirrors the gfx10 dispatch
//! (`services/gfx10/dispatch`) for the PS4's `DispatchDirect`.

use std::collections::HashMap;
use std::sync::Arc;

use shader::{DispatchMemory, DispatchModule, DispatchSize, Operation, OtherWork};
use shader::{ShaderBinary, Work, compile_dispatch};

use crate::model::Error;
use crate::services::platform::{Binding, Compute, Context, Kind, run_compute_buffers};

#[path = "compute_state_gds.rs"]
mod gds;

/// What makes two gfx7 dispatches run the same module: the program (its number, `Codes`), the
/// group size and the entry state (`COMPUTE_PGM_RSRC2`). User data is not a compile input.
pub(super) type Key = (u32, [u32; 3], u32);
/// What a wave module's images are, from their T#s, where the first compile didn't know: each
/// integer image's numbers (`ShaderRegisters::texel_numbers`) and each image's shape that
/// isn't its instructions' (`image_shapes`), by binding.
pub(super) type Numbers = (
    Vec<(u32, shader::TexelNumber)>,
    Vec<(u32, shader::ImageShape)>,
);

/// The gfx7 compute modules and the device's compute objects once a dispatch needs them: the
/// wave model's (`compute_wave.rs`), tried first, and the checked path's.
pub(super) struct DispatchState {
    pub(super) context: Arc<Context>,
    pub(super) codes: super::compute_codes::Codes,
    modules: HashMap<Key, DispatchModule>,
    pub(super) compute: Option<Compute>,
    pub(super) waves: HashMap<Key, Result<shader::WaveModule, String>>,
    /// The second compiles of wave modules whose images hold integers or have another shape.
    pub(super) numbered: HashMap<(Key, Numbers), Result<shader::WaveModule, String>>,
    pub(super) runner: Option<crate::services::platform::WaveRunner>,
    /// The wave-model runs in flight, as the host sees them, and what each program may write.
    pub(super) flight: Arc<crate::services::platform::WaveFlight>,
    pub(super) plans: super::compute_wave_writes::WritePlans,
    /// The wave model's sampled images' last reads (`wave_texels.rs`).
    pub(super) texels: super::wave_texels::TexelCache,
    /// The last dispatch may have written guest memory: any but a wave-model run whose program
    /// has no memory write and no stored image (`execution.rs` then keeps the texture reads).
    pub(super) wrote: bool,
    /// The lane path's modules and memory (`compute_lane.rs`, `PSXRS_DIAG_LANE_PATH`).
    pub(super) lane: super::compute_lane::LaneState,
    /// Where wave modules are kept across runs, and their pipelines built at boot (W3c).
    pub(super) store: Option<Arc<crate::services::module_store::ModuleStore>>,
    pub(super) wave_bank: Option<Arc<crate::services::platform::WaveBank>>,
}

pub(super) fn refused(hash: u64, reason: String) -> Error {
    Error::Unsupported(format!(
        "a compute dispatch at program {hash:016x}: {reason}"
    ))
}

impl DispatchState {
    pub(super) fn new(context: Arc<Context>) -> Self {
        Self {
            context,
            codes: Default::default(),
            modules: HashMap::new(),
            compute: None,
            waves: HashMap::new(),
            numbered: HashMap::new(),
            runner: None,
            flight: Arc::default(),
            plans: Default::default(),
            texels: Default::default(),
            wrote: true,
            lane: Default::default(),
            store: None,
            wave_bank: None,
        }
    }

    /// Runs one checked dispatch of `groups`, reading and writing guest memory. `hash` names
    /// the program; the key carries its code's `number` (`Codes`) and `COMPUTE_PGM_RSRC2`.
    pub(super) fn dispatch(
        &mut self,
        binary: &ShaderBinary,
        (resources, number): (u32, u32),
        groups: [u32; 3],
        (memory, recorder, before): super::live_reads::With<'_>,
        hash: u64,
    ) -> Result<(), Error> {
        let size = binary.registers.workgroup_size;
        let key = (number, size, resources);
        self.wrote = true;
        let lane = super::compute_lane::wanted();
        if lane && self.lane(&key, binary, groups, (memory, recorder, &mut *before), hash)? {
            return Ok(());
        }
        let waved = match self.wave(&key, binary, groups, (memory, recorder, before), hash)? {
            None => return Ok(()),
            Some(refusal) => refusal,
        };
        // The checked path reads guest memory a wave-model dispatch put off may write, and
        // writes it: the draws handed off before it read theirs first (`dispatch_group.rs`).
        self.flight.gated()?;
        crate::services::platform::because("checked path");
        self.settle()?;
        let DispatchState {
            context,
            modules,
            compute,
            ..
        } = self;
        if let std::collections::hash_map::Entry::Vacant(empty) = modules.entry(key) {
            let module = compile_dispatch(binary).map_err(|error| {
                let text = format!("{waved}; its program does not compile: {error}");
                refused(hash, text)
            })?;
            empty.insert(module);
        }
        let Some(module) = modules.get(&key) else {
            return Err(refused(hash, "was not kept after compiling".to_owned()));
        };
        let user_data = binary.registers.user_sgprs.clone();
        let mut read = |address: u64| {
            let mut bytes = [0; 4];
            memory.read(address, &mut bytes).ok()?;
            Some(u32::from_le_bytes(bytes))
        };
        let bindings = module
            .buffer_memory(&user_data, &mut read)
            .map_err(|error| refused(hash, format!("{waved}; isn't run: {error}")))?;
        let others = OtherWork {
            same_queue: Work::Known(Vec::new()),
            other_queues: Work::Known(Vec::new()),
            gpu_copies: Work::Known(Vec::new()),
            cpu: Work::Known(Vec::new()),
        };
        let dispatch = DispatchMemory {
            first_group: [0; 3],
            size: DispatchSize::Groups(groups),
            user_data: &user_data,
            bindings: &bindings,
            others: &others,
        };
        let checked = module
            .check(&dispatch, &mut read)
            .map_err(|error| refused(hash, format!("{waved}; isn't run: {error}")))?;
        if checked.needs_robust() && !context.supported.robust_buffers {
            let text = "loads at an address only the lane knows, on a device without \
                        robustBufferAccess2";
            return Err(refused(hash, text.to_owned()));
        }
        let stored: Vec<u32> = module
            .accesses()
            .iter()
            .filter(|access| access.stores)
            .map(|access| access.binding)
            .collect();
        let gds = module.resources().gds_binding(
            module
                .program()
                .block
                .iter()
                .any(|op| matches!(op, Operation::Shared { gds: true, .. })),
        );
        if stored.is_empty() && gds.is_none() {
            return Ok(());
        }
        if compute.is_none() {
            *compute = Some(Compute::create(Arc::clone(context))?);
        }
        let Some(compute) = compute.as_mut() else {
            return Err(refused(hash, "has no device to run on".to_owned()));
        };
        let mut kept = Vec::new();
        if let Some(binding) = gds {
            let buffer = compute.gds_buffer()?;
            kept.push(Binding {
                binding,
                kind: Kind::Kept(buffer),
                memory: 0,
                offset: 0,
                bytes: crate::constants::GDS_BYTES,
            });
        }
        checked
            .run(|inputs| {
                run_compute_buffers(
                    |bindings, memories| {
                        compute.run(inputs.spirv, bindings, memories, inputs.groups)
                    },
                    memory,
                    inputs,
                    &stored,
                    &kept,
                    |reason| refused(hash, reason),
                )
            })
            .map(|_| ())
    }
}
