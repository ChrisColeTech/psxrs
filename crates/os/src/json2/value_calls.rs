//! `Value`'s construction, destruction, `clear`, `count` and the null access callback.
//!
//! reference-matched (rps5e `ps5hle/src/json.rs:818-828, 1013-1035, 1161-1175`): `count` is 0
//! for what is neither array nor object; the callback belongs to a root `Value` and its checks
//! are AnyPS5's (`libSceJson2/Export.cpp:3853-3866`).

use super::Function;
use super::guest::word;
use super::layout::{NOT_INITIALIZED, TYPE_NULL, value_bytes};
use super::library::Library;
use super::walk;
use crate::{Args, RegistryError};

pub(super) const FUNCTIONS: [(&str, &str, Function); 5] = [
    ("qBMjqyBn3OM", "_ZN3sce4Json5ValueC1Ev", constructed),
    ("WTtYf+cNnXI", "_ZN3sce4Json5ValueD1Ev", destroyed),
    ("FIjXN2TkuTs", "_ZN3sce4Json5Value5clearEv", clear),
    ("RBw+4NukeGQ", "_ZNK3sce4Json5Value5countEv", count),
    (
        "Xbl-LYVFNEE",
        "_ZN3sce4Json5Value21setNullAccessCallBackEPFRKS1_NS0_9ValueTypeEPS2_PvES6_",
        set_callback,
    ),
];

/// A `Value` that has a parent cannot take a callback.
const NOT_A_ROOT: u64 = 0x8084_8104;

fn integer(args: &dyn Args, index: usize) -> u64 {
    args.integer(index).unwrap_or(0)
}

/// Makes the memory at `this` a new null root `Value`.
pub(super) fn construct(lib: &Library, args: &dyn Args, this: u64) -> Result<(), RegistryError> {
    args.write_memory(this, &value_bytes(0, TYPE_NULL, 0))?;
    lib.state().callbacks.remove(&this);
    Ok(())
}

fn constructed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    construct(lib, args, this)?;
    Ok(this)
}

fn destroyed(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let this = integer(args, 0);
    walk::clear(lib, args, this)?;
    lib.state().callbacks.remove(&this);
    Ok(0)
}

fn clear(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    walk::clear(lib, args, integer(args, 0)).map(|()| 0)
}

fn count(_: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    walk::count(args, integer(args, 0))
}

/// `Value::setNullAccessCallBack(callback, context)`.
fn set_callback(lib: &Library, args: &dyn Args) -> Result<u64, RegistryError> {
    let (this, callback, context) = (integer(args, 0), integer(args, 1), integer(args, 2));
    if word(args, this)? != 0 {
        return Ok(NOT_A_ROOT);
    }
    let mut state = lib.state();
    if state.allocator.is_none() {
        return Ok(NOT_INITIALIZED);
    }
    state.callbacks.insert(this, (callback, context));
    Ok(0)
}
