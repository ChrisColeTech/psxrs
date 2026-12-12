//! GNM compute dispatches (`DispatchDirect`). The program is the one the compute registers
//! name, and its user data carries the buffer descriptors the shader reads. The program is
//! compiled and checked (`compute_state.rs`), then run on the device as the gfx10 dispatches
//! (`services/gfx10/dispatch`) are.
//! reference-matched: shadPS4Plus `video_core/amdgpu/regs_shader.h:171-210` (the compute
//! program's registers), `video_core/renderer_vulkan/vk_rasterizer.cpp:325-343` (a direct
//! dispatch runs the bound program over `dim_x*dim_y*dim_z` groups).

use os::GuestAccess;
use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::{DeviceRenderer, Dispatch, Error, Registers};

/// `COMPUTE_PGM_LO`/`HI`, as absolute register indices (SH base 0x2c00).
const COMPUTE_PROGRAM: u32 = 0x2c00 + 0x20c;
/// `COMPUTE_NUM_THREAD_X` (Y and Z follow it) and `COMPUTE_PGM_RSRC2`.
const COMPUTE_THREADS: u32 = 0x2c00 + 0x207;
const COMPUTE_RESOURCES: u32 = 0x2c00 + 0x213;
/// `COMPUTE_USER_DATA_0`, whose sixteen words carry the shader's buffer descriptors.
const COMPUTE_USER_DATA: u32 = 0x2c00 + 0x240;
const USER_DATA_WORDS: usize = 16;
/// `COMPUTE_PGM_RSRC2.USER_SGPR`: how many of those words the waves get.
const USER_SHIFT: u32 = 1;
const USER_MASK: u32 = 0x1f;

impl DeviceRenderer {
    /// Runs one compute dispatch. Its program's address comes from `COMPUTE_PGM_LO`/`HI`, its
    /// group size from `COMPUTE_NUM_THREAD_*` and its user data from `COMPUTE_USER_DATA_*`.
    pub(super) fn dispatch_compute(
        &mut self,
        registers: &Registers,
        dispatch: &Dispatch,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let low = u64::from(registers.get(COMPUTE_PROGRAM));
        let high = u64::from(registers.get(COMPUTE_PROGRAM + 1) & 0xff);
        let address = (low | high << 32) << 8;
        if address == 0 {
            let text = format!(
                "a compute dispatch of {:?}: no program is bound",
                dispatch.groups
            );
            return Err(Error::Unsupported(text));
        }
        let resources = registers.get(COMPUTE_RESOURCES);
        let (program, number) = self.compute.codes.program(address, memory)?;
        let mut binary = compute_binary(registers, &program).map_err(|error| {
            Error::Unsupported(format!(
                "a compute dispatch of {:?} at program {address:#x}: its program {:016x}: {error}",
                dispatch.groups, program.hash
            ))
        })?;
        binary.registers.rounds_each_operation = self.rounds_each_operation;
        super::compute_dump::dump(
            program.hash,
            &binary.code,
            binary.registers.workgroup_size,
            resources,
            &binary.registers.user_sgprs,
        );
        let (groups, hash) = (dispatch.groups, program.hash);
        let key = (number, binary.registers.workgroup_size, resources);
        let recorded = super::compute_record::wanted(hash);
        if recorded.is_none() && self.dispatch_later(&binary, key, groups, memory, hash)? {
            super::dispatch_trace::dispatched(hash, groups);
            self.watch.dispatch(hash);
            return Ok(());
        }
        // The wave runner is used here: the image dispatches handed on go first.
        self.images_recorded()?;
        if let Some(count) = recorded {
            // What it reads is what the put-off wave dispatches leave.
            self.compute.settle()?;
            let words = (resources, groups);
            let wanted = super::compute_record_device::wanted();
            let mut device = wanted.then(|| self.recorder.device().ok()).flatten();
            let device = device.as_deref_mut();
            super::compute_record::record((hash, count), &binary, words, memory, device);
        }
        super::dispatch_trace::dispatched(hash, groups);
        self.watch.dispatch(hash);
        // The draws before it were made before it began (`execution.rs`).
        let lane = super::compute_lane::wanted() && !self.compute.lane.waved.contains(&key);
        let why = if lane { "a lane dispatch" } else { "a wave dispatch" };
        let mut state = self.binds.now(why)?;
        let (live, recorder) = (&mut state.live, &self.recorder);
        let mut before = |stored: Option<&[(u64, u64)]>| live.before_dispatch(stored, recorder);
        let with: super::live_reads::With<'_> = (memory, recorder, &mut before);
        (self.compute).dispatch(&binary, (resources, number), groups, with, hash)
    }
}

/// The GNM compute program as `shader` reads it: the code, the group size and the entry state.
fn compute_binary(
    registers: &Registers,
    program: &crate::services::programs::GuestProgram,
) -> Result<ShaderBinary, shader::Error> {
    let resources = registers.get(COMPUTE_RESOURCES);
    let entry = DispatchEntry::of(Generation::Gfx7, resources)?;
    let threads = |axis: u32| registers.get(COMPUTE_THREADS + axis);
    // Only `USER_SGPR` of the sixteen words are loaded: the group numbers follow them, so a
    // word past the count is never an SGPR (Sea Islands ISA, "Initial Compute State").
    let user = (resources >> USER_SHIFT & USER_MASK) as usize;
    let words = registers.run(COMPUTE_USER_DATA, USER_DATA_WORDS.min(user));
    let mut binary = ShaderRegisters::compute(words);
    binary.workgroup_size = [threads(0), threads(1), threads(2)];
    binary.dispatch = Some(entry);
    Ok(ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: program.code.clone(),
        registers: binary,
    })
}
