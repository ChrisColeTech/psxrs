//! `sceKernelLoadStartModule(path, size, argp, flags, option, result)`: the module's handle.
//!
//! Every slot that imports from the module is written, each with one write of eight aligned
//! bytes, before the queries report it, and that is before any of its code runs. Another thread
//! can find some slots written and others not. Windows does not promise that a thread never sees
//! part of such a write.
//!
//! - The first load runs `DT_INIT` and puts what it returns at `result`. A negative value does
//!   not undo the load (shadPS4Plus `core/linker.cpp:175-202`, rps5e `ps5hle/modules.rs:340-383`,
//!   AnyPS5 `Module/src/Module.cpp:335-351`).
//! - Another load adds a reference, and does not start it again (the same three). With a `result`
//!   it stops: shadPS4Plus leaves it alone, and the others write 0.
//! - A load while the module is starting waits for the start to end, as in AnyPS5
//!   (`DynamicLoader.cpp`). If its start loads it again, AnyPS5 returns at once, since it knows
//!   that thread. Here the thread that runs the start is not known, so a load then from a thread
//!   that is not main's or the title's stops. So do two modules whose starts load each other.
//! - No such file is ENOENT, in all references. With a `result` it stops: shadPS4Plus leaves it
//!   alone, AnyPS5 writes 0 and rps5e the error. A file that is not in the build always stops.

use package::formats::module_header;

use super::{LOAD, LoadableModule, Modules, NO_ENTRY, Phase, run, unsettled};
use crate::startup_files::read_path;
use crate::startup_sync::current_thread;
use crate::{Args, RegistryError};

const ROOT: &str = "/app0/";
const HEADER_BYTES: usize = 0x1000;
/// Why the thread that runs a start routine is not known.
const UNKNOWN_THREAD: &str = "it is still starting, and this thread is not main or one the title \
     made, so it may be the one that runs the start (the FUNCTION guest call does not say which \
     thread it made)";

pub(super) fn load(args: &dyn Args, modules: &Modules) -> Result<u64, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (path, size, pointer) = (integer(0), integer(1), integer(2));
    let (flags, option, result) = (integer(3) as u32, integer(4), integer(5));
    if path == 0 {
        return Err(unsettled(LOAD, "the path is null"));
    }
    let path = read_path(args, path, LOAD)?;
    let stop = |case: &str| unsettled(LOAD, format!("{path}: {case} (pRes {result:#x})"));
    if flags != 0 || option != 0 {
        return Err(stop(&format!("flags {flags:#x}, option {option:#x}")));
    }
    let found = named(&path).and_then(|name| {
        let mut list = modules.list.iter();
        list.position(|module| module.path == name)
    });
    let Some(index) = found else {
        return missing(modules, &path, result, &stop);
    };
    let module = &modules.list[index];
    if module.main {
        return Err(stop("it is the main program"));
    }
    if let Some(reason) = &module.refused {
        return Err(stop(reason));
    }
    if !claim(args, modules, index, result, &stop)? {
        return Ok(index as u64);
    }
    let Some(entry) = module.start else {
        modules.set(index, Phase::Failed)?;
        return Err(stop("it has no DT_INIT"));
    };
    let started = bind(args, modules, index, module).and_then(|()| {
        module.gate.set(true);
        run(args, entry, size, pointer)
    });
    let value = match started {
        Ok(value) => value,
        Err(error) => {
            module.gate.set(false);
            modules.set(index, Phase::Failed)?;
            return Err(error);
        }
    };
    modules.set(index, Phase::Loaded(1))?;
    if result != 0 {
        args.write_memory(result, &value.to_le_bytes())?;
    }
    Ok(index as u64)
}

/// Whether this call is to start the module. If not, it now has one more reference.
fn claim(
    args: &dyn Args,
    modules: &Modules,
    index: usize,
    result: u64,
    stop: &dyn Fn(&str) -> RegistryError,
) -> Result<bool, RegistryError> {
    let mut phases = modules.phases()?;
    loop {
        match phases[index].clone() {
            Phase::Unloaded => {
                phases[index] = Phase::Starting;
                return Ok(true);
            }
            Phase::Loaded(_) if result != 0 => return Err(stop("it is already loaded")),
            Phase::Loaded(count) => {
                phases[index] = Phase::Loaded(count + 1);
                return Ok(false);
            }
            Phase::Stopping => return Err(stop("it is being stopped")),
            Phase::Gone => return Err(stop("it was unloaded, and its data is not reset")),
            Phase::Failed => return Err(stop("its start failed")),
            Phase::Starting => {}
        }
        // Asked without the lock: the answer can need the guest.
        drop(phases);
        if !modules.threads.holds(current_thread(args)?)? {
            return Err(stop(UNKNOWN_THREAD));
        }
        phases = modules.phases()?;
        while phases[index] == Phase::Starting {
            let (changed, sync) = (&modules.changed, &modules.sync);
            phases = crate::startup_blocking::step(sync, changed, phases, None, LOAD)?.0;
        }
    }
}

/// Points every slot that imports from the module at it, and keeps what each one held.
fn bind(
    args: &dyn Args,
    modules: &Modules,
    index: usize,
    module: &LoadableModule,
) -> Result<(), RegistryError> {
    let mut held = Vec::with_capacity(module.slots.len());
    for (slot, _) in &module.slots {
        let mut bytes = [0; 8];
        args.read_memory(*slot, &mut bytes)?;
        held.push((*slot, bytes));
    }
    let unbound = modules.unbound.lock();
    unbound.map_err(|_| super::poisoned("slots"))?[index] = held;
    for (slot, value) in &module.slots {
        args.write_memory(*slot, &value.to_le_bytes())?;
    }
    Ok(())
}

/// The path in the title's files that a guest path names, without empty and `.` parts.
fn named(path: &str) -> Option<String> {
    let parts = path.strip_prefix(ROOT)?.split('/');
    let parts: Vec<&str> = parts
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    Some(parts.join("/"))
}

/// A path that is none of the build's modules. Nothing is loaded.
fn missing(
    modules: &Modules,
    path: &str,
    result: u64,
    stop: &dyn Fn(&str) -> RegistryError,
) -> Result<u64, RegistryError> {
    if !path.starts_with('/') {
        return Err(stop("the path is relative"));
    }
    let node = modules.vfs.node(path).map_err(|error| {
        stop(&format!(
            "nothing provides it: a system module or a path outside the title's mounts ({error})"
        ))
    })?;
    if node.is_none() && result == 0 {
        return Ok(NO_ENTRY);
    }
    if node.is_none() {
        return Err(stop("there is no such file"));
    }
    let mut header = vec![0; HEADER_BYTES];
    let source = modules.vfs.open(path)?;
    let read = source.map(|mut source| source.read_at(0, &mut header));
    let length = match read {
        Some(Ok(length)) => length,
        Some(Err(error)) => return Err(stop(&error)),
        None => return Err(stop("it is not a file")),
    };
    Err(match module_header::is_module(&header[..length]) {
        Some(true) => stop("it is a module that the build does not have"),
        _ => stop("it is not a module"),
    })
}
