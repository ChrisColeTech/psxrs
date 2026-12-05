//! libSceAgc and libSceAgcDriver: the PS5's graphics library. Its calls describe shaders and
//! write gfx10 command buffers in guest memory; nothing here runs on the GPU.
//!
//! Start-up is here: the register defaults (`defaults`), the shader objects (`shader`), the
//! console's mode, and the resource registration a retail console does not have
//! (`registration`).
//!
//! Then what a frame uses: the state that joins shaders for a draw (`linkage`), and the
//! packets, built word by word in the title's command buffers (`packets`, `registers`, `draws`,
//! `memory`, `waits`, `control` for jumps, skips and rewinds, `indirect` for draws and
//! dispatches with arguments in memory, `direct` for registers, `compute` for the compute
//! queue's memory packets, `transfer` for the command processor's copy) and changed in place
//! (`patches`). A submit runs its buffer on the gfx10
//! queue (`queue`, which the GPU stack implements), and `sceAgcSuspendPoint` ends the frame
//! (`submit`). Those three calls need VideoOut, so `register_agc_submit` registers them apart
//! from the rest.

mod acquire;
mod compute;
mod control;
mod debug;
mod defaults;
mod direct;
mod draws;
mod flow;
mod fusion;
mod indirect;
mod linkage;
mod memory;
mod object;
mod packets;
mod patches;
mod queue;
mod registers;
mod registration;
mod shader;
mod sizes;
mod submit;
mod tessellation;
mod transfer;
mod waits;

use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

pub use queue::{AgcDisplay, AgcQueue};
pub use submit::register_agc_submit;
pub use tessellation::{Tessellation, tessellation};

const LIBRARY: &str = "libSceAgc";
const DRIVER: &str = "libSceAgcDriver";

/// The library's own errors. reference-matched: rps5e `ps5hle/agc/mod.rs:61-70`.
const INVALID_ARGUMENT: u64 = 0x8002_0016;

type Function = fn(&dyn Args) -> Result<u64, RegistryError>;

/// NID, name, argument count, function.
type Row = (&'static str, &'static str, usize, Function);

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    defaults::register(registry)?;
    add(registry, DRIVER, &registration::FUNCTIONS)?;
    add(registry, LIBRARY, &shader::FUNCTIONS)?;
    add(registry, LIBRARY, &linkage::FUNCTIONS)?;
    add(registry, LIBRARY, &packets::FUNCTIONS)?;
    add(registry, LIBRARY, &registers::FUNCTIONS)?;
    add(registry, LIBRARY, &draws::FUNCTIONS)?;
    add(registry, LIBRARY, &memory::FUNCTIONS)?;
    add(registry, LIBRARY, &acquire::FUNCTIONS)?;
    add(registry, LIBRARY, &waits::FUNCTIONS)?;
    add(registry, LIBRARY, &patches::FUNCTIONS)?;
    add(registry, LIBRARY, &sizes::FUNCTIONS)?;
    add(registry, LIBRARY, &flow::FUNCTIONS)?;
    add(registry, LIBRARY, &control::FUNCTIONS)?;
    add(registry, LIBRARY, &indirect::FUNCTIONS)?;
    add(registry, LIBRARY, &direct::FUNCTIONS)?;
    add(registry, LIBRARY, &compute::FUNCTIONS)?;
    add(registry, LIBRARY, &transfer::FUNCTIONS)?;
    add(registry, LIBRARY, &fusion::FUNCTIONS)?;
    add(registry, LIBRARY, &debug::FUNCTIONS)?;
    add(registry, DRIVER, &tessellation::FUNCTIONS)?;
    add(registry, LIBRARY, &MODE)
}

fn add(registry: &mut Registry, library: &'static str, rows: &[Row]) -> Result<(), RegistryError> {
    for &(nid, name, arity, function) in rows {
        let call = Arc::new(move |args: &dyn Args| function(args).map(Value::Integer));
        registry.register_with_arity(library, nid, name, arity, call)?;
    }
    Ok(())
}

fn value(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Something this library does not model, refused by name.
fn refuse(name: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("Unimplemented", name, detail)
}

const MODE: [Row; 1] = [("BfBDZGbti7A", "sceAgcGetIsTrinityMode", 1, |args| {
    trinity_mode(args)
})];

/// `sceAgcGetIsTrinityMode(bool *mode)`: whether the title runs in the PS5 Pro's mode. psxrs
/// is a base console (its display is the base console's, `video_out_constants.rs`), so the
/// answer is always false. It does not depend on the title's `param.json`: a Pro title has no
/// Pro mode on a base console.
/// reference-matched: rps5e `agc/defaults.rs:320-327` and AnyPS5 `Misc/src/Platform.cpp` both
/// write false and answer 0. They differ on a bad pointer (rps5e skips a small one, AnyPS5
/// stops); here the write fails by name.
fn trinity_mode(args: &dyn Args) -> Result<u64, RegistryError> {
    args.write_memory(value(args, 0), &[0])?;
    Ok(0)
}
