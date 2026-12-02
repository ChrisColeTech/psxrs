//! `sceKernelDlsym(handle, name, address)`: the address of a symbol a loaded module exports, by
//! the NID of its name. Handle 0 is the main program. An unknown handle or symbol is ESRCH, and
//! `address` is left alone (shadPS4Plus `kernel/process.cpp:79-90`, rps5e
//! `ps5hle/kernel.rs:226-250`, AnyPS5 `Module/src/Module.cpp`; a title can keep a fallback there).
//!
//! It stops where they differ: a null argument (AnyPS5 and rps5e answer EFAULT, PS4Recomp EINVAL),
//! a name that is itself an exported NID (rps5e and PS4Recomp find it, shadPS4Plus does not), and,
//! for handle 0, a symbol only other modules export (PS4Recomp looks in them too).

use super::{DLSYM, LoadableModule, Modules, NO_SUCH, Phase, nid, unsettled};
use crate::startup_files::read_path;
use crate::{Args, RegistryError};

pub(super) fn find(args: &dyn Args, modules: &Modules) -> Result<u64, RegistryError> {
    let integer = |index| args.integer(index).unwrap_or(0);
    let (handle, name, output) = (integer(0) as u32 as i32, integer(1), integer(2));
    if name == 0 || output == 0 {
        let case = format!("handle {handle}, name {name:#x}, address {output:#x}");
        return Err(unsettled(DLSYM, case));
    }
    let name = read_path(args, name, DLSYM)?;
    let loaded: Vec<bool> = {
        let phases = modules.phases()?;
        let open =
            |phase: &Phase| matches!(phase, Phase::Starting | Phase::Loaded(_) | Phase::Stopping);
        phases.iter().map(open).collect()
    };
    let index = match handle {
        0 => modules.list.iter().position(|module| module.main),
        _ => usize::try_from(handle).ok(),
    };
    let Some(index) = index.filter(|at| loaded.get(*at) == Some(&true)) else {
        return Ok(NO_SUCH);
    };
    let module = &modules.list[index];
    let refuse = |case: &str| {
        let case = format!("{} '{name}': {case}", module.path);
        Err(unsettled(DLSYM, case))
    };
    let key = nid::of(&name);
    let found = addresses(module, &key);
    if let [address] = found[..] {
        args.write_memory(output, &address.to_le_bytes())?;
        return Ok(0);
    }
    if !found.is_empty() {
        return refuse("it is exported at more than one address");
    }
    if !addresses(module, &name).is_empty() {
        return refuse("the name is itself an exported NID");
    }
    let mut others = modules.list.iter().zip(&loaded);
    if handle == 0
        && others.any(|(other, open)| {
            *open && (!addresses(other, &key).is_empty() || !addresses(other, &name).is_empty())
        })
    {
        return refuse("only other modules export it");
    }
    Ok(NO_SUCH)
}

/// The different addresses the module exports a NID at: more than one library can have it.
fn addresses(module: &LoadableModule, key: &str) -> Vec<u64> {
    let exports = module.exports.iter();
    let mut found: Vec<u64> = exports
        .filter(|(nid, _)| nid == key)
        .map(|(_, address)| *address)
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}
