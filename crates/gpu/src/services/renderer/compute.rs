//! GNM compute dispatches (`DispatchDirect`). The program is the one the compute registers
//! name, and its user data carries the buffer descriptors the shader reads. The stack has no
//! run path for a compute module yet, so a dispatch compiles its program and stops by name
//! with the translator's reason: the first First Light program stops at an untranslated
//! `mubuf` opcode. The next step is the run itself, through the device's compute path as the
//! gfx10 dispatches (`services/gfx10/dispatch`) already do.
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
        let named = |reason: String| {
            Error::Unsupported(format!(
                "a compute dispatch of {:?} at program {address:#x}: {reason}",
                dispatch.groups
            ))
        };
        if address == 0 {
            return Err(named("no program is bound".to_owned()));
        }
        let program = crate::services::programs::load(address, memory)?;
        let binary = compute_binary(registers, &program)
            .map_err(|error| named(format!("its program {:016x}: {error}", program.hash)))?;
        shader::compile_dispatch(&binary).map_err(|error| {
            named(format!(
                "its program {:016x} does not compile: {error}",
                program.hash
            ))
        })?;
        Err(named(format!(
            "its program {:016x} compiles but the stack does not run a compute module yet",
            program.hash
        )))
    }
}

/// The GNM compute program as `shader` reads it: the code, the group size and the entry state.
fn compute_binary(
    registers: &Registers,
    program: &crate::services::programs::GuestProgram,
) -> Result<ShaderBinary, shader::Error> {
    let entry = DispatchEntry::of(Generation::Gfx7, registers.get(COMPUTE_RESOURCES))?;
    let threads = |axis: u32| registers.get(COMPUTE_THREADS + axis);
    let mut binary = ShaderRegisters::compute(registers.run(COMPUTE_USER_DATA, USER_DATA_WORDS));
    binary.workgroup_size = [threads(0), threads(1), threads(2)];
    binary.dispatch = Some(entry);
    Ok(ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: program.code.clone(),
        registers: binary,
    })
}
