//! `sceKernelStopUnloadModule(handle, size, argp, flags, option, result)`.
//!
//! - An unknown handle, or one of a module that is not loaded, is ESRCH, and `result` is left
//!   alone (rps5e `ps5hle/modules.rs:396-404`; AnyPS5's debt notes measured the first on a PS5).
//! - With other loads left it only drops one (rps5e, and the firmware code that the notes
//!   describe). With a `result` it stops: rps5e leaves it alone and AnyPS5 writes 0.
//! - The last one runs `DT_FINI`, puts what it returns at `result` and unloads the module (rps5e,
//!   and the same notes). Its slots get back what they held before the load. Its memory stays
//!   mapped, and its code can still be called through a kept pointer.
//! - Handle 0 and any flags or options stop: AnyPS5 answers EINVAL, and rps5e ESRCH or nothing.

use super::{LoadableModule, Modules, NO_SUCH, Phase, STOP, run, unsettled};
use crate::{Args, RegistryError};

pub(super) fn stop(args: &dyn Args, modules: &Modules) -> Result<u64, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (handle, size, pointer) = (integer(0) as u32 as i32, integer(1), integer(2));
    let (flags, option, result) = (integer(3) as u32, integer(4), integer(5));
    if flags != 0 || option != 0 || handle == 0 {
        let case = format!("handle {handle}, flags {flags:#x}, option {option:#x}");
        return Err(unsettled(STOP, format!("{case} (pRes {result:#x})")));
    }
    let found = usize::try_from(handle).ok();
    let Some((index, module)) = found.and_then(|at| Some((at, modules.list.get(at)?))) else {
        return Ok(NO_SUCH);
    };
    let refuse = |case: &str| {
        let case = format!("{}: {case} (pRes {result:#x})", module.path);
        Err(unsettled(STOP, case))
    };
    let entry = {
        let mut phases = modules.phases()?;
        match (phases[index].clone(), module.stop) {
            (Phase::Unloaded | Phase::Gone | Phase::Failed, _) => return Ok(NO_SUCH),
            (Phase::Starting, _) => return refuse("it is still starting"),
            (Phase::Stopping, _) => return refuse("it is already being stopped"),
            (Phase::Loaded(2..), _) if result != 0 => return refuse("it has other loads"),
            (Phase::Loaded(count @ 2..), _) => {
                phases[index] = Phase::Loaded(count - 1);
                return Ok(0);
            }
            (Phase::Loaded(_), _) if !module.late => {
                return refuse("it was started with the program");
            }
            (Phase::Loaded(_), None) => return refuse("it has no DT_FINI"),
            (Phase::Loaded(_), Some(entry)) => {
                phases[index] = Phase::Stopping;
                entry
            }
        }
    };
    let stopped = run(args, entry, size, pointer);
    let ended = stopped.and_then(|value| {
        module.gate.set(false);
        unbind(args, modules, index, module)?;
        Ok(value)
    });
    modules.set(
        index,
        if ended.is_ok() {
            Phase::Gone
        } else {
            Phase::Failed
        },
    )?;
    let value = ended?;
    if result != 0 {
        args.write_memory(result, &value.to_le_bytes())?;
    }
    Ok(0)
}

/// Gives every slot that imports from the module what it held before the load.
fn unbind(
    args: &dyn Args,
    modules: &Modules,
    index: usize,
    module: &LoadableModule,
) -> Result<(), RegistryError> {
    let held = {
        let unbound = modules.unbound.lock();
        std::mem::take(&mut unbound.map_err(|_| super::poisoned("slots"))?[index])
    };
    if held.len() != module.slots.len() {
        let case = format!("{}: what its slots held was not kept", module.path);
        return Err(unsettled(STOP, case));
    }
    for (slot, bytes) in held {
        args.write_memory(slot, &bytes)?;
    }
    Ok(())
}
